//! The look every host window shares: the iPhone app's page (grouped grey,
//! white cards, small grey capitals over each group, the app icon as the hero)
//! and the suite's own controls (`@unisim/sdk`), drawn in egui.
//!
//! James, 2026-12-19: "make it look and feel more in keeping with the iPhone
//! app"; "The buttons need stylising on the mac app … Apply unisim style chips,
//! dropdowns etc". Until then only the Mac had the phone's page (its own
//! `ios_look` module, 2026-12-17) and every control was egui's grey box; the
//! Windows and Linux hosts had neither. One module now, so the three cannot
//! drift.
//!
//! The controls copy the SDK's CSS, measured from it rather than eyeballed:
//! - **Orbit chip** (`chipStyles.ts` `.u-chip`): a box whose ends lean 20°,
//!   6px corners, a 1.5px slate ring with the orange arc on its leading edge;
//!   hover sweeps the arc further, a chosen one sweeps the whole way round on
//!   an 8% accent face with the label in the accent's text shade.
//! - **Button** (`buttonStyles.ts` `.u-btn`): the same lean, 8px corners, a
//!   1px slate line on the surface; Primary has the accent line, Danger the
//!   red label, Quiet no body until hovered.
//! - **Tick / Radio** (`toggleStyles.ts`): the slanted 26×22 box; a tick fills
//!   with the accent and carries a white mark, a chosen radio fills with no
//!   mark (suite rule, SDK 0.309.0).
//! - **Dropdown**: the field look (`fieldStyles.ts`) with a chevron, opening a
//!   card-coloured list whose chosen row carries the accent.
//!
//! Dark keeps the phone's neutral greys (iOS systemGroupedBackground) rather
//! than the SDK's slate, so the controls sit on the same page the cards do.

use eframe::egui;
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

use crate::BRAND;

// ── Colours ──────────────────────────────────────────────────────────────────

/// The page behind the cards (iOS systemGroupedBackground).
pub fn page(dark: bool) -> Color32 {
    if dark { Color32::BLACK } else { Color32::from_rgb(0xf2, 0xf2, 0xf7) }
}

/// A card (secondarySystemGroupedBackground).
pub fn card_fill(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x1c, 0x1c, 0x1e) } else { Color32::WHITE }
}

/// A card under the pointer: one step darker (lighter in dark), as a list row
/// highlights on the phone.
fn card_hover(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x2c, 0x2c, 0x2e) } else { Color32::from_rgb(0xf7, 0xf7, 0xfa) }
}

/// A filled field inside a card (the phone's `FilledField`).
pub fn field_fill(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x2c, 0x2c, 0x2e) } else { Color32::from_rgb(0xf2, 0xf2, 0xf7) }
}

/// Body text: the phone's near-black (or near-white), not egui's grey.
pub fn ink(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xf5, 0xf5, 0xf7) } else { Color32::from_rgb(0x11, 0x11, 0x13) }
}

/// Secondary text.
pub fn muted(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x8e, 0x8e, 0x93) } else { Color32::from_rgb(0x6c, 0x6c, 0x70) }
}

/// The accent as a line or an arc (SDK `--u-chip-accent`).
pub fn accent(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xff, 0x9a, 0x1f) } else { BRAND }
}

/// The accent as text (SDK `accent-text`: orange-700 light, ≥ 4.5:1 on white).
pub fn accent_text(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xff, 0xb2, 0x5c) } else { Color32::from_rgb(0xc2, 0x41, 0x0c) }
}

/// The resting ring round a chip or a button.
fn line(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x48, 0x48, 0x4a) } else { Color32::from_rgb(0xcb, 0xd5, 0xe1) }
}

/// A tick or radio box's empty edge (SDK `--_t-off`).
fn off(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x6b, 0x6f, 0x78) } else { Color32::from_rgb(0x8a, 0x85, 0x7d) }
}

/// Red, for a label that ends or removes something (SDK `crit`).
pub fn crit(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xf0, 0x64, 0x5a) } else { Color32::from_rgb(0xb3, 0x26, 0x1e) }
}

/// The accent at `pct`% over `base`: a chosen chip's face, a hover tint.
fn tint(dark: bool, pct: f32, base: Color32) -> Color32 {
    mix(base, accent(dark), pct / 100.0)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn faded(c: Color32, alpha: f32) -> Color32 {
    c.gamma_multiply(alpha)
}

/// The phone's bar (`SuiteBar.swift`, the SDK's BAR tokens): surface, rule
/// underneath, and the muted ink of "UNIVERSAL" and the chevron.
pub fn bar_surface(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x0f, 0x17, 0x2a) } else { Color32::WHITE }
}
/// The top bar's size. The brand strip (5pt, painted over the top of the
/// window) gets clear space under it before the bar's contents start, and
/// the row is centred in what is left (James, 2026-12-21: "a bit of padding
/// between top bar and lightbar, middle valign the items").
pub const NAVBAR_HEIGHT: f32 = 64.0;
pub const NAVBAR_TOP: f32 = 14.0;
pub const NAVBAR_BOTTOM: f32 = 8.0;

/// The bar's frame margins, with the given sides.
pub fn navbar_margin(left: f32, right: f32) -> egui::Margin {
    egui::Margin { left, right, top: NAVBAR_TOP, bottom: NAVBAR_BOTTOM }
}

/// One bar row, every item centred on the bar's middle line. egui's
/// `menu::bar` is only one button tall, so a taller item (the Actions pill)
/// grew it downwards and left the icon and title riding high.
pub fn navbar_row<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    ui.horizontal_centered(|ui| {
        let style = ui.style_mut();
        style.spacing.button_padding = egui::vec2(2.0, 0.0);
        style.visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        add_contents(ui)
    })
}

/// A bar menu that opens when the pointer rests on its `trigger`, as the
/// website's bar does, and on a click for touch and the keyboard (James,
/// 2026-12-22: "actions opens on hover but sub menus need click"). It closes
/// when the pointer leaves both the trigger and the menu, on Escape, on a
/// click outside, or when an item calls `ui.close_menu()`. Parts inside the
/// menu open on a click; that is up to `add`.
///
/// Built on egui's own menu (`BarState` / `MenuRoot`), only with our own
/// opening and closing, so `ui.close_menu()` and the menu's look carry over.
/// Returns whether the menu is showing.
pub fn hover_menu<R>(trigger: &Response, add: impl FnOnce(&mut Ui) -> R) -> bool {
    let ctx = trigger.ctx.clone();
    let bar_id = trigger.id.with("hover_menu");
    let mut bar = egui::menu::BarState::load(&ctx, bar_id);

    let open = bar.as_ref().is_some_and(|r| r.id == trigger.id);
    if !open && (trigger.hovered() || trigger.clicked()) {
        let frame = egui::Frame::menu(&ctx.style());
        let mut pos = trigger.rect.left_bottom();
        pos.x -= frame.total_margin().left;
        pos.y += ctx.style().spacing.menu_spacing;
        **bar = Some(egui::menu::MenuRoot::new(pos, trigger.id));
    }
    if bar.is_some() {
        // Keep a right-hand menu on screen: its width is known from the frame before.
        if let Some(root) = bar.as_ref() {
            let mut state = root.menu_state.write();
            let screen = ctx.screen_rect();
            if state.rect.width() > 0.0 && state.rect.right() > screen.right() - 8.0 {
                let w = state.rect.width();
                state.rect.min.x = (screen.right() - 8.0 - w).max(screen.left());
                state.rect.max.x = state.rect.min.x + w;
            }
        }
        // MenuRootManager::show draws it and closes it on an item's
        // close_menu() or a click elsewhere.
        let _ = bar.show(trigger, add);
    }
    if let Some(root) = bar.as_ref() {
        let menu = root.menu_state.read().rect;
        // The trigger, the menu and the gap between them, with a little give.
        let zone = trigger.rect.union(menu).expand(10.0);
        // Leaving closes it after the SDK's useHoverMenu delay (220 ms), so a
        // pointer that slips off on its way into the menu does not lose it.
        let outside = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| !zone.contains(p));
        let now = ctx.input(|i| i.time);
        let left_id = bar_id.with("left_at");
        let away = if outside {
            let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(left_id, || now));
            if now - since < 0.22 {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
            now - since >= 0.22
        } else {
            ctx.data_mut(|d| d.remove::<f64>(left_id));
            false
        };
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let pressed_outside = ctx.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !zone.contains(p))
        });
        // Typing in a field inside (Use my own PIN) keeps it open.
        if escape || pressed_outside || (away && !ctx.wants_keyboard_input()) {
            **bar = None;
        }
    }
    let showing = bar.is_some();
    bar.store(&ctx, bar_id);
    if showing {
        ctx.request_repaint();
    }
    showing
}

/// Put a too-small window back to its normal size, centred. Call it every
/// frame; it acts once, on the first frame.
///
/// eframe reopens the window at the size it was saved with (desktop-apps
/// playbook rule 1.16), but a window saved while minimised or hidden comes
/// back as a 64-point box in the corner (seen on Windows 2026-12-22), and
/// `with_min_inner_size` does not stop it, because the window is created at
/// that size before the minimum is ever checked.
pub fn rescue_window_size(ctx: &egui::Context, normal: Vec2, min: Vec2) {
    let id = egui::Id::new("rescue_window_size_done");
    if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        return;
    }
    // Not known yet on some first frames: try again next frame.
    let Some(inner) = ctx.input(|i| i.viewport().inner_rect) else { return };
    ctx.data_mut(|d| d.insert_temp(id, true));
    if inner.width() >= min.x && inner.height() >= min.y {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(normal));
    if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
        let pos = ((monitor - normal) / 2.0).max(Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
    }
}

pub fn bar_border(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x1e, 0x29, 0x3b) } else { Color32::from_rgb(0xe2, 0xe8, 0xf0) }
}
pub fn bar_muted(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x94, 0xa3, 0xb8) } else { Color32::from_rgb(0x47, 0x55, 0x69) }
}

// ── Fonts ────────────────────────────────────────────────────────────────────

/// Each OS's own interface font for all text, as the phone draws in the
/// system font, and a heavier face for headings and controls, which egui's
/// built-in font lacks. egui's own fonts stay behind them for any symbol the
/// system font does not have. A missing file leaves egui's fonts as they were.
///
/// - macOS: SF (SFNS.ttf) with Helvetica Neue Bold. SFNS is a variable font
///   and egui reads only its default (regular) instance, so its bold cannot
///   come from the same file.
/// - Windows: Segoe UI with Segoe UI Semibold.
/// - Linux: the first of Inter, Noto Sans, Cantarell, Ubuntu or DejaVu Sans
///   that is installed, with its bold.
pub fn install_fonts(ctx: &egui::Context) {
    let (regular, bold): (&[(&str, u32)], &[(&str, u32)]) = if cfg!(target_os = "macos") {
        (&[("/System/Library/Fonts/SFNS.ttf", 0)], &[("/System/Library/Fonts/HelveticaNeue.ttc", 1)])
    } else if cfg!(windows) {
        (&[(r"C:\Windows\Fonts\segoeui.ttf", 0)], &[(r"C:\Windows\Fonts\seguisb.ttf", 0), (r"C:\Windows\Fonts\segoeuib.ttf", 0)])
    } else {
        (
            &[
                ("/usr/share/fonts/truetype/inter/Inter-Regular.ttf", 0),
                ("/usr/share/fonts/opentype/inter/Inter-Regular.otf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
                ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
                ("/usr/share/fonts/google-noto/NotoSans-Regular.ttf", 0),
                ("/usr/share/fonts/cantarell/Cantarell-Regular.otf", 0),
                ("/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
            ],
            &[
                ("/usr/share/fonts/truetype/inter/Inter-SemiBold.ttf", 0),
                ("/usr/share/fonts/opentype/inter/Inter-SemiBold.otf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf", 0),
                ("/usr/share/fonts/noto/NotoSans-Bold.ttf", 0),
                ("/usr/share/fonts/google-noto/NotoSans-Bold.ttf", 0),
                ("/usr/share/fonts/cantarell/Cantarell-Bold.otf", 0),
                ("/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
            ],
        )
    };

    let first = |list: &[(&str, u32)]| {
        list.iter().find_map(|(path, index)| {
            std::fs::read(path).ok().map(|bytes| {
                let mut data = egui::FontData::from_owned(bytes);
                data.index = *index;
                data
            })
        })
    };

    let mut fonts = egui::FontDefinitions::default();
    if let Some(data) = first(regular) {
        fonts.font_data.insert("system".into(), data);
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "system".into());
        }
    }
    let mut heavy = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(data) = first(bold) {
        fonts.font_data.insert("system-bold".into(), data);
        heavy.insert(0, "system-bold".into());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), heavy);
    ctx.set_fonts(fonts);
}

/// The heavier face at `size`, for headings and controls.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

// ── The whole window ─────────────────────────────────────────────────────────

/// egui's own widgets in the phone's terms, for whatever is still drawn by
/// egui (text fields, menus, popups, windows, scroll bars): text in the
/// phone's ink, rounded fields on the grouped grey, card-coloured menus and
/// windows with a soft shadow, the accent for links and selected text.
/// Call each frame after the theme is set; it is cheap.
pub fn apply_style(ctx: &egui::Context) {
    let dark = ctx.style().visuals.dark_mode;
    ctx.style_mut(|s| {
        let v = &mut s.visuals;
        v.widgets.noninteractive.fg_stroke.color = ink(dark);
        v.hyperlink_color = accent_text(dark);
        v.selection.bg_fill = tint(dark, if dark { 30.0 } else { 18.0 }, card_fill(dark));
        v.selection.stroke = Stroke::new(1.0_f32, accent_text(dark));
        v.extreme_bg_color = field_fill(dark);
        v.faint_bg_color = field_fill(dark);
        v.panel_fill = page(dark);
        v.window_fill = card_fill(dark);
        v.window_stroke = Stroke::new(1.0_f32, if dark { Color32::from_rgb(0x2c, 0x2c, 0x2e) } else { Color32::from_rgb(0xe5, 0xe5, 0xea) });
        v.window_rounding = egui::Rounding::same(14.0);
        v.menu_rounding = egui::Rounding::same(12.0);
        let shadow = egui::Shadow {
            offset: Vec2::new(0.0, 6.0),
            blur: 24.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if dark { 120 } else { 38 }),
        };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        let w = &mut v.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.rounding = egui::Rounding::same(8.0);
            state.expansion = 0.0;
        }
        w.inactive.weak_bg_fill = field_fill(dark);
        w.inactive.bg_fill = field_fill(dark);
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke.color = ink(dark);
        w.hovered.weak_bg_fill = tint(dark, 10.0, field_fill(dark));
        w.hovered.bg_fill = tint(dark, 10.0, field_fill(dark));
        w.hovered.bg_stroke = Stroke::NONE;
        w.hovered.fg_stroke.color = ink(dark);
        w.active.weak_bg_fill = tint(dark, 16.0, field_fill(dark));
        w.active.bg_fill = tint(dark, 16.0, field_fill(dark));
        w.active.bg_stroke = Stroke::new(1.0_f32, accent(dark));
        w.active.fg_stroke.color = ink(dark);
        w.open.weak_bg_fill = tint(dark, 10.0, field_fill(dark));
        w.open.bg_stroke = Stroke::NONE;
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.menu_margin = egui::Margin::same(8.0);
        s.spacing.window_margin = egui::Margin::same(16.0);
        s.spacing.interact_size.y = 26.0;
        // A slim overlay scroll bar, as on a phone or a Mac: no track, a soft
        // rounded thumb in the ink colour that shows only while the pointer is
        // over a page that scrolls, and sits in the page's side margin (see
        // `page_scroll`) rather than over the cards. egui's default showed a
        // grey track and a solid ink thumb on hover. James, 2026-12-21.
        s.spacing.scroll = egui::style::ScrollStyle {
            floating: true,
            bar_width: 6.0,
            handle_min_length: 28.0,
            bar_inner_margin: 2.0,
            bar_outer_margin: 4.0,
            floating_width: 4.0,
            floating_allocated_width: 0.0,
            foreground_color: true,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.0,
            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.28,
            interact_handle_opacity: 0.45,
        };
    });
}

/// The window's scrolling page: the grouped grey, the column inset `side` from
/// each edge, and the scroll bar out in that inset, clear of the cards.
pub fn page_scroll<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(side, 0.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add(ui)
                })
                .inner
        })
        .inner
}

// ── The page's pieces ────────────────────────────────────────────────────────

/// A card the width of the column.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let dark = ui.visuals().dark_mode;
    egui::Frame::none()
        .fill(card_fill(dark))
        .rounding(16.0)
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The small grey capitals over a group, as "NEARBY" on the phone.
pub fn group_label(ui: &mut Ui, text: &str) {
    let dark = ui.visuals().dark_mode;
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(text.to_uppercase()).font(bold(11.5)).color(muted(dark)));
    });
    ui.add_space(2.0);
}

/// One row as its own card, as a saved computer on the phone: a tinted tile
/// with `icon` drawn in it, a title over a grey line, and an accent word on
/// the right. The whole card is the button, and it lightens under the pointer.
pub fn row_card(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    icon: Icon,
    title: &str,
    subtitle: &str,
    action: Option<&str>,
) -> Response {
    let dark = ui.visuals().dark_mode;
    let id = ui.make_persistent_id(("row-card", id));
    // Last frame's hover, so the fill can be chosen before the card is drawn.
    let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let shown = egui::Frame::none()
        .fill(if hovered { card_hover(dark) } else { card_fill(dark) })
        .rounding(16.0)
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                ui.painter().rect_filled(tile, 10.0, tint(dark, if dark { 18.0 } else { 12.0 }, card_fill(dark)));
                icon.paint(ui.painter(), tile.shrink(10.0), accent_text(dark));
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(title).font(bold(15.0)).color(ink(dark)));
                    ui.label(egui::RichText::new(subtitle).size(12.5).color(muted(dark)));
                });
                if let Some(action) = action {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(action).font(bold(14.0)).color(accent_text(dark)));
                    });
                }
            });
        });
    ui.add_space(8.0);
    let resp = ui.interact(shown.response.rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    focus_ring(ui, &resp, shown.response.rect, 16.0, false);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    if resp.hovered() != hovered {
        ui.ctx().data_mut(|d| d.insert_temp(id, resp.hovered()));
        ui.ctx().request_repaint();
    }
    resp
}

/// The orange capsule, as "Scan to connect" on the phone: the one prominent
/// action on a screen.
pub fn prominent_button(ui: &mut Ui, text: &str) -> Response {
    let width = ui.available_width().min(300.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        mix(BRAND, Color32::BLACK, 0.12)
    } else if resp.hovered() {
        mix(BRAND, Color32::BLACK, 0.06)
    } else {
        BRAND
    };
    ui.painter().rect_filled(rect, 22.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, bold(16.0), Color32::WHITE);
    focus_ring(ui, &resp, rect, 22.0, false);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The grey "Advanced" with a chevron that turns down when the fold is open.
pub fn disclosure(ui: &mut Ui, title: &str, open: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let galley = ui.painter().layout_no_wrap(title.to_owned(), FontId::proportional(14.0), muted(dark));
    let size = Vec2::new(galley.size().x + 18.0, galley.size().y.max(20.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let colour = if resp.hovered() { ink(dark) } else { muted(dark) };
    let text_pos = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, colour);
    let turn = ui.ctx().animate_bool_with_time(resp.id.with("turn"), open, 0.18);
    chevron(ui.painter(), Pos2::new(rect.right() - 6.0, rect.center().y), 4.0, turn, colour);
    focus_ring(ui, &resp, rect, 6.0, false);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, title));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A chevron centred on `c`: pointing right at `turn` 0, down at 1.
fn chevron(painter: &egui::Painter, c: Pos2, r: f32, turn: f32, colour: Color32) {
    let a = turn * std::f32::consts::FRAC_PI_2;
    let rot = |v: Vec2| Vec2::new(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
    let pts = [Vec2::new(-r * 0.5, -r), Vec2::new(r * 0.5, 0.0), Vec2::new(-r * 0.5, r)];
    let pts: Vec<Pos2> = pts.iter().map(|v| c + rot(*v)).collect();
    painter.add(Shape::line(pts, Stroke::new(1.6_f32, colour)));
}

/// "UNIVERSAL" over "Screens" and a chevron, as the phone's bar names the app
/// (SuiteBar.swift: eyebrow 9 bold tracked in the bar's muted ink, the name 15
/// semibold in the accent).
pub fn suite_title(dark: bool) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        "UNIVERSAL\n",
        0.0,
        egui::TextFormat {
            font_id: bold(9.5),
            color: bar_muted(dark),
            extra_letter_spacing: 0.9,
            ..Default::default()
        },
    );
    // Room for the chevron, which [`suite_title_chevron`] paints: the system
    // fonts egui reads have no chevron glyph.
    job.append("Screens     ", 0.0, egui::TextFormat { font_id: bold(16.0), color: accent_text(dark), ..Default::default() });
    job.into()
}

/// The muted chevron after [`suite_title`], on the name's line. Pass the
/// rect of the menu button the title was drawn in.
pub fn suite_title_chevron(ui: &Ui, rect: Rect, open: bool) {
    let dark = ui.visuals().dark_mode;
    let c = Pos2::new(rect.right() - 12.0, rect.bottom() - 11.0);
    chevron(ui.painter(), c, 3.5, if open { -1.0 } else { 1.0 }, bar_muted(dark));
}

// ── The website's navbar ─────────────────────────────────────────────────────
//
// The desktop hosts' top bar draws the SDK's UniversalAppsNavBar as the web
// apps show it on a wide screen (James, 2026-12-21: "Can the top bar use the
// SDK so it's same style and form as website?"). The SDK is React and these
// windows are egui, so the bar is redrawn from its numbers, not shared:
// the app's icon and its full name with a chevron on the left (the suite
// switcher), and on the right one slanted pill, "Actions ⌄" with the Tune
// glyph, opening one menu, then the UNI·SIM mark for what's new.

/// The bar's ink (SDK `BAR.text`).
pub fn bar_ink(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0xf1, 0xf5, 0xf9) } else { Color32::from_rgb(0x0f, 0x17, 0x2a) }
}

/// The product name as the website's bar sets it when there is room
/// (`productNameStyle`: 15px semibold in the bar's ink), with room after it for
/// [`nav_title_chevron`].
pub fn nav_title(dark: bool, name: &str) -> egui::WidgetText {
    egui::RichText::new(format!("{name}      ")).font(bold(15.5)).color(bar_ink(dark)).into()
}

/// The muted chevron after [`nav_title`]. Pass the rect it was drawn in.
pub fn nav_title_chevron(ui: &Ui, rect: Rect, open: bool) {
    let dark = ui.visuals().dark_mode;
    let c = Pos2::new(rect.right() - 12.0, rect.center().y + 1.0);
    chevron(ui.painter(), c, 3.5, if open { -1.0 } else { 1.0 }, bar_muted(dark));
}

/// The website's merged profile control (UserProfile.tsx `pillTriggerStyle`):
/// a 38px slanted pill holding the label, a chevron and the Tune glyph in a
/// slanted face, ringed like an Orbit chip. The accent arc runs further under
/// the pointer, and the whole way round while its menu is `open`.
pub fn nav_pill(ui: &mut Ui, label: &str, open: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let colour = if open { accent_text(dark) } else { bar_ink(dark) };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), bold(13.5), colour);
    // The SDK's padding: 20 at the leaning start, 7 between the parts, a 12px
    // chevron, the 28px face and 12 at the end.
    const FACE: f32 = 28.0;
    let width = 20.0 + galley.size().x + 7.0 + 12.0 + 7.0 + FACE + 12.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let target = if open {
            1.0
        } else if resp.hovered() {
            0.82
        } else {
            0.62
        };
        let sweep = ui.ctx().animate_value_with_time(resp.id.with("sweep"), target, 0.35);
        let base = bar_surface(dark);
        let fill = if open {
            tint(dark, if dark { 14.0 } else { 8.0 }, base)
        } else if resp.hovered() {
            tint(dark, 3.0, base)
        } else {
            base
        };
        let p = ui.painter();
        paint_slant(p, rect, 8.0, fill, Stroke::NONE);
        paint_orbit_ring(p, rect, 8.0, sweep, line(dark), accent(dark));
        let text_x = rect.left() + 20.0;
        p.galley(Pos2::new(text_x, rect.center().y - galley.size().y / 2.0 + 0.5), galley.clone(), colour);
        let chev = Pos2::new(text_x + galley.size().x + 7.0 + 6.0, rect.center().y);
        chevron(p, chev, 3.5, if open { -1.0 } else { 1.0 }, colour);
        let face = Rect::from_center_size(
            Pos2::new(rect.right() - 12.0 - FACE / 2.0, rect.center().y),
            Vec2::splat(FACE),
        );
        paint_slant(p, face, 6.0, tint(dark, if dark { 18.0 } else { 10.0 }, base), Stroke::NONE);
        tune_glyph(p, face.shrink(7.0), accent_text(dark), tint(dark, if dark { 18.0 } else { 10.0 }, base));
        focus_ring(ui, &resp, rect, 8.0, true);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The suite's Tune glyph (TuneGlyph.tsx): two sliders, their knobs at
/// opposite ends. `behind` fills the knobs so the track does not show through.
pub fn tune_glyph(p: &egui::Painter, r: Rect, colour: Color32, behind: Color32) {
    let s = Stroke::new(1.7_f32, colour);
    let at = |x: f32, y: f32| Pos2::new(r.left() + r.width() * x, r.top() + r.height() * y);
    let knob = r.width() * 0.14;
    for (y, kx) in [(0.28, 0.68), (0.72, 0.32)] {
        p.line_segment([at(0.0, y), at(1.0, y)], s);
        p.circle(at(kx, y), knob, behind, s);
    }
}

// ── Icons ────────────────────────────────────────────────────────────────────

/// The few line icons the window draws in tiles and on buttons, painted rather
/// than taken from a font: the system fonts egui can read have no symbols,
/// and emoji drew as colour pictures, where the phone uses one-colour SF
/// Symbols in the accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A computer screen on a stand.
    Display,
    /// Radio waves from a point (a computer found nearby).
    Nearby,
    /// A phone.
    Phone,
    /// A globe (remote access, another network).
    Globe,
}

impl Icon {
    /// Draw the icon to fill `r` in `colour`.
    pub fn paint(self, p: &egui::Painter, r: Rect, colour: Color32) {
        let s = Stroke::new(1.7_f32, colour);
        let at = |x: f32, y: f32| Pos2::new(r.left() + r.width() * x, r.top() + r.height() * y);
        match self {
            Icon::Display => {
                p.rect_stroke(Rect::from_min_max(at(0.04, 0.10), at(0.96, 0.72)), 3.0, s);
                p.line_segment([at(0.5, 0.72), at(0.5, 0.88)], s);
                p.line_segment([at(0.28, 0.92), at(0.72, 0.92)], s);
            }
            Icon::Nearby => {
                let c = at(0.5, 0.55);
                p.circle_filled(c, r.width() * 0.08, colour);
                for (rad, sweep) in [(0.24, 0.9), (0.42, 0.9)] {
                    for side in [-1.0f32, 1.0] {
                        let n = 8;
                        let pts: Vec<Pos2> = (0..=n)
                            .map(|i| {
                                let t = -sweep / 2.0 + sweep * i as f32 / n as f32;
                                c + Vec2::new(side * t.cos(), t.sin()) * r.width() * rad
                            })
                            .collect();
                        p.add(Shape::line(pts, s));
                    }
                }
            }
            Icon::Phone => {
                p.rect_stroke(Rect::from_min_max(at(0.26, 0.04), at(0.74, 0.96)), 3.5, s);
                p.line_segment([at(0.42, 0.84), at(0.58, 0.84)], s);
            }
            Icon::Globe => {
                let c = r.center();
                let rad = r.width().min(r.height()) * 0.46;
                p.circle_stroke(c, rad, s);
                p.line_segment([c - Vec2::new(rad, 0.0), c + Vec2::new(rad, 0.0)], s);
                let n = 16;
                let pts: Vec<Pos2> = (0..=n)
                    .map(|i| {
                        let t = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / n as f32;
                        c + Vec2::new(t.cos() * rad * 0.45, t.sin() * rad)
                    })
                    .collect();
                p.add(Shape::line(pts.clone(), s));
                let mirrored: Vec<Pos2> = pts.iter().map(|q| Pos2::new(2.0 * c.x - q.x, q.y)).collect();
                p.add(Shape::line(mirrored, s));
            }
        }
    }
}

// ── The slant ────────────────────────────────────────────────────────────────

/// tan 20°: how far the suite's chips, buttons and boxes lean per unit of height.
const LEAN: f32 = 0.363_970_23;

/// The outline of `rect` with `radius` corners, its ends leaning 20° as the
/// SDK's `skewX(-20deg)` leans them (top to the right, bottom to the left),
/// inset by half the lean so the slanted ends meet the box's corners.
/// Returned with each point's position before the lean, which is what the
/// chip's arc is measured on.
fn slant_outline(rect: Rect, radius: f32) -> Vec<(Pos2, Pos2)> {
    let inset = LEAN * rect.height() / 2.0;
    let r = rect.shrink2(Vec2::new(inset, 0.0));
    let radius = radius.min(r.height() / 2.0).min(r.width() / 2.0);
    let cy = r.center().y;
    let mut out = Vec::with_capacity(40);
    // Clockwise from the top-left corner's arc: top-left, top-right,
    // bottom-right, bottom-left; each a quarter circle in 8 steps.
    let corners = [
        (Pos2::new(r.left() + radius, r.top() + radius), 180.0f32),
        (Pos2::new(r.right() - radius, r.top() + radius), 270.0),
        (Pos2::new(r.right() - radius, r.bottom() - radius), 0.0),
        (Pos2::new(r.left() + radius, r.bottom() - radius), 90.0),
    ];
    for (c, start) in corners {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            let flat = Pos2::new(c.x + radius * a.cos(), c.y + radius * a.sin());
            let leaned = Pos2::new(flat.x - LEAN * (flat.y - cy), flat.y);
            out.push((flat, leaned));
        }
    }
    out
}

/// Fill (and optionally outline) the slanted shape.
fn paint_slant(p: &egui::Painter, rect: Rect, radius: f32, fill: Color32, stroke: Stroke) {
    let pts: Vec<Pos2> = slant_outline(rect, radius).into_iter().map(|(_, l)| l).collect();
    p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
    if stroke.width > 0.0 && stroke.color != Color32::TRANSPARENT {
        p.add(Shape::closed_line(pts, stroke));
    }
}

/// The keyboard-focus ring: the shape's outline in the accent, 2pt out, as the
/// SDK's `:focus-visible` outline. Drawn only while the widget has focus.
fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: f32, slanted: bool) {
    if !resp.has_focus() {
        return;
    }
    let dark = ui.visuals().dark_mode;
    let stroke = Stroke::new(2.0_f32, accent(dark));
    let out = rect.expand(3.0);
    if slanted {
        let pts: Vec<Pos2> = slant_outline(out, radius + 2.0).into_iter().map(|(_, l)| l).collect();
        ui.painter().add(Shape::closed_line(pts, stroke));
    } else {
        ui.painter().rect_stroke(out, radius + 2.0, stroke);
    }
}

/// The chip's ring: slate, with the accent arc along its leading edge. The
/// arc follows the SDK's conic gradient, `from 200deg at 14px 50%`: it fades
/// in at the bottom of the leading edge over the first 9% of the turn and runs
/// to `sweep` (62% at rest, 82% under the pointer, the whole way when chosen).
fn paint_orbit_ring(p: &egui::Painter, rect: Rect, radius: f32, sweep: f32, ring: Color32, arc: Color32) {
    let outline = slant_outline(rect, radius);
    let centre = Pos2::new(rect.left() + LEAN * rect.height() / 2.0 + 14.0, rect.center().y);
    let colour_at = |flat: Pos2| {
        let d = flat - centre;
        // CSS conic angles: 0 is up, clockwise.
        let deg = d.x.atan2(-d.y).to_degrees().rem_euclid(360.0);
        let t = (deg - 200.0).rem_euclid(360.0) / 360.0;
        if t < 0.09 {
            mix(ring, arc, t / 0.09)
        } else if t <= sweep {
            arc
        } else {
            ring
        }
    };
    let n = outline.len();
    for i in 0..n {
        let (fa, la) = outline[i];
        let (fb, lb) = outline[(i + 1) % n];
        let mid = Pos2::new((fa.x + fb.x) / 2.0, (fa.y + fb.y) / 2.0);
        p.line_segment([la, lb], Stroke::new(1.5_f32, colour_at(mid)));
    }
}

// ── Chips ────────────────────────────────────────────────────────────────────

/// The gap to leave between two chips' boxes so their slanted faces sit 4px
/// apart (suite rule, 2026-12-17): each face is inset by half its lean.
pub const CHIP_GAP: f32 = 4.0 - 2.0 * 5.0;

/// A row of chips, 4px apart along the slant, wrapping when it runs out of room.
pub fn chip_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = CHIP_GAP;
        add(ui)
    })
    .inner
}

/// An Orbit chip for a small action (Copy, Rename).
pub fn chip(ui: &mut Ui, text: &str) -> Response {
    orbit(ui, text, false, false, true, false)
}

/// A red-labelled chip, for an action that removes something (as the SDK's
/// Danger rank keeps Delete red). Not for stopping or cancelling: those stay
/// neutral (suite rule, 2026-11-19: red only when something is wrong).
pub fn danger_chip(ui: &mut Ui, text: &str) -> Response {
    orbit(ui, text, false, true, true, false)
}

/// An Orbit chip that is one of a set of choices; `on` when it is the chosen
/// one. Click to choose.
pub fn pick_chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    orbit(ui, text, on, false, true, true)
}

/// [`chip`], greyed out and not clickable when `enabled` is false.
pub fn chip_enabled(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    orbit(ui, text, false, false, enabled, false)
}

fn orbit(ui: &mut Ui, text: &str, on: bool, danger: bool, enabled: bool, pick: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let font = bold(12.5);
    let label = if danger {
        crit(dark)
    } else if on {
        accent_text(dark)
    } else {
        ink(dark)
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, label);
    let size = Vec2::new(galley.size().x + 34.0, 28.0f32.max(galley.size().y + 10.0));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let target = if on {
            1.0
        } else if enabled && resp.hovered() {
            0.82
        } else {
            0.62
        };
        let sweep = ui.ctx().animate_value_with_time(resp.id.with("sweep"), target, 0.35);
        let alpha = if enabled { 1.0 } else { 0.45 };
        let base = card_fill(dark);
        let face = if on {
            tint(dark, if dark { 14.0 } else { 8.0 }, base)
        } else if enabled && resp.is_pointer_button_down_on() {
            tint(dark, 6.0, base)
        } else {
            base
        };
        let p = ui.painter();
        paint_slant(p, rect, 6.0, faded(face, alpha), Stroke::NONE);
        paint_orbit_ring(p, rect, 6.0, sweep, faded(line(dark), alpha), faded(accent(dark), alpha));
        // Upright label, a touch right of centre as the SDK pads 16 / 18.
        let pos = Pos2::new(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0);
        p.galley(pos, galley, faded(label, alpha));
        focus_ring(ui, &resp, rect, 6.0, true);
    }
    resp.widget_info(|| {
        if pick {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, on, text)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text)
        }
    });
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

// ── Buttons ──────────────────────────────────────────────────────────────────

/// A button's rank (SDK `<Button variant>`). No rank is "secondary" in looks:
/// the default is the plain slanted body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    /// The plain body: surface, slate line.
    Default,
    /// The main action of a card: the accent line.
    Primary,
    /// No body until hovered.
    Quiet,
    /// Ends or removes something: red label, red line on hover.
    Danger,
}

/// A suite button: the slanted body, 32px high (the SDK's `--sm`, the size a
/// desktop card wants), a 13px semibold label.
pub fn button(ui: &mut Ui, text: &str, rank: Rank) -> Response {
    button_enabled(ui, true, text, rank)
}

/// [`button`], greyed out and not clickable when `enabled` is false.
pub fn button_enabled(ui: &mut Ui, enabled: bool, text: &str, rank: Rank) -> Response {
    let dark = ui.visuals().dark_mode;
    let fg = match rank {
        Rank::Danger => crit(dark),
        Rank::Quiet => muted(dark),
        _ => ink(dark),
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), bold(13.0), fg);
    let size = Vec2::new(galley.size().x + 36.0, 32.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let hover = enabled && resp.hovered();
        let down = enabled && resp.is_pointer_button_down_on();
        let surface = card_fill(dark);
        let (fill, edge) = match rank {
            Rank::Default => (surface, if hover { accent(dark) } else { line(dark) }),
            Rank::Primary => (if hover { tint(dark, 7.0, surface) } else { surface }, accent(dark)),
            Rank::Quiet => (if hover { field_fill(dark) } else { Color32::TRANSPARENT }, Color32::TRANSPARENT),
            Rank::Danger => (surface, if hover { crit(dark) } else { line(dark) }),
        };
        let fill = if down && rank != Rank::Quiet { tint(dark, 12.0, surface) } else { fill };
        let alpha = if enabled { 1.0 } else { 0.45 };
        let p = ui.painter();
        paint_slant(p, rect, 7.0, faded(fill, alpha), Stroke::new(1.0_f32, faded(edge, alpha)));
        let fg = if hover && rank == Rank::Quiet { ink(dark) } else { fg };
        let pos = rect.center() - galley.size() / 2.0;
        p.galley(pos, galley, faded(fg, alpha));
        focus_ring(ui, &resp, rect, 7.0, true);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

// ── Ticks and radios ─────────────────────────────────────────────────────────

/// A tick box with its label: the suite's slanted box, filled with the
/// accent and a white tick when on. The label is part of the target.
pub fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let mut resp = toggle_row(ui, *on, text, true);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// One choice of a pick-one set: the Tick's box, filled solid with no mark
/// when it is the chosen one (suite rule, SDK 0.309.0). Click to choose.
pub fn radio(ui: &mut Ui, on: bool, text: &str) -> Response {
    toggle_row(ui, on, text, false)
}

fn toggle_row(ui: &mut Ui, on: bool, text: &str, mark: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let wrap = ui.available_width() - 36.0;
    let galley = ui.painter().layout(text.to_owned(), FontId::proportional(13.5), ink(dark), wrap.max(80.0));
    let height = galley.size().y.max(24.0);
    let size = Vec2::new(26.0 + 10.0 + galley.size().x, height);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let fill_t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.15);
        let box_rect = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + (height.min(24.0) - 22.0) / 2.0 + 1.0), Vec2::new(26.0, 22.0));
        let edge = if on { accent(dark) } else if resp.hovered() { accent(dark) } else { off(dark) };
        let fill = if fill_t > 0.0 { faded(accent(dark), fill_t) } else { Color32::TRANSPARENT };
        let p = ui.painter();
        let outline: Vec<Pos2> = slant_outline(box_rect, 5.0).into_iter().map(|(_, l)| l).collect();
        if fill != Color32::TRANSPARENT {
            p.add(Shape::convex_polygon(outline.clone(), fill, Stroke::NONE));
        }
        p.add(Shape::closed_line(outline, Stroke::new(1.5_f32, edge)));
        if mark && fill_t > 0.0 {
            let c = box_rect.center();
            let pts = vec![c + Vec2::new(-4.5, 0.2), c + Vec2::new(-1.2, 3.4), c + Vec2::new(4.8, -3.6)];
            p.add(Shape::line(pts, Stroke::new(2.2_f32, faded(Color32::WHITE, fill_t))));
        }
        p.galley(Pos2::new(rect.left() + 36.0, rect.top() + (height - galley.size().y) / 2.0), galley, ink(dark));
        focus_ring(ui, &resp, box_rect, 5.0, true);
    }
    let kind = if mark { egui::WidgetType::Checkbox } else { egui::WidgetType::RadioButton };
    resp.widget_info(|| egui::WidgetInfo::selected(kind, true, on, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ── Dropdowns ────────────────────────────────────────────────────────────────

/// Where a screen sits, picked on a map rather than from a list: the screen it
/// is placed against in the middle (`centre`, e.g. "Main screen"), one tile on
/// each side. The chosen side is filled in the accent with a display in it.
/// With `clearable`, clicking the chosen side again clears the choice (None,
/// "where it was"). Returns the new choice when one is clicked.
pub fn side_picker(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    centre: &str,
    current: Option<extender_protocol::DisplaySide>,
    clearable: bool,
) -> Option<Option<extender_protocol::DisplaySide>> {
    use extender_protocol::DisplaySide as S;
    let dark = ui.visuals().dark_mode;
    let id = ui.make_persistent_id(id);
    // Columns and rows: each side tile shares an edge's length with the middle,
    // so a chosen tile reads as a screen pushed up against it.
    let (side_w, mid_w, side_h, mid_h, gap) = (58.0, 92.0, 38.0, 56.0, 6.0);
    let size = Vec2::new(side_w * 2.0 + mid_w + gap * 2.0, side_h * 2.0 + mid_h + gap * 2.0);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let x = [area.left(), area.left() + side_w + gap, area.left() + side_w + mid_w + gap * 2.0];
    let y = [area.top(), area.top() + side_h + gap, area.top() + side_h + mid_h + gap * 2.0];
    let middle = Rect::from_min_size(Pos2::new(x[1], y[1]), Vec2::new(mid_w, mid_h));

    // The screen it sits against: a plain display, named.
    let p = ui.painter();
    p.rect(middle, 8.0, field_fill(dark), Stroke::new(1.5_f32, line(dark)));
    let label = p.layout(centre.to_owned(), FontId::proportional(11.5), muted(dark), mid_w - 10.0);
    p.galley(middle.center() - label.size() / 2.0, label, muted(dark));

    let mut picked = None;
    for (side, rect, turn, name) in [
        (S::Left, Rect::from_min_size(Pos2::new(x[0], y[1]), Vec2::new(side_w, mid_h)), 2.0, "Left"),
        (S::Right, Rect::from_min_size(Pos2::new(x[2], y[1]), Vec2::new(side_w, mid_h)), 0.0, "Right"),
        (S::Above, Rect::from_min_size(Pos2::new(x[1], y[0]), Vec2::new(mid_w, side_h)), 3.0, "Above"),
        (S::Below, Rect::from_min_size(Pos2::new(x[1], y[2]), Vec2::new(mid_w, side_h)), 1.0, "Below"),
    ] {
        let on = current == Some(side);
        let resp = ui.interact(rect, id.with(name), Sense::click());
        let hover = ui.ctx().animate_bool_with_time(id.with((name, "h")), resp.hovered(), 0.12);
        let fill_t = ui.ctx().animate_bool_with_time(id.with((name, "on")), on, 0.18);
        let p = ui.painter();
        let rest = card_fill(dark);
        let fill = mix(mix(rest, tint(dark, 8.0, rest), hover), accent(dark), fill_t);
        let border = mix(mix(line(dark), accent_text(dark), hover), accent(dark), fill_t);
        p.rect(rect, 8.0, fill, Stroke::new(1.5_f32, border));
        if fill_t > 0.5 {
            let icon = Rect::from_center_size(rect.center(), Vec2::splat(rect.height().min(rect.width()) * 0.55));
            Icon::Display.paint(p, icon, faded(Color32::WHITE, (fill_t - 0.5) * 2.0));
        } else {
            // An arrow pointing away from the middle: this way.
            chevron(p, rect.center(), 4.5, turn, faded(mix(muted(dark), accent_text(dark), hover), 1.0 - fill_t * 2.0));
        }
        focus_ring(ui, &resp, rect, 8.0, false);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = if on && clearable { resp.on_hover_text("Click again for where it was") } else { resp };
        if resp.clicked() {
            picked = Some(if on && clearable { None } else { Some(side) });
        }
    }
    picked
}

/// A dropdown: a filled field showing `selected` with a chevron, opening a
/// card-coloured list under it. Fill the list with [`dropdown_item`]s; a
/// click on one closes the list.
pub fn dropdown<R>(ui: &mut Ui, id: impl std::hash::Hash, selected: &str, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let dark = ui.visuals().dark_mode;
    let popup_id = ui.make_persistent_id(("dropdown", id));
    let open = ui.memory(|m| m.is_popup_open(popup_id));
    let galley = ui.painter().layout_no_wrap(selected.to_owned(), FontId::proportional(13.5), ink(dark));
    let size = Vec2::new(galley.size().x + 40.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if open || resp.hovered() { tint(dark, 8.0, field_fill(dark)) } else { field_fill(dark) };
        let stroke = if open { Stroke::new(1.0_f32, accent(dark)) } else { Stroke::NONE };
        ui.painter().rect(rect, 8.0, fill, stroke);
        ui.painter().galley(Pos2::new(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, ink(dark));
        let turn = ui.ctx().animate_bool_with_time(popup_id.with("turn"), open, 0.15);
        chevron(ui.painter(), Pos2::new(rect.right() - 14.0, rect.center().y), 3.5, 1.0 - 2.0 * turn, muted(dark));
        focus_ring(ui, &resp, rect, 8.0, false);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, selected));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup::popup_below_widget(ui, popup_id, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(rect.width().max(160.0));
        ui.spacing_mut().item_spacing.y = 2.0;
        add(ui)
    })
}

/// One row of a [`dropdown`]'s list: the chosen one in the accent with a dot.
pub fn dropdown_item(ui: &mut Ui, text: &str, chosen: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let colour = if chosen { accent_text(dark) } else { ink(dark) };
    let font = if chosen { bold(13.5) } else { FontId::proportional(13.5) };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, colour);
    let width = ui.available_width().max(galley.size().x + 36.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, field_fill(dark));
    }
    if chosen {
        ui.painter().circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 3.0, accent(dark));
    }
    ui.painter().galley(Pos2::new(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, colour);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slant_leans_top_right_and_stays_inside_the_box() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(100.0, 28.0));
        let pts = slant_outline(rect, 6.0);
        let top = pts.iter().map(|(_, l)| *l).filter(|p| p.y < 1.0).map(|p| p.x).fold(f32::MIN, f32::max);
        let bottom = pts.iter().map(|(_, l)| *l).filter(|p| p.y > 27.0).map(|p| p.x).fold(f32::MIN, f32::max);
        assert!(top > bottom, "the top edge sits right of the bottom edge");
        for (_, l) in pts {
            assert!(l.x >= -0.01 && l.x <= 100.01, "{l:?} overhangs the box");
        }
    }

    #[test]
    fn chips_sit_four_points_apart_along_the_slant() {
        // Two faces, each inset by half the lean of a 28pt chip (≈ 5.1).
        let inset = LEAN * 28.0 / 2.0;
        assert!((CHIP_GAP + 2.0 * inset - 4.0).abs() < 0.3);
    }

    #[test]
    fn a_chosen_tint_is_mostly_the_base() {
        let c = tint(false, 8.0, Color32::WHITE);
        assert!(c.r() > 240 && c.g() > 230 && c.b() > 220, "{c:?}");
    }
}
