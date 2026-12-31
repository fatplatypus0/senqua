//! Aura theme: near-black ink under a color field taken from the current artwork,
//! white text at a few opacities, and an accent picked from the cover.

use eframe::egui::{Color32, FontFamily};
use std::collections::HashSet;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The corner radius scale, set from settings and read by every rounded surface. 1.0 is the app's usual.
static RADIUS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
/// The chosen interface face, by the name it is registered under.
static UI_FONT: RwLock<Option<String>> = RwLock::new(None);
/// The chosen heading and lyrics face.
static HEADING_FONT: RwLock<Option<String>> = RwLock::new(None);

/// The faces the app bundles, offered in the font pickers.
pub const FACES: &[&str] = &["bricolage", "european", "instrument", "dmmono"];

pub fn set_radius(scale: f32) {
    RADIUS.store(scale.clamp(0.5, 1.5).to_bits(), Ordering::Relaxed);
}

pub fn radius() -> f32 {
    f32::from_bits(RADIUS.load(Ordering::Relaxed)).clamp(0.5, 1.5)
}

pub fn set_fonts(ui: &str, heading: &str) {
    *UI_FONT.write().unwrap_or_else(|e| e.into_inner()) = if ui.is_empty() { None } else { Some(ui.to_owned()) };
    *HEADING_FONT.write().unwrap_or_else(|e| e.into_inner()) = if heading.is_empty() { None } else { Some(heading.to_owned()) };
}

pub fn ui_font() -> Option<String> {
    UI_FONT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn heading_font() -> Option<String> {
    HEADING_FONT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The family names `style` has registered: the bundled faces and the user's own. Text can only be drawn in these.
static FAMILIES: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(|| RwLock::new(HashSet::new()));

/// Records the faces that can be drawn. `style` calls it once its fonts are in.
pub fn register_families<'a>(names: impl Iterator<Item = &'a str>) {
    *FAMILIES.write().unwrap_or_else(|e| e.into_inner()) = names.map(str::to_owned).collect();
}

/// True when text can be drawn in this face: it was registered by `style`.
pub fn is_family(name: &str) -> bool {
    FAMILIES.read().unwrap_or_else(|e| e.into_inner()).contains(name)
}

/// Reads the look settings into the values the UI paints with. Call before `style`, and again after a change.
pub fn apply_settings(s: &crate::library::Settings) {
    set_radius(s.radius);
    set_fonts(&s.ui_font, &s.heading_font);
}

/// The names of the font files in `~/.config/sonavelt/fonts`, sorted, without reading the files themselves.
/// Cached for a moment, since the pickers ask on every frame of the settings page.
pub fn user_font_names() -> Vec<String> {
    type FontNameCache = Mutex<Option<(Instant, Vec<String>)>>;
    static CACHE: LazyLock<FontNameCache> = LazyLock::new(|| Mutex::new(None));
    let mut held = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, names)) = held.as_ref()
        && at.elapsed() < Duration::from_secs(2)
    {
        return names.clone();
    }
    let dir = crate::library::dir().join("fonts");
    let mut out: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str(), "ttf" | "otf" | "ttc"))
            .filter_map(|p| p.file_stem()?.to_str().map(|s| s.to_owned()))
            .collect(),
        Err(_) => vec![],
    };
    out.sort();
    out.dedup();
    *held = Some((Instant::now(), out.clone()));
    out
}

/// The font files in `~/.config/sonavelt/fonts`, by the name to register them under. `style` calls it;
/// the pickers use `user_font_names`, which doesn't read the files.
pub fn user_fonts() -> Vec<(String, Vec<u8>)> {
    let dir = crate::library::dir().join("fonts");
    let Ok(entries) = std::fs::read_dir(&dir) else { return vec![] };
    let mut out: Vec<(String, Vec<u8>)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str(), "ttf" | "otf" | "ttc"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), std::fs::read(&p).ok()?)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Every face a picker can offer: the bundled ones and the user's own.
pub fn font_choices() -> Vec<String> {
    let mut out: Vec<String> = FACES.iter().map(|s| s.to_string()).collect();
    out.extend(user_font_names());
    out
}

/// `#rrggbb` to a colour, or None when it isn't one.
pub fn hex(s: &str) -> Option<Color32> {
    let s = s.trim().strip_prefix('#')?;
    if !s.is_ascii() || s.len() != 6 {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some(Color32::from_rgb(at(0)?, at(2)?, at(4)?))
}

pub const INK: Color32 = Color32::from_rgb(9, 9, 11);
pub const MENU: Color32 = Color32::from_rgb(24, 24, 28);
pub const FALLBACK_ACCENT: Color32 = Color32::from_rgb(236, 226, 208);

pub const fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
pub const fn black(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, a)
}

pub const TEXT: Color32 = white(242);
pub const TEXT2: Color32 = white(165);
/// Small secondary text (track numbers, durations, meta). 116 gives 4.57:1 on INK; 115 would be the bare 4.5:1 minimum.
pub const MUTED: Color32 = white(116);
pub const HAIR: Color32 = white(22);
/// A playback mode that is on: shuffle, repeat
pub const ON: Color32 = Color32::from_rgb(52, 208, 118);
pub const SELECTED: Color32 = white(26);

pub const HEART_RED: Color32 = Color32::from_rgb(255, 59, 92);
/// YouTube mode: its mark, and how far a video has played
pub const VIDEO_RED: Color32 = Color32::from_rgb(255, 38, 56);
/// Links in a video's description, on plain black
pub const LINK_BLUE: Color32 = Color32::from_rgb(98, 170, 255);
/// The Favorites quick tile: a deep version of the heart red.
pub const FAVORITES_TILE: Color32 = Color32::from_rgb(120, 22, 48);

pub fn filled() -> FontFamily {
    FontFamily::Name("filled".into())
}
pub fn serif() -> FontFamily {
    FontFamily::Name("serif".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Fonts already on the system for Korean, Japanese and Chinese: nicer than the bundled one, which knows only the common
/// characters. Read once; a new window reuses them.
pub fn system_fonts() -> &'static [(String, Vec<u8>, u32)] {
    static FONTS: std::sync::OnceLock<Vec<(String, Vec<u8>, u32)>> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| {
        let mut files: Vec<String> = vec![];
        #[cfg(target_os = "linux")]
        for lang in ["ko", "ja", "zh-cn"] {
            // the regular weight of the first family that covers the language
            let out = std::process::Command::new("fc-list").args([&format!(":lang={lang}:style=Regular"), "file"]).output();
            let list = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            if let Some(file) = list.lines().filter_map(|l| l.split(':').next()).map(str::trim).find(|f| !f.is_empty()) {
                files.push(file.to_string());
            }
        }
        #[cfg(windows)]
        for name in ["malgun.ttf", "YuGothM.ttc", "msyh.ttc", "segoeui.ttf", "Nirmala.ttf", "Nirmala.ttc", "LeelawUI.ttf", "mmrtext.ttf", "ebrima.ttf"] {
            files.push(format!(r"C:\Windows\Fonts\{name}"));
        }
        #[cfg(target_os = "macos")]
        for name in ["AppleSDGothicNeo.ttc", "ヒラギノ角ゴシック W3.ttc", "PingFang.ttc", "Hiragino Sans GB.ttc"] {
            files.push(format!("/System/Library/Fonts/{name}"));
        }
        let mut seen = std::collections::HashSet::new();
        files.into_iter().filter(|f| seen.insert(f.clone())).filter_map(|f| Some((format!("system:{f}"), std::fs::read(&f).ok()?, 0))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an sRGB color given in 0 to 255.
    fn luminance(c: [f32; 3]) -> f32 {
        let lin = |v: f32| {
            let v = v / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    /// The WCAG contrast ratio of `text` as it is painted over the solid INK background.
    fn contrast_on_ink(text: Color32) -> f32 {
        // colors are premultiplied, so the background shows through by the rest of the alpha
        let a = text.a() as f32 / 255.0;
        let shown = [text.r(), text.g(), text.b()].map(|c| c as f32);
        let ink = [INK.r(), INK.g(), INK.b()].map(|c| c as f32);
        let over = [0, 1, 2].map(|i| shown[i] + (1.0 - a) * ink[i]);
        let (x, y) = (luminance(over), luminance(ink));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn secondary_text_meets_aa_on_ink() {
        // WCAG AA asks for 4.5:1 on normal-size text
        assert!(contrast_on_ink(MUTED) >= 4.5, "MUTED is {:.2}:1", contrast_on_ink(MUTED));
        assert!(contrast_on_ink(TEXT2) >= 4.5, "TEXT2 is {:.2}:1", contrast_on_ink(TEXT2));
    }
}
