//! Font loading: the faces limusic bundles (Oxanium body, IBM Plex Sans
//! headings/lyrics — both OFL, shipped with their license texts in
//! assets/fonts/) plus Material Icons (Apache-2.0) for UI glyphs, registered
//! as named families so widgets can address weights directly
//! (`RichText::font(FontId::new(size, theme::sans_semi()))`).
//!
//! egui 0.38.1 APIs verified from source: `FontData::from_static`
//! (epaint/src/text/font_data.rs:31), `FontTweak` (font_tweak.rs:12, Default
//! impl at 101), `FontDefinitions { font_data, families }`
//! (font_definitions.rs:47-59), `FontFamily::Name(Arc<str>)`
//! (font_id.rs:80), `Context::set_fonts` (context.rs:2524).
use eframe::egui::{FontData, FontDefinitions, FontFamily};

use crate::theme;

/// The embedded font files (compile-time; nothing touches the disk).
const FONTS: &[(&str, &[u8])] = &[
    ("oxanium-400", include_bytes!("../assets/fonts/Oxanium-400.ttf")),
    ("oxanium-500", include_bytes!("../assets/fonts/Oxanium-500.ttf")),
    ("oxanium-600", include_bytes!("../assets/fonts/Oxanium-600.ttf")),
    ("oxanium-700", include_bytes!("../assets/fonts/Oxanium-700.ttf")),
    ("plex-400", include_bytes!("../assets/fonts/IBMPlexSans-400.ttf")),
    ("plex-500", include_bytes!("../assets/fonts/IBMPlexSans-500.ttf")),
    ("plex-600", include_bytes!("../assets/fonts/IBMPlexSans-600.ttf")),
    ("plex-700", include_bytes!("../assets/fonts/IBMPlexSans-700.ttf")),
    ("icons", include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf")),
];

/// Registers the families on `ctx`. Safe to call once at startup.
pub fn install(ctx: &eframe::egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in FONTS {
        fonts
            .font_data
            .insert(
                (*name).to_string(),
                std::sync::Arc::new(FontData::from_static(bytes)),
            );
    }
    // Named families: one per weight, icons as the glyph fallback so a
    // missing icon in a face still renders.
    for (family, names) in [
        ("oxanium", &["oxanium-400", "oxanium-500", "icons"][..]),
        ("oxanium-med", &["oxanium-500", "oxanium-400", "icons"][..]),
        ("oxanium-semi", &["oxanium-600", "oxanium-400", "icons"][..]),
        ("oxanium-bold", &["oxanium-700", "oxanium-400", "icons"][..]),
        ("plex", &["plex-400", "plex-500", "icons"][..]),
        ("plex-med", &["plex-500", "plex-400", "icons"][..]),
        ("plex-semi", &["plex-600", "plex-400", "icons"][..]),
        ("plex-bold", &["plex-700", "plex-400", "icons"][..]),
    ] {
        fonts
            .families
            .entry(FontFamily::Name(family.into()))
            .or_default()
            .extend(names.iter().map(|n| (*n).to_string()));
    }
    // The default proportional family: Oxanium body first, then Material
    // Icons so icon glyphs work anywhere (they are private-use codepoints,
    // missing from text faces).
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "oxanium-400".to_string());
    prop.push("icons".to_string());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.push("icons".to_string());
    ctx.set_fonts(fonts);
}

/// Applies the dark theme with limusic's palette to egui's visuals.
pub fn apply_visuals(ctx: &eframe::egui::Context) {
    ctx.set_visuals_of(eframe::egui::Theme::Dark, {
        let mut v = eframe::egui::Visuals::dark();
        v.panel_fill = theme::BG;
        v.window_fill = theme::CARD;
        v.extreme_bg_color = theme::SECONDARY; // slider wells
        v.faint_bg_color = theme::MUTED; // striped/alt rows
        v.selection.bg_fill = theme::ACCENT;
        v.selection.stroke = eframe::egui::Stroke::NONE;
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = theme::BG;
        w.noninteractive.fg_stroke.color = theme::FG;
        w.noninteractive.bg_stroke.color = theme::BORDER;
        w.inactive.bg_fill = theme::SECONDARY;
        w.inactive.fg_stroke.color = theme::FG;
        w.hovered.bg_fill = theme::MUTED;
        w.hovered.fg_stroke.color = theme::FG;
        w.hovered.bg_stroke.color = theme::ACCENT;
        w.active.bg_fill = theme::PRIMARY;
        w.active.fg_stroke.color = theme::ON_ACCENT;
        v
    });
}
