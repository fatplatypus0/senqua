//! senqua's visual theme: dark charcoal surfaces, crimson accent, rounded
//! pills and cover cards — the limusic-inspired look. All egui APIs here are
//! verified from `emilk/egui` tag 0.38.1 (see port/README.md).
use eframe::egui::{self, Button, Color32, CornerRadius, Response, RichText, Ui, Vec2};

/// Crimson accent (the brand red, shared with the app icon).
pub const ACCENT: Color32 = Color32::from_rgb(0xc5, 0x1f, 0x30);
/// Charcoal used for card placeholders and the brand dot's counterpart.
pub const CARD_BG: Color32 = Color32::from_rgb(0x24, 0x24, 0x28);

/// Mood chips on the home screen; tapping one runs a search.
pub const CHIPS: [&str; 10] = [
    "Focus", "Workout", "Chill", "Party", "Romance", "Sleep", "Commute",
    "Feel good", "Energy", "Unwind",
];

/// Time-of-day greeting (UTC hour — a small honest approximation).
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

/// A rounded navigation pill, filled with the accent when selected.
pub fn pill(ui: &mut Ui, selected: bool, label: &str) -> Response {
    let fill = if selected { ACCENT } else { Color32::TRANSPARENT };
    let text = RichText::new(label).size(15.0);
    ui.add(
        Button::new(text)
            .fill(fill)
            .corner_radius(CornerRadius::same(12))
            .min_size(Vec2::new(168.0, 30.0)),
    )
}

/// A small rounded chip (mood chips, tag-like buttons).
pub fn chip(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).size(13.5))
            .fill(CARD_BG)
            .corner_radius(CornerRadius::same(12))
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

/// The brand wordmark: `senqua` with a red dot.
pub fn brand(ui: &mut Ui) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("senqua").size(24.0).strong());
        ui.label(RichText::new(".").size(24.0).strong().color(ACCENT));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_has_three_forms() {
        let g = greeting();
        assert!(g == "Good morning" || g == "Good afternoon" || g == "Good evening");
    }

    #[test]
    fn chips_are_nonempty_words() {
        assert!(CHIPS.len() >= 8);
        assert!(CHIPS.iter().all(|c| !c.trim().is_empty()));
        assert_eq!(ACCENT, Color32::from_rgb(0xc5, 0x1f, 0x30));
    }
}
