//! Font loading: the faces limusic bundles (Oxanium body, IBM Plex Sans
//! headings/lyrics — both OFL, shipped with their license texts in
//! assets/fonts/) plus Material Icons (Apache-2.0) for UI glyphs, registered
//! as named families so widgets can address weights directly
//! (`RichText::font(FontId::new(size, theme::sans_semi()))`).
//!
//! Two rules this module must keep (both broke in v0.6.0 and produced tofu):
//! 1. **Every family named in `theme.rs` must be registered here** — the
//!    `icons` family was named but never registered, so every icon rendered
//!    as a missing-glyph box. The tests below enforce it.
//! 2. **The builtin emoji font must ride at the end of every fallback
//!    chain** — dropping it from the chain turned emoji in track titles
//!    into tofu. The builtin names are read from `FontDefinitions::default()`
//!    at runtime so they follow egui's feature flags
//!    (`builtin_font_names`, epaint font_definitions.rs:210).
//!
//! egui 0.38.1 APIs verified from source: `FontData::from_static`
//! (epaint/src/text/font_data.rs:31), `FontTweak` (font_tweak.rs:12, Default
//! impl at 101), `FontDefinitions { font_data, families }`
//! (font_definitions.rs:47-59), `FontFamily::Name(Arc<str>)`
//! (font_id.rs:80), `Context::set_fonts` (context.rs:2524),
//! `set_visuals_of(Theme, visuals)` (context.rs:2710).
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

/// The builtin egui font names (latin + emoji), read at runtime so they
/// follow the `monochrome_emoji_fonts` feature flag.
fn builtin_fallbacks() -> Vec<String> {
    let defs = FontDefinitions::default();
    defs.font_data
        .keys()
        .filter(|n| {
            !n.starts_with("oxanium")
                && !n.starts_with("plex")
                && n.as_str() != "icons"
        })
        .cloned()
        .collect()
}

/// The fallback chain for a text family: the face for its weight, the base
/// weight, then icons (PUA glyphs), then the builtin emoji/latin fonts.
fn chain(weight: &str, base: &str) -> Vec<String> {
    let mut out = vec![weight.to_string(), base.to_string(), "icons".to_string()];
    out.extend(builtin_fallbacks());
    out
}

/// Builds the definitions (pure, so tests can inspect it).
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in FONTS {
        fonts.font_data.insert(
            (*name).to_string(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
    }
    // Named families: one per weight; icons and the builtin emoji fonts ride
    // at the end of every chain.
    for (family, weight, base) in [
        ("oxanium", "oxanium-400", "oxanium-400"),
        ("oxanium-med", "oxanium-500", "oxanium-400"),
        ("oxanium-semi", "oxanium-600", "oxanium-400"),
        ("oxanium-bold", "oxanium-700", "oxanium-400"),
        ("plex", "plex-400", "plex-400"),
        ("plex-med", "plex-500", "plex-400"),
        ("plex-semi", "plex-600", "plex-400"),
        ("plex-bold", "plex-700", "plex-400"),
        ("icons", "icons", "icons"),
    ] {
        let list = if family == "icons" {
            let mut l = vec!["icons".to_string()];
            l.extend(builtin_fallbacks());
            l
        } else {
            chain(weight, base)
        };
        fonts
            .families
            .entry(FontFamily::Name(family.into()))
            .or_default()
            .extend(list);
    }
    // The default proportional family: Oxanium body first, then icons, then
    // the builtins (emoji included) — so any text renders everything.
    let prop = fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    prop.insert(0, "oxanium-400".to_string());
    prop.insert(1, "oxanium-500".to_string());
    prop.push("icons".to_string());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.push("icons".to_string());
    fonts
}

/// Registers the families on `ctx`. Safe to call once at startup.
pub fn install(ctx: &eframe::egui::Context) {
    ctx.set_fonts(definitions());
}

/// Applies the dark visuals with limusic's palette to egui's dark theme.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_family_is_registered() {
        let defs = definitions();
        for family in [
            theme::sans(),
            theme::sans_med(),
            theme::sans_semi(),
            theme::sans_bold(),
            theme::head(),
            theme::head_semi(),
            theme::head_bold(),
            theme::icons(),
        ] {
            let list = defs
                .families
                .get(&family)
                .unwrap_or_else(|| panic!("family {family:?} not registered"));
            assert!(!list.is_empty(), "family {family:?} has no fonts");
        }
    }

    #[test]
    fn icons_family_maps_to_the_icon_font() {
        let defs = definitions();
        let list = defs
            .families
            .get(&theme::icons())
            .expect("icons family registered");
        assert_eq!(list[0], "icons");
        assert!(defs.font_data.contains_key("icons"));
    }

    #[test]
    fn every_named_family_ends_on_a_builtin() {
        let defs = definitions();
        let builtin = builtin_fallbacks();
        assert!(
            builtin.iter().any(|n| n.contains("emoji") || n.contains("Emoji")),
            "egui bundled no emoji font? builtins: {builtin:?}"
        );
        for (family, list) in &defs.families {
            if matches!(family, FontFamily::Name(_)) {
                let last = list.last().expect("non-empty chain");
                assert!(
                    builtin.contains(last),
                    "{family:?} does not end on a builtin fallback: {list:?}"
                );
            }
        }
    }
}
