//! senqua's design system, translated from limusic's own sources:
//! palette = `native/src/theme.css` (default preset, dark, hue 326) converted
//! from oklch to sRGB; metrics = `native/src/ui/{bar,sidebar,cards,home}.rs`
//! constants; fonts = the faces limusic bundles (Oxanium body, IBM Plex Sans
//! headings/lyrics, both OFL). Icons = Material Icons (Apache-2.0), addressed
//! by codepoint (egui's rasterizer has no ligatures). Every constant's
//! provenance is recorded in port/README.md and checked by port/ui_sim.py.
use std::sync::Arc;

use eframe::egui::{self, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Mesh, Pos2, Response, RichText, Sense, Stroke, Ui, Vec2};

// ------------------------------------------------------------- palette
// theme.css `.dark` + `.theme-default`, hue 326, via oklch->sRGB:
pub const BG: Color32 = Color32::from_rgb(0x0c, 0x09, 0x0c);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x1a, 0x17, 0x1a);
pub const CARD: Color32 = Color32::from_rgb(0x1d, 0x16, 0x1d);
pub const SECONDARY: Color32 = Color32::from_rgb(0x29, 0x26, 0x29);
pub const MUTED: Color32 = Color32::from_rgb(0x2b, 0x21, 0x2b);
pub const MUTED_FG: Color32 = Color32::from_rgb(0xa8, 0x9e, 0xa8);
pub const FG: Color32 = Color32::from_rgb(0xfa, 0xfa, 0xfa);
/// `--primary`: buttons and fills.
pub const PRIMARY: Color32 = Color32::from_rgb(0xa5, 0x00, 0x36);
/// `--sidebar-primary`: the vivid pink the screenshots show on pills/buttons.
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x20, 0x56);
/// `--primary-foreground`.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0xff, 0xf1, 0xf2);
/// `--border`: white at 10%.
pub const BORDER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 26);
/// The hover wash: the accent at a tenth over the surface (theme.rs `hover_wash`).
pub const HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 32, 86, 26);

// ------------------------------------------------------------- metrics
// bar.rs: CARD_H 68, CARD_TOP 8, CARD_SIDE 12, COVER = CARD_H-24, PLAY 32,
// CHIP 28, NEAR 28; ui/mod.rs: BAR_H = CARD_H+CARD_TOP+CARD_SIDE = 88;
// sidebar.rs: WIDE 240; cards.rs: PICK_W 192, PICK_TEXT 72, LIST_H 64,
// LIST_ART 48, CARD_W 160; home.rs: greeting 36px; bar.rs: title 14 semibold,
// artist 12 (text_xs), seek row 1.25rem.
pub const SIDEBAR_W: f32 = 240.0;
pub const TOPBAR_H: f32 = 52.0;
pub const BAR_H: f32 = 88.0;
pub const BAR_CARD_H: f32 = 68.0;
pub const BAR_COVER: f32 = 44.0;
pub const PLAY_BTN: f32 = 32.0;
pub const CHIP_H: f32 = 28.0;
pub const ICON_BTN: f32 = 28.0;
pub const PICK_W: f32 = 192.0;
pub const PICK_TEXT: f32 = 72.0;
pub const LIST_H: f32 = 64.0;
pub const LIST_ART: f32 = 48.0;
pub const BAR_CARD_MAX: f32 = 1120.0;
pub const GREET_SIZE: f32 = 36.0;

// ------------------------------------------------------------- type
/// Body (theme.css `--font-sans`: Oxanium).
pub fn sans() -> FontFamily {
    FontFamily::Name(Arc::from("oxanium"))
}
/// Medium (Oxanium 500).
pub fn sans_med() -> FontFamily {
    FontFamily::Name(Arc::from("oxanium-med"))
}
/// Semibold (Oxanium 600).
pub fn sans_semi() -> FontFamily {
    FontFamily::Name(Arc::from("oxanium-semi"))
}
/// Bold (Oxanium 700).
pub fn sans_bold() -> FontFamily {
    FontFamily::Name(Arc::from("oxanium-bold"))
}
/// Headings/lyrics (theme.css `--font-heading`: IBM Plex Sans).
pub fn head() -> FontFamily {
    FontFamily::Name(Arc::from("plex"))
}
/// IBM Plex Sans semibold.
pub fn head_semi() -> FontFamily {
    FontFamily::Name(Arc::from("plex-semi"))
}
/// IBM Plex Sans bold (big titles).
pub fn head_bold() -> FontFamily {
    FontFamily::Name(Arc::from("plex-bold"))
}
/// Material Icons (registered as its own family).
pub fn icons() -> FontFamily {
    FontFamily::Name(Arc::from("icons"))
}

pub fn text(s: &str, size: f32, family: FontFamily, color: Color32) -> RichText {
    RichText::new(s).font(FontId::new(size, family)).color(color)
}

// ------------------------------------------------------------- icons
// MaterialIcons-Regular.codepoints (google/material-design-icons, master):
pub const I_HOME: &str = "\u{e88a}";
pub const I_SEARCH: &str = "\u{e8b6}";
pub const I_QUEUE: &str = "\u{e03d}";
pub const I_LIBRARY: &str = "\u{e030}";
pub const I_PLAY: &str = "\u{e037}";
pub const I_PAUSE: &str = "\u{e034}";
pub const I_PREV: &str = "\u{e045}";
pub const I_NEXT: &str = "\u{e044}";
pub const I_SHUFFLE: &str = "\u{e043}";
pub const I_REPEAT: &str = "\u{e040}";
pub const I_REPEAT_ONE: &str = "\u{e041}";
pub const I_FAV: &str = "\u{e87d}";
pub const I_FAV_BORDER: &str = "\u{e87e}";
pub const I_VOLUME: &str = "\u{e050}";
pub const I_VOLUME_OFF: &str = "\u{e04f}";
pub const I_LYRICS: &str = "\u{ec0b}";
pub const I_MUSIC_NOTE: &str = "\u{e405}";
pub const I_CHEVRON_LEFT: &str = "\u{e5cb}";
pub const I_ADD: &str = "\u{e145}";
pub const I_CLOSE: &str = "\u{e5cd}";
pub const I_UP: &str = "\u{e5d8}";
pub const I_DOWN: &str = "\u{e5db}";

// ------------------------------------------------------------- widgets

/// A Material icon as text.
pub fn icon(codepoint: &str, size: f32, color: Color32) -> RichText {
    text(codepoint, size, icons(), color)
}

/// A borderless square icon button (bar.rs: NEAR = 28).
pub fn icon_btn(ui: &mut Ui, codepoint: &str, size: f32, color: Color32) -> Response {
    ui.add(
        Button::new(icon(codepoint, size, color))
            .fill(Color32::TRANSPARENT)
            .min_size(Vec2::splat(ICON_BTN)),
    )
}

/// A nav row (sidebar.rs `nav_item`): icon + name, lit with the accent pill.
pub fn nav_row(ui: &mut Ui, selected: bool, codepoint: &str, label: &str) -> Response {
    let size = Vec2::new(ui.available_width(), 36.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 9.0, ACCENT);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 9.0, HOVER);
    }
    let fg = if selected { ON_ACCENT } else { FG };
    let mut x = rect.left() + 14.0;
    let cy = rect.center().y;
    let ig = ui.painter().layout_no_wrap(
        codepoint.to_string(),
        FontId::new(18.0, icons()),
        fg,
    );
    ui.painter().galley(Pos2::new(x, cy - ig.size().y / 2.0), ig, fg);
    x += 18.0 + 12.0;
    let tg = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(14.0, sans_med()),
        fg,
    );
    ui.painter().galley(Pos2::new(x, cy - tg.size().y / 2.0), tg, fg);
    resp
}

/// A mood chip (home.rs: CHIP 28; limusic's chips are rounded pills).
pub fn chip(ui: &mut Ui, selected: bool, label: &str) -> Response {
    let txt = if selected {
        text(label, 13.0, sans_med(), ON_ACCENT)
    } else {
        text(label, 13.0, sans_med(), FG)
    };
    ui.add(
        Button::new(txt)
            .fill(if selected { ACCENT } else { SECONDARY })
            .corner_radius(CornerRadius::same(14))
            .min_size(Vec2::new(0.0, CHIP_H)),
    )
}

/// A section header (home.rs shelves): IBM Plex semibold.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(text(title, 20.0, head_semi(), FG));
    ui.add_space(4.0);
}

/// The floating play-bar card's frame (bar.rs: CARD over BG, radius 2xl).
pub fn bar_card_frame() -> Frame {
    Frame::default()
        .fill(CARD)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(egui::Margin::symmetric(12, 0))
        .outer_margin(egui::Margin::same(0))
}

/// A vertical two-stop gradient (the home hero's wash) as a mesh.
pub fn gradient(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Painting helper: centered text into a rect (cards, placeholders).
pub fn paint_centered(
    painter: &egui::Painter,
    rect: egui::Rect,
    s: &str,
    size: f32,
    family: FontFamily,
    color: Color32,
) {
    let gal = painter.layout_no_wrap(s.to_string(), FontId::new(size, family), color);
    let pos = Pos2::new(
        rect.center().x - gal.size().x / 2.0,
        rect.center().y - gal.size().y / 2.0,
    );
    painter.galley(pos, gal, color);
}

/// Truncates for display in tight rows.
pub fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Time-of-day greeting for the home hero (UTC hour — a small honest
/// approximation, mirrored by `port/ui_sim.py::greeting`).
pub fn greeting() -> &'static str {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match (now / 3600) % 24 {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// Mood chips on the home screen; tapping one refeds the home search.
pub const CHIPS: [&str; 10] = [
    "Focus", "Workout", "Chill", "Party", "Romance", "Sleep", "Commute",
    "Feel good", "Energy", "Unwind",
];

/// `c` at the given unmultiplied alpha (the accent washes, hero gradients).
pub fn wash(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// `c` at the given alpha, **premultiplied** — the form egui's mesh vertex
/// colors and painter fills expect ("sRGBA with premultiplied alpha",
/// epaint/src/mesh.rs:22). Feeding `wash()` (unmultiplied) into a mesh made
/// the home hero render as a hard red banner in v0.6.0.
pub fn pm(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((c.r() as u16 * alpha as u16) / 255) as u8,
        ((c.g() as u16 * alpha as u16) / 255) as u8,
        ((c.b() as u16 * alpha as u16) / 255) as u8,
        alpha,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_the_port() {
        // port/ui_sim.py recomputes these from limusic's oklch tokens; keep
        // the constants honest here too.
        assert_eq!(BG, Color32::from_rgb(0x0c, 0x09, 0x0c));
        assert_eq!(ACCENT, Color32::from_rgb(0xff, 0x20, 0x56));
        assert_eq!(PRIMARY, Color32::from_rgb(0xa5, 0x00, 0x36));
    }

    #[test]
    fn metrics_match_limusic_sources() {
        assert_eq!(BAR_H, 68.0 + 8.0 + 12.0);
        assert_eq!(BAR_COVER, 44.0);
        assert_eq!(SIDEBAR_W, 240.0);
        assert_eq!(PICK_W, 192.0);
        assert_eq!(LIST_H, 64.0);
        assert_eq!(LIST_ART, 48.0);
    }

    #[test]
    fn icon_codepoints_are_private_use() {
        for cp in [I_PLAY, I_PAUSE, I_HOME, I_SEARCH, I_FAV, I_SHUFFLE, I_REPEAT] {
            let c = cp.chars().next().unwrap() as u32;
            assert!((0xe000..=0xf8ff).contains(&c), "not a PUA codepoint: {c:#x}");
        }
    }

    #[test]
    fn pm_premultiplies() {
        let c = Color32::from_rgb(255, 0, 84);
        let p = pm(c, 128);
        assert_eq!(p.r(), 128); // 255*128/255
        assert_eq!(p.g(), 0);
        assert_eq!(p.b(), 42); // 84*128/255 = 42.1 -> 42
        assert_eq!(p.a(), 128);
        assert_eq!(pm(c, 0), Color32::TRANSPARENT);
    }

    #[test]
    fn truncate_adds_an_ellipsis() {
        assert_eq!(truncate("hi", 10), "hi");
        assert_eq!(truncate("abcdefghijk", 10), "abcdefghi…");
    }
}
