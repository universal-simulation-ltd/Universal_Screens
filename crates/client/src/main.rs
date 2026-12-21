//! ExtenderScreen client: connect to an `extender-host`, decode the streamed
//! H.264, render it live in a window, and capture local input to send back. The
//! cross-platform receiver half (macOS / Windows / Linux).
//!
//! A network thread converts each frame's AVCC bytes (plus the SPS/PPS from
//! `StreamStart`) to Annex-B, decodes them with openh264 (software, portable)
//! into RGBA, and stashes the pixels for the wgpu render loop on the main thread.
//!
//! Run: cargo run -p extender-client [-- HOST_ADDR [--pin NNNN]]   (default 127.0.0.1:9000)
//!
//! `--pin` is the 4-digit code the host shows. It is only needed the first time:
//! the pairing is remembered, so later runs reconnect without it.
//!
//! `--fullscreen` opens it full screen. Whenever the window goes full screen, or
//! the mouse is captured, a pill at the top says which key gets you out
//! (hint.rs), because a window launched from the app has no terminal to read.

mod hint;
mod keep_awake;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use extender_core::{connect_problem, ConnectProblem, Session, StreamEvent};
use extender_protocol::{
    self as protocol, Button, CaptureMode, ClientHello, DisplaySide, HelloExtras, Input,
};
use openh264::decoder::Decoder;
use openh264::formats::YUVSource;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

const DEFAULT_ADDR: &str = "127.0.0.1:9000";

/// Resolution reported to the host when no monitor can be enumerated.
const FALLBACK_RES: (u32, u32) = (1920, 1080);

/// Resolution presets offered to the user, as a percentage of the monitor's
/// native size. Each keeps the panel's aspect ratio (a uniform scale); pick one
/// with `--res N` (default `[0]`, native). Index into this list.
const SCALE_PRESETS: [u32; 4] = [100, 75, 67, 50];

/// openh264 (this client's software decoder) tops out at ~4K UHD. A larger
/// capture makes the host's VideoToolbox encoder emit a stream openh264 rejects
/// outright — every slice fails with `dsNoParamSets` and the window stays black.
/// Empirically 3840×2160 decodes but 3968×2232 does not, so cap the resolution
/// we advertise to this box. Phone clients decode in hardware (MediaCodec) and
/// aren't bound by this.
const MAX_DECODE_DIM: (u32, u32) = (3840, 2160);

/// The reminders the window shows (hint.rs). Esc is the way out of both full
/// screen and control mode; in control mode it releases the mouse first, so
/// leaving full screen from there takes a second press, and the pill says so.
const HINT_FULLSCREEN: &str = "Press Esc to exit full screen";
const HINT_GRABBED: &str = "Press Esc to release the mouse and keyboard";
const HINT_FULLSCREEN_AGAIN: &str = "Press Esc again to exit full screen";

/// A reminder whose picture never arrives (the stream failed) starts its clock
/// anyway after this long, rather than sitting on a black screen for good.
const HINT_WAIT_FOR_PICTURE: Duration = Duration::from_secs(8);

/// One decoded frame, tightly packed RGBA (stride == width * 4).
struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

type Shared = Arc<Mutex<Option<Frame>>>;

// ---- networking + decode ------------------------------------------------

/// Connect to the host (via the shared `extender-core` session, which owns the
/// socket + handshake + input upload) and feed decoded frames into `shared`
/// until the stream ends. Runs on its own thread; errors are reported here.
fn run_network(
    addr: String,
    shared: Shared,
    input_rx: Receiver<Input>,
    hello: ClientHello,
    extras: HelloExtras,
) {
    println!("connecting to {addr}...");
    let session = match Session::connect_with(&addr, &hello, &extras, input_rx) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("client error: {e}");
            if connect_problem(&e) == ConnectProblem::NeedsCode {
                eprintln!("this host needs its 4-digit PIN: run again with --pin NNNN");
            }
            return;
        }
    };
    println!(
        "connected to {addr}; sent hello {}x{} (protocol v{})",
        hello.width, hello.height, hello.protocol_version
    );

    match decode_loop(&session, &shared) {
        Err(e) => eprintln!("client error: {e}"),
        // The host accepted us and then hung up without a picture. The protocol
        // has no way to say why, and the commonest reason by far is a Mac whose
        // Screen Recording permission no longer matches the app (it shows as on,
        // but a new build carries a new ad-hoc signature): 2026-11-18, a Windows
        // laptop saw only "stream ended" while the Mac logged "declined TCCs".
        Ok(false) => {
            eprintln!("client error: the other computer ended the connection before sending a picture");
            eprintln!(
                "if it is a Mac, open System Settings > Privacy & Security > Screen & System Audio \
                 Recording there, remove Universal Screens with the minus button, add it back, \
                 and restart Universal Screens"
            );
        }
        Ok(true) => println!("stream ended"),
    }
}

/// Drain `StreamEvent`s from the session, decoding each H.264 frame (software,
/// portable `openh264`) into RGBA for the render loop. The session uploads input
/// on its own thread, so this just consumes video.
///
/// Returns whether a stream ever started, so an immediate hang-up can be told
/// apart from a session that ran and ended.
fn decode_loop(session: &Session, shared: &Shared) -> Result<bool, Box<dyn std::error::Error>> {
    let mut started = false;
    let mut decoder: Option<Decoder> = None;
    let mut sps_pps: Vec<u8> = Vec::new();

    while let Some(event) = session.next_event() {
        match event {
            StreamEvent::Start { width, height, codec, parameter_sets } => {
                println!("stream: {width}x{height} {codec:?}");
                started = true;
                sps_pps = protocol::annex_b_parameter_sets(&parameter_sets);
                decoder = Some(Decoder::new()?);
            }
            StreamEvent::Frame { keyframe, data, .. } => {
                let Some(decoder) = decoder.as_mut() else {
                    return Err("Frame arrived before StreamStart".into());
                };
                // Build an Annex-B access unit; prepend SPS/PPS on keyframes so the
                // decoder always has parameters to lock onto.
                let mut au = if keyframe { sps_pps.clone() } else { Vec::new() };
                protocol::append_annex_b(&mut au, &data);
                match decoder.decode(&au) {
                    Ok(Some(yuv)) => {
                        let (w, h) = yuv.dimensions();
                        let mut rgba = vec![0u8; yuv.rgba8_len()];
                        yuv.write_rgba8(&mut rgba);
                        if let Ok(mut slot) = shared.lock() {
                            *slot = Some(Frame { width: w as u32, height: h as u32, rgba });
                        }
                    }
                    Ok(None) => {} // decoder needs more data before it emits a picture
                    Err(e) => eprintln!("decode error: {e}"),
                }
            }
            // The desktop client renders the live video stream; Snapshot, HostInfo,
            // and WindowList are for the mobile clicker, and Focus for a phone's
            // on-screen keyboard, so ignore them here.
            StreamEvent::Snapshot { .. }
            | StreamEvent::HostInfo { .. }
            | StreamEvent::WindowList { .. }
            | StreamEvent::Focus { .. }
            | StreamEvent::OpenKeyboard
            | StreamEvent::PointerFollowsTaps => {}
        }
    }
    Ok(started)
}

/// The side an arrow key asks for, when not in control mode.
fn arrow_side(code: KeyCode) -> Option<DisplaySide> {
    match code {
        KeyCode::ArrowLeft => Some(DisplaySide::Left),
        KeyCode::ArrowRight => Some(DisplaySide::Right),
        KeyCode::ArrowUp => Some(DisplaySide::Above),
        KeyCode::ArrowDown => Some(DisplaySide::Below),
        _ => None,
    }
}

/// Map a winit mouse button to the protocol button, ignoring extra buttons.
fn map_button(button: MouseButton) -> Option<Button> {
    match button {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Right => Some(Button::Right),
        MouseButton::Middle => Some(Button::Middle),
        _ => None,
    }
}

/// Map a winit physical key to its USB-HID keyboard usage id (the neutral code
/// carried on the wire). Returns `None` for keys not yet mapped.
#[rustfmt::skip]
fn key_to_hid(code: KeyCode) -> Option<u32> {
    let usage: u32 = match code {
        // Letters a–z.
        KeyCode::KeyA => 0x04, KeyCode::KeyB => 0x05, KeyCode::KeyC => 0x06, KeyCode::KeyD => 0x07,
        KeyCode::KeyE => 0x08, KeyCode::KeyF => 0x09, KeyCode::KeyG => 0x0A, KeyCode::KeyH => 0x0B,
        KeyCode::KeyI => 0x0C, KeyCode::KeyJ => 0x0D, KeyCode::KeyK => 0x0E, KeyCode::KeyL => 0x0F,
        KeyCode::KeyM => 0x10, KeyCode::KeyN => 0x11, KeyCode::KeyO => 0x12, KeyCode::KeyP => 0x13,
        KeyCode::KeyQ => 0x14, KeyCode::KeyR => 0x15, KeyCode::KeyS => 0x16, KeyCode::KeyT => 0x17,
        KeyCode::KeyU => 0x18, KeyCode::KeyV => 0x19, KeyCode::KeyW => 0x1A, KeyCode::KeyX => 0x1B,
        KeyCode::KeyY => 0x1C, KeyCode::KeyZ => 0x1D,
        // Digits 1–9, 0.
        KeyCode::Digit1 => 0x1E, KeyCode::Digit2 => 0x1F, KeyCode::Digit3 => 0x20,
        KeyCode::Digit4 => 0x21, KeyCode::Digit5 => 0x22, KeyCode::Digit6 => 0x23,
        KeyCode::Digit7 => 0x24, KeyCode::Digit8 => 0x25, KeyCode::Digit9 => 0x26,
        KeyCode::Digit0 => 0x27,
        // Enter, Escape, Backspace, Tab, Space.
        KeyCode::Enter => 0x28, KeyCode::Escape => 0x29, KeyCode::Backspace => 0x2A,
        KeyCode::Tab => 0x2B, KeyCode::Space => 0x2C,
        // Punctuation: - = [ ] \ ; ' ` , . /  and CapsLock.
        KeyCode::Minus => 0x2D, KeyCode::Equal => 0x2E, KeyCode::BracketLeft => 0x2F,
        KeyCode::BracketRight => 0x30, KeyCode::Backslash => 0x31, KeyCode::Semicolon => 0x33,
        KeyCode::Quote => 0x34, KeyCode::Backquote => 0x35, KeyCode::Comma => 0x36,
        KeyCode::Period => 0x37, KeyCode::Slash => 0x38, KeyCode::CapsLock => 0x39,
        // Arrows: right, left, down, up.
        KeyCode::ArrowRight => 0x4F, KeyCode::ArrowLeft => 0x50, KeyCode::ArrowDown => 0x51,
        KeyCode::ArrowUp => 0x52,
        // Navigation: PageUp/PageDown (slide back/forward), Home, End, Insert, Delete.
        KeyCode::PageUp => 0x4B, KeyCode::PageDown => 0x4E, KeyCode::Home => 0x4A,
        KeyCode::End => 0x4D, KeyCode::Insert => 0x49, KeyCode::Delete => 0x4C,
        // Function keys F1–F12 (F5 starts a slideshow in PowerPoint).
        KeyCode::F1 => 0x3A, KeyCode::F2 => 0x3B, KeyCode::F3 => 0x3C, KeyCode::F4 => 0x3D,
        KeyCode::F5 => 0x3E, KeyCode::F6 => 0x3F, KeyCode::F7 => 0x40, KeyCode::F8 => 0x41,
        KeyCode::F9 => 0x42, KeyCode::F10 => 0x43, KeyCode::F11 => 0x44, KeyCode::F12 => 0x45,
        // Modifiers: L/R control, shift, alt(option), super(command).
        KeyCode::ControlLeft => 0xE0, KeyCode::ShiftLeft => 0xE1, KeyCode::AltLeft => 0xE2,
        KeyCode::SuperLeft => 0xE3, KeyCode::ControlRight => 0xE4, KeyCode::ShiftRight => 0xE5,
        KeyCode::AltRight => 0xE6, KeyCode::SuperRight => 0xE7,
        _ => return None,
    };
    Some(usage)
}

// ---- rendering (mirrors the host's loopback_viewer example) --------------

const SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    var out: VsOut;
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    out.uv = uv;
    var p = uv * 2.0 - vec2<f32>(1.0, 1.0);
    out.pos = vec4<f32>(p.x, -p.y, 0.0, 1.0);
    return out;
}

@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv);
}
"#;

struct FrameTexture {
    texture: wgpu::Texture,
    _view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

/// The reminder pill currently on screen (see hint.rs).
struct Overlay {
    base: hint::Bitmap,
    texture: wgpu::Texture,
    _view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    asked_at: Instant,
    /// When the picture under it first showed: the reminder's clock.
    shown_at: Option<Instant>,
    /// The visibility last uploaded, so a steady pill isn't re-uploaded.
    uploaded: f32,
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    /// The same shader, alpha-blended: draws the reminder over the picture.
    overlay_pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    frame_tex: Option<FrameTexture>,
    overlay: Option<Overlay>,
}

impl Gpu {
    async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .expect("create surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
            })
            .await
            .expect("no suitable GPU adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("extender-client-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                trace: wgpu::Trace::Off,
            })
            .await
            .expect("request device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frame-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frame-pl"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frame-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frame-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            overlay_pipeline,
            bgl,
            sampler,
            frame_tex: None,
            overlay: None,
        }
    }

    /// Put a reminder pill at the top of the window (replacing any other).
    fn show_hint(&mut self, text: &str) {
        let base = hint::rasterise(text, self.window.scale_factor());
        let size = wgpu::Extent3d { width: base.width, height: base.height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hint-tex"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_rgba(&self.queue, &texture, base.width, base.height, &base.rgba);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hint-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        self.overlay = Some(Overlay {
            base,
            texture,
            _view: view,
            bind_group,
            asked_at: Instant::now(),
            shown_at: None,
            uploaded: 1.0,
        });
    }

    fn clear_hint(&mut self) {
        self.overlay = None;
    }

    /// Advance the reminder's clock; whether it should be drawn this frame.
    fn tick_hint(&mut self) -> bool {
        let has_picture = self.frame_tex.is_some();
        let Some(ov) = self.overlay.as_mut() else { return false };
        if ov.shown_at.is_none() && (has_picture || ov.asked_at.elapsed() >= HINT_WAIT_FOR_PICTURE) {
            ov.shown_at = Some(Instant::now());
        }
        let visible = match ov.shown_at {
            Some(t) => hint::visibility(t.elapsed()),
            None => Some(1.0),
        };
        match visible {
            Some(v) => {
                if (v - ov.uploaded).abs() > 0.01 {
                    write_rgba(&self.queue, &ov.texture, ov.base.width, ov.base.height, &ov.base.faded(v));
                    ov.uploaded = v;
                }
                true
            }
            None => {
                self.overlay = None;
                false
            }
        }
    }

    fn ensure_texture(&mut self, w: u32, h: u32) {
        if let Some(ft) = &self.frame_tex {
            if ft.width == w && ft.height == h {
                return;
            }
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frame-tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.frame_tex = Some(FrameTexture {
            texture,
            _view: view,
            bind_group,
            width: w,
            height: h,
        });
    }

    fn render(&mut self, shared: &Shared) {
        // Pull the latest frame (if any) without holding the lock during upload.
        let next = shared.lock().ok().and_then(|mut g| g.take());
        if let Some(frame) = next {
            self.ensure_texture(frame.width, frame.height);
            let tex = &self.frame_tex.as_ref().unwrap().texture;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &frame.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(frame.width * 4),
                    rows_per_image: Some(frame.height),
                },
                wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
            );
        }

        let draw_hint = self.tick_hint();

        let surface_tex = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = surface_tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(ft) = &self.frame_tex {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &ft.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            if let (true, Some(ov)) = (draw_hint, &self.overlay) {
                // Top centre, 1:1 pixels; shrunk only if the window is narrower.
                let (sw, sh) = (self.config.width as f32, self.config.height as f32);
                let fit = (sw / ov.base.width as f32).min(1.0);
                let (w, h) = (ov.base.width as f32 * fit, ov.base.height as f32 * fit);
                if h <= sh {
                    let top = hint::TOP_MARGIN * self.window.scale_factor() as f32;
                    let y = top.min(sh - h).floor();
                    let x = ((sw - w) / 2.0).floor();
                    pass.set_viewport(x, y, w, h, 0.0, 1.0);
                    pass.set_pipeline(&self.overlay_pipeline);
                    pass.set_bind_group(0, &ov.bind_group, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        surface_tex.present();
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }
}

/// Upload tightly packed RGBA covering the whole of `texture`.
fn write_rgba(queue: &wgpu::Queue, texture: &wgpu::Texture, width: u32, height: u32, rgba: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

/// Pick the monitor whose native (physical-pixel) size to base the resolution
/// on. `index` selects from `available_monitors()` (in order); otherwise the
/// primary monitor is used. Falls back to the window's current monitor, then
/// [`FALLBACK_RES`], if enumeration comes up empty.
/// The chosen monitor's native pixel size and its scale factor (1.5 = 150%).
fn native_resolution(
    event_loop: &ActiveEventLoop,
    window: &Window,
    index: Option<usize>,
) -> ((u32, u32), f64) {
    let monitors: Vec<_> = event_loop.available_monitors().collect();
    if monitors.is_empty() {
        if let Some(m) = window.current_monitor() {
            let s = m.size();
            return ((s.width, s.height), m.scale_factor());
        }
        eprintln!("no monitors detected; reporting {}x{}", FALLBACK_RES.0, FALLBACK_RES.1);
        return (FALLBACK_RES, 1.0);
    }

    let primary = event_loop.primary_monitor();
    println!("available monitors:");
    for (i, m) in monitors.iter().enumerate() {
        let s = m.size();
        let name = m.name().unwrap_or_else(|| "<unnamed>".to_string());
        let tag = if primary.as_ref() == Some(m) { " (primary)" } else { "" };
        let pct = scale_percent(m.scale_factor());
        println!("  [{i}] {name} {}x{} at {pct}%{tag}", s.width, s.height);
    }

    let chosen = match index {
        Some(i) if i < monitors.len() => &monitors[i],
        Some(i) => {
            eprintln!("monitor index {i} out of range; using primary");
            primary.as_ref().unwrap_or(&monitors[0])
        }
        None => primary.as_ref().unwrap_or(&monitors[0]),
    };
    let s = chosen.size();
    ((s.width, s.height), chosen.scale_factor())
}

/// Scale `native` by `percent`, preserving aspect ratio. Both dimensions are
/// rounded down to even numbers (H.264 encoders require even width/height).
fn scaled_even(native: (u32, u32), percent: u32) -> (u32, u32) {
    let w = ((native.0 * percent / 100) & !1).max(2);
    let h = ((native.1 * percent / 100) & !1).max(2);
    (w, h)
}

/// Shrink `(w, h)` to fit inside the [`MAX_DECODE_DIM`] box, preserving aspect
/// ratio (dimensions stay even). A no-op for sizes that already fit — so only
/// oversized displays (4K+) are touched. Scaling by the tighter of the two
/// ratios caps the offending dimension, so ultrawide/tall displays are handled
/// too, not just total area.
fn cap_to_decodable(w: u32, h: u32) -> (u32, u32) {
    let (max_w, max_h) = MAX_DECODE_DIM;
    if w <= max_w && h <= max_h {
        return (w, h);
    }
    let scale = f64::min(f64::from(max_w) / f64::from(w), f64::from(max_h) / f64::from(h));
    let cw = (((f64::from(w) * scale) as u32) & !1).max(2);
    let ch = (((f64::from(h) * scale) as u32) & !1).max(2);
    (cw, ch)
}

/// Resolve the resolution to advertise: pick the monitor's native size, apply
/// the chosen [`SCALE_PRESETS`] entry (default `[0]`, native), then clamp it to
/// what openh264 can decode ([`cap_to_decodable`]). Prints the preset menu so
/// the user can re-run with a different `--res N`.
///
/// Also returns the chosen monitor's own scaling, as a percentage.
fn resolve_resolution(
    event_loop: &ActiveEventLoop,
    window: &Window,
    monitor_index: Option<usize>,
    res_index: Option<usize>,
    size: Option<(u32, u32)>,
) -> ((u32, u32), u16) {
    let (native, factor) = native_resolution(event_loop, window, monitor_index);
    let own_scale = scale_percent(factor);
    if let Some((w, h)) = size {
        let (cw, ch) = cap_to_decodable(w, h);
        if (cw, ch) != (w, h) {
            println!("capping {w}x{h} -> {cw}x{ch} for the openh264 decoder (max ~4K UHD)");
        }
        println!("reporting {cw}x{ch} (--size) to host");
        return ((cw, ch), own_scale);
    }

    println!("resolution presets (pick with --res N):");
    for (i, &pct) in SCALE_PRESETS.iter().enumerate() {
        let (w, h) = scaled_even(native, pct);
        println!("  [{i}] {w}x{h} ({pct}%)");
    }

    let idx = match res_index {
        Some(i) if i < SCALE_PRESETS.len() => i,
        Some(i) => {
            eprintln!("res index {i} out of range; using [0] (native)");
            0
        }
        None => 0,
    };
    let pct = SCALE_PRESETS[idx];
    let (w, h) = scaled_even(native, pct);
    let (cw, ch) = cap_to_decodable(w, h);
    if (cw, ch) != (w, h) {
        println!("capping {w}x{h} -> {cw}x{ch} for the openh264 decoder (max ~4K UHD)");
    }
    println!("reporting [{idx}] {cw}x{ch} ({pct}%) to host");
    ((cw, ch), own_scale)
}

struct App {
    shared: Shared,
    gpu: Option<Gpu>,
    input_tx: Sender<Input>,
    /// Taken in `resumed` once the resolution is known, then moved to the network
    /// thread. `None` after the network thread has started.
    input_rx: Option<Receiver<Input>>,
    /// Host address to connect to, plus the optional monitor and resolution-preset
    /// indices chosen on the command line.
    addr: String,
    monitor_index: Option<usize>,
    res_index: Option<usize>,
    /// `--size`: an exact pixel size, overriding the preset.
    size: Option<(u32, u32)>,
    /// `--scale`: the second screen's scaling; `None` = this screen's own.
    scale: Option<u16>,
    /// Which display the host should stream: a virtual second screen (default) or
    /// a mirror of the host's primary display (`--mirror`, remote-control mode).
    capture_mode: CaptureMode,
    /// The host's pairing PIN from `--pin` (0 = none given: a host this client
    /// has already paired with lets it in without one).
    pin: u32,
    /// Whether the pointer is locked and we're forwarding input to the host.
    grabbed: bool,
    /// `--fullscreen`: open full screen (on `--monitor` if given).
    start_fullscreen: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("ExtenderScreen client")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        // Now that winit can enumerate monitors, pick the resolution to advertise
        // and start the network thread (deferred from main until this is known).
        if let Some(input_rx) = self.input_rx.take() {
            let ((width, height), own_scale) = resolve_resolution(
                event_loop,
                &window,
                self.monitor_index,
                self.res_index,
                self.size,
            );
            // Things on the second screen look as big as on this one unless
            // `--scale` says otherwise. An older host ignores it.
            let scale = self.scale.unwrap_or(own_scale);
            if self.capture_mode == CaptureMode::VirtualDisplay {
                println!(
                    "scaling {scale}%{} (change with --scale N)",
                    if self.scale.is_none() { ", the same as this screen" } else { "" }
                );
            }
            let extras = HelloExtras { scale_percent: scale };
            let hello = ClientHello {
                protocol_version: protocol::PROTOCOL_VERSION,
                width,
                height,
                capture_mode: self.capture_mode,
                platform: protocol::ClientPlatform::current(),
                pin: self.pin,
                // The desktop client doesn't supply a device name yet.
                device_name: String::new(),
            };
            let addr = self.addr.clone();
            let shared = self.shared.clone();
            std::thread::spawn(move || run_network(addr, shared, input_rx, hello, extras));
        }

        let mut gpu = pollster::block_on(Gpu::new(window.clone()));
        if self.start_fullscreen {
            let monitor = self.monitor_index.and_then(|i| event_loop.available_monitors().nth(i));
            window.set_fullscreen(Some(Fullscreen::Borderless(monitor)));
            gpu.show_hint(HINT_FULLSCREEN);
        }
        self.gpu = Some(gpu);
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) if self.grabbed => {
                // Lost keyboard focus (e.g. a forwarded click focused an app on the
                // virtual screen) — release control so the cursor is never stuck and
                // local Esc/keys work again.
                let _ = gpu.window.set_cursor_grab(CursorGrabMode::None);
                gpu.window.set_cursor_visible(true);
                self.grabbed = false;
                gpu.clear_hint();
                println!("control mode OFF (focus lost)");
            }
            WindowEvent::Resized(size) => gpu.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                gpu.render(&self.shared);
                gpu.window.request_redraw();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if self.grabbed {
                    if let Some(button) = map_button(button) {
                        let _ = self.input_tx.send(Input::MouseButton {
                            button,
                            pressed: state == ElementState::Pressed,
                        });
                    }
                } else if state == ElementState::Pressed && button == MouseButton::Left {
                    // First click grabs the pointer to enter control mode.
                    match gpu.window.set_cursor_grab(CursorGrabMode::Locked) {
                        Ok(()) => {
                            gpu.window.set_cursor_visible(false);
                            self.grabbed = true;
                            gpu.show_hint(HINT_GRABBED);
                            println!("control mode ON (pointer locked) — press Esc to release");
                        }
                        Err(e) => eprintln!("could not lock the pointer: {e}"),
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.grabbed => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x, y),
                    MouseScrollDelta::PixelDelta(p) => ((p.x / 10.0) as f32, (p.y / 10.0) as f32),
                };
                let _ = self.input_tx.send(Input::Scroll { dx, dy });
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                let key = match event.physical_key {
                    PhysicalKey::Code(code) => Some(code),
                    PhysicalKey::Unidentified(_) => None,
                };
                if self.grabbed {
                    if key == Some(KeyCode::Escape) && pressed {
                        // Release control back to the local machine.
                        let _ = gpu.window.set_cursor_grab(CursorGrabMode::None);
                        gpu.window.set_cursor_visible(true);
                        self.grabbed = false;
                        if gpu.window.fullscreen().is_some() {
                            gpu.show_hint(HINT_FULLSCREEN_AGAIN);
                        } else {
                            gpu.clear_hint();
                        }
                        println!("control mode OFF");
                    } else if let Some(hid) = key.and_then(key_to_hid) {
                        // In control mode every other key goes to the host.
                        let _ = self.input_tx.send(Input::Key { code: hid, pressed });
                    }
                } else if pressed {
                    // Local window controls (F11 is reserved by macOS, so F/Esc).
                    match key {
                        Some(KeyCode::KeyF) => {
                            let fs = gpu.window.fullscreen().is_some();
                            gpu.window
                                .set_fullscreen((!fs).then(|| Fullscreen::Borderless(None)));
                            if fs {
                                gpu.clear_hint();
                            } else {
                                gpu.show_hint(HINT_FULLSCREEN);
                            }
                        }
                        Some(KeyCode::Escape) => {
                            gpu.window.set_fullscreen(None);
                            gpu.clear_hint();
                        }
                        // Arrows put this second screen on that side of the
                        // host's main display (the host remembers it). Only
                        // sent when asked: a host older than PlaceDisplay
                        // would stop reading this session's input.
                        Some(code) if self.capture_mode == CaptureMode::VirtualDisplay => {
                            if let Some(side) = arrow_side(code) {
                                println!("asking the host to put this screen {}", side.as_str());
                                let _ = self.input_tx.send(Input::PlaceDisplay { side });
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: DeviceId, event: DeviceEvent) {
        // In control mode, raw mouse motion drives the virtual cursor as deltas
        // (the OS cursor is locked, so WindowEvent::CursorMoved won't fire).
        if self.grabbed {
            if let DeviceEvent::MouseMotion { delta } = event {
                let _ = self
                    .input_tx
                    .send(Input::MouseMoveRelative { dx: delta.0 as f32, dy: delta.1 as f32 });
            }
        }
    }
}

/// Parse the command line: one positional `HOST_ADDR`, plus optional
/// Everything the command line can set.
struct Args {
    addr: String,
    monitor_index: Option<usize>,
    res_index: Option<usize>,
    /// `--size WxH`: an exact pixel size, instead of a `--res` preset.
    size: Option<(u32, u32)>,
    /// `--scale N`: how big things look on the second screen, in percent.
    /// `None` = the same as this screen's own scaling.
    scale: Option<u16>,
    capture_mode: CaptureMode,
    pin: u32,
    side: Option<DisplaySide>,
    /// `--allow-sleep`: let this screen turn off while it shows the host.
    allow_sleep: bool,
    /// `--fullscreen`: open full screen.
    fullscreen: bool,
}

/// `--monitor N` / `-m N`, `--res N` / `-r N`, `--size WxH`, `--scale N`,
/// `--pin NNNN` / `-p NNNN`, `--side left|right|above|below`, `--allow-sleep`,
/// `--fullscreen` / `-f` and `--mirror` flags.
fn parse_args() -> Args {
    let mut args = Args {
        addr: DEFAULT_ADDR.to_string(),
        monitor_index: None,
        res_index: None,
        size: None,
        scale: None,
        capture_mode: CaptureMode::VirtualDisplay,
        pin: 0,
        side: None,
        allow_sleep: false,
        fullscreen: false,
    };
    let mut addr: Option<String> = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--monitor" | "-m" => args.monitor_index = it.next().and_then(|s| s.parse().ok()),
            "--res" | "-r" => args.res_index = it.next().and_then(|s| s.parse().ok()),
            "--size" => {
                let text = it.next().unwrap_or_default();
                args.size = parse_size(&text);
                if args.size.is_none() {
                    eprintln!("ignoring --size {text:?}: expected WIDTHxHEIGHT, e.g. 2560x1600");
                }
            }
            "--scale" => {
                let text = it.next().unwrap_or_default();
                match text.trim().trim_end_matches('%').parse::<u16>() {
                    Ok(n) if (HelloExtras::MIN_SCALE..=HelloExtras::MAX_SCALE).contains(&n) => {
                        args.scale = Some(n);
                    }
                    _ => eprintln!("ignoring --scale {text:?}: expected a percentage from 100 to 300"),
                }
            }
            "--mirror" => args.capture_mode = CaptureMode::MirrorPrimary,
            "--allow-sleep" => args.allow_sleep = true,
            "--fullscreen" | "-f" => args.fullscreen = true,
            "--side" | "-s" => {
                let name = it.next().unwrap_or_default();
                args.side = DisplaySide::parse(&name);
                if args.side.is_none() {
                    eprintln!("ignoring --side {name:?}: expected left, right, above or below");
                }
            }
            "--pin" | "-p" => {
                let code = it.next().unwrap_or_default();
                match code.trim().parse::<u32>() {
                    Ok(n @ 1..=9999) => args.pin = n,
                    _ => eprintln!("ignoring --pin {code:?}: expected the host's 4-digit PIN"),
                }
            }
            _ if arg.starts_with('-') => eprintln!("ignoring unknown flag: {arg}"),
            _ if addr.is_none() => addr = Some(arg),
            _ => eprintln!("ignoring extra argument: {arg}"),
        }
    }
    if let Some(addr) = addr {
        args.addr = addr;
    }
    args
}

/// `2560x1600` (or `2560×1600`, `2560X1600`) → (2560, 1600), even-rounded.
fn parse_size(text: &str) -> Option<(u32, u32)> {
    let text = text.trim().replace(['×', 'X'], "x");
    let (w, h) = text.split_once('x')?;
    let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w >= 320 && h >= 240).then_some((w & !1, h & !1))
}

/// A monitor's scale factor (1.5 on a Windows screen set to 150%) as the
/// nearest percentage Windows offers, held to the supported range.
fn scale_percent(factor: f64) -> u16 {
    let pct = (factor * 100.0 / 25.0).round() * 25.0;
    (pct as u16).clamp(HelloExtras::MIN_SCALE, HelloExtras::MAX_SCALE)
}

fn main() {
    // The network thread starts in `resumed` once winit can enumerate monitors
    // (we need the chosen monitor's size before we can send the hello).
    let args = parse_args();
    let capture_mode = args.capture_mode;
    let shared: Shared = Arc::new(Mutex::new(None));
    let (input_tx, input_rx) = mpsc::channel::<Input>();
    // Queued now, sent as the first input once the session is up.
    if let (Some(side), CaptureMode::VirtualDisplay) = (args.side, capture_mode) {
        let _ = input_tx.send(Input::PlaceDisplay { side });
    }
    // Held for the life of the window (dropped when `main` returns).
    let _awake = (!args.allow_sleep).then(keep_awake::KeepAwake::hold);

    if capture_mode == CaptureMode::MirrorPrimary {
        println!("mirror mode: requesting the host's primary display (remote control)");
    }
    println!("controls: click to grab control · Esc to release · F (when not grabbed) = full screen on/off · Esc = leave full screen");
    if capture_mode == CaptureMode::VirtualDisplay {
        println!("          arrow keys (when not grabbed) = put this screen on that side of the host's main screen");
    }
    let event_loop = EventLoop::new().expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        shared,
        gpu: None,
        input_tx,
        input_rx: Some(input_rx),
        addr: args.addr,
        monitor_index: args.monitor_index,
        res_index: args.res_index,
        size: args.size,
        scale: args.scale,
        capture_mode,
        pin: args.pin,
        grabbed: false,
        start_fullscreen: args.fullscreen,
    };
    event_loop.run_app(&mut app).expect("run app");
}

#[cfg(test)]
mod arg_tests {
    use super::*;

    #[test]
    fn sizes_parse_in_the_usual_spellings() {
        assert_eq!(parse_size("2560x1600"), Some((2560, 1600)));
        assert_eq!(parse_size(" 1921 × 1081 "), Some((1920, 1080)));
        assert_eq!(parse_size("1920X1200"), Some((1920, 1200)));
        assert_eq!(parse_size("wide"), None);
        assert_eq!(parse_size("100x100"), None);
    }

    #[test]
    fn monitor_scaling_rounds_to_what_windows_offers() {
        assert_eq!(scale_percent(1.0), 100);
        assert_eq!(scale_percent(1.5), 150);
        assert_eq!(scale_percent(1.25), 125);
        assert_eq!(scale_percent(2.0), 200);
        assert_eq!(scale_percent(0.8), 100);
        assert_eq!(scale_percent(1.749), 175);
    }
}
