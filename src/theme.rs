//! Colors and small text helpers shared by the UI.

use eframe::egui::Color32;

use crate::model::Rgb;

pub const ACCENT: Color32 = Color32::from_rgb(52, 120, 246);
pub const DANGER: Color32 = Color32::from_rgb(220, 60, 50);
pub const WEEKEND: Color32 = Color32::from_rgb(230, 120, 40);

pub fn color32(c: Rgb) -> Color32 {
    let [r, g, b] = c.0;
    Color32::from_rgb(r, g, b)
}

/// Linear blend of two opaque colors (`t = 0` → `a`, `t = 1` → `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// First few lines / characters of a card's detail text.
pub fn preview(s: &str) -> String {
    const MAX_LINES: usize = 3;
    const MAX_CHARS: usize = 80;
    let s = s.trim();
    let mut out: String = s.lines().take(MAX_LINES).collect::<Vec<_>>().join("\n");
    let mut cut = s.lines().count() > MAX_LINES;
    if out.chars().count() > MAX_CHARS {
        out = out.chars().take(MAX_CHARS).collect();
        cut = true;
    }
    if cut {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_cuts_long_text() {
        assert_eq!(preview("a\nb\nc\nd"), "a\nb\nc…");
        assert_eq!(preview("short"), "short");
        assert_eq!(preview(&"字".repeat(100)).chars().count(), 81);
    }
}
