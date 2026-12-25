//! A stand-in computer for the store pictures: it speaks the real protocol to
//! the real phone app, but shows an invented desktop (scenes/), so no real
//! screen is ever in a listing. 127.0.0.1 only.
//!   cargo run --release -- ../scenes film 9200
use extender_protocol::*;
use std::{fs, net::TcpListener, thread, time::Duration};

fn nals(raw: &[u8]) -> Vec<Vec<u8>> {
    let mut starts = vec![];
    let mut i = 0;
    while i + 3 <= raw.len() {
        if raw[i..i + 3] == [0, 0, 1] { starts.push(i + 3); i += 3 } else { i += 1 }
    }
    starts.iter().enumerate().map(|(n, &s)| {
        let mut e = starts.get(n + 1).map_or(raw.len(), |x| x - 3);
        while e > s && raw[e - 1] == 0 { e -= 1 }
        raw[s..e].to_vec()
    }).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, scene, port) = (a[1].clone(), a[2].clone(), a[3].clone());
    let load = |scene: &str| {
        let all = nals(&fs::read(format!("{dir}/{scene}.h264")).unwrap());
        let sets: Vec<_> = all.iter().filter(|n| matches!(n[0] & 31, 7 | 8)).cloned().collect();
        let mut data = vec![];
        for n in all.iter().filter(|n| n[0] & 31 == 5) { data.extend((n.len() as u32).to_be_bytes()); data.extend(n) }
        (sets, data)
    };
    let (main, side) = (load(&scene), load("side"));
    for s in TcpListener::bind(format!("127.0.0.1:{port}")).unwrap().incoming() {
        let (dir, main, side, scene) = (dir.clone(), main.clone(), side.clone(), scene.clone());
        thread::spawn(move || -> std::io::Result<()> {
            let mut c = extender_transport::accept(s?, 0)?;
            let (hello, _) = read_hello(&mut c)?;
            c.end_handshake()?;
            let mut w = c.try_clone()?;
            write_framed(&mut w, &Message::HostInfo { os: "macos".into(), name: "Living room Mac".into() })?;
            if hello.capture_mode == CaptureMode::ControlOnly {
                write_framed(&mut w, &Message::WindowList { windows: vec![(1, "Garden plan".into())] })?;
                for (slot, f) in [(-1, "slide1"), (0, "slide2"), (1, "slide3")] {
                    write_framed(&mut w, &Message::Snapshot { width: 1920, height: 1200, slot, data: fs::read(format!("{dir}/{f}.jpg"))? })?;
                }
            } else {
                // A second screen is its own display, the size the phone asks for.
                let extra = hello.capture_mode == CaptureMode::VirtualDisplay;
                let ((sets, data), height) = if extra { (side, 1080) } else { (main, 1200) };
                write_framed(&mut w, &Message::StreamStart { width: 1920, height, codec: Codec::H264, parameter_sets: sets })?;
                write_framed(&mut w, &Message::PointerFollowsTaps)?;
                if scene == "doc" {
                    let u = |v: f64| (v * 65535.0) as u16;
                    write_framed(&mut w, &Message::Focus { x: u(320. / 1920.), y: u(690. / 1200.), w: u(700. / 1920.), h: u(80. / 1200.) })?;
                }
                thread::spawn(move || {
                    let mut n = 0;
                    while write_framed(&mut w, &Message::Frame { pts_value: n, pts_timescale: 10, keyframe: true, data: data.clone() }).is_ok() {
                        n += 1;
                        thread::sleep(Duration::from_millis(100));
                    }
                });
            }
            while read_framed::<_, Input>(&mut c).is_ok() {}
            Ok(())
        });
    }
}
