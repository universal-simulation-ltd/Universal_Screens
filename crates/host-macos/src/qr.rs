//! Branded QR codes for the host window — identical logic to `crates/host-windows/src/qr.rs`.

use eframe::egui;
use image::{imageops};

const LOGO_PNG: &[u8] = include_bytes!("../assets/unisim-icon.png");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

/// Build a QR of `text` with the Universal Screens app icon in the middle, as
/// an `egui::ColorImage`. Scanned *in the app* it deep-links to connect;
/// scanned with a plain camera it lands on the friendly `/screens/connect`
/// page. `None` if the text will not fit in a QR code.
///
/// The drawing lives in `extender-qr`, shared by all three hosts — this used
/// to be three copies of the same renderer, quietly drifting. Each code is
/// dealt a style at random from Universal QR's presets (James, 2026-11-05);
/// every one of them is decode-tested in that crate, because a style nobody
/// can scan would leave the user typing an address and a PIN by hand.
pub fn branded_qr_app(text: &str) -> Option<egui::ColorImage> {
    // The style showing now, so the next code is visibly a different one
    // rather than the same style re-dealt. Process-wide: there is one host
    // window, and the alternative is threading state through the UI for a
    // purely cosmetic choice.
    static LAST_STYLE: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);
    let last = LAST_STYLE.lock().ok().and_then(|g| *g);
    let preset = extender_qr::random_preset(last);
    if let Ok(mut g) = LAST_STYLE.lock() {
        *g = Some(preset.name);
    }
    let r = extender_qr::render(text, preset, Some(APP_ICON_PNG))?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [r.dim as usize, r.dim as usize],
        &r.rgba,
    ))
}
pub fn logo_image(size: u32) -> Option<egui::ColorImage> {
    decode_square(LOGO_PNG, size)
}

pub fn app_icon_image(size: u32) -> Option<egui::ColorImage> {
    decode_square(APP_ICON_PNG, size)
}

pub fn app_icon_rgba(size: u32) -> Option<Vec<u8>> {
    let logo = image::load_from_memory(APP_ICON_PNG)
        .ok()?
        .resize_exact(size, size, imageops::FilterType::Lanczos3)
        .to_rgba8();
    Some(logo.into_raw())
}

fn decode_square(png: &[u8], size: u32) -> Option<egui::ColorImage> {
    let rgba = image::load_from_memory(png)
        .ok()?
        .resize_exact(size, size, imageops::FilterType::Lanczos3)
        .to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [size as usize, size as usize],
        &rgba.into_raw(),
    ))
}
