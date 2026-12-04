//! The look of the app: palettes for dark and light mode, shared colors, and
//! small styled widgets (primary / ghost buttons, pills).

use eframe::egui::{
    self, Button, Color32, CornerRadius, Response, RichText, Shadow, Stroke, Theme, Ui, Vec2,
    Visuals, Widget,
};

use crate::model::Rgb;

pub const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
pub const DANGER: Color32 = Color32::from_rgb(229, 72, 77);
pub const WEEKEND: Color32 = Color32::from_rgb(240, 140, 60);

const fn gray(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Install the palettes (both themes; egui follows the system setting).
pub fn apply(ctx: &egui::Context) {
    ctx.style_mut_of(Theme::Dark, |s| dark(&mut s.visuals));
    ctx.style_mut_of(Theme::Light, |s| light(&mut s.visuals));
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = Vec2::new(8.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.menu_margin = egui::Margin::same(6);
        let v = &mut s.visuals;
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(6);
            w.expansion = 0.0; // buttons don't grow on hover
        }
        v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        v.window_highlight_topmost = false;
    });
}

/// Dark mode: blue-gray surfaces, columns a step above the background,
/// cards a step above the columns.
fn dark(v: &mut Visuals) {
    let text = gray(226, 230, 236);
    v.panel_fill = gray(21, 23, 28);
    v.window_fill = gray(31, 34, 41);
    v.faint_bg_color = gray(29, 32, 38);
    v.extreme_bg_color = gray(16, 18, 22);
    v.window_stroke = Stroke::new(1.0, gray(50, 55, 65));
    v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(120) };
    v.weak_text_color = Some(gray(135, 142, 155));
    v.text_edit_bg_color = Some(gray(15, 17, 21));
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = gray(29, 32, 38);
    w.noninteractive.weak_bg_fill = gray(29, 32, 38);
    w.noninteractive.bg_stroke = Stroke::new(1.0, gray(44, 48, 57));
    w.noninteractive.fg_stroke = Stroke::new(1.0, text);
    w.inactive.bg_fill = gray(44, 48, 58);
    w.inactive.weak_bg_fill = gray(40, 44, 53);
    // Also the border of text fields (and a faint outline of buttons).
    w.inactive.bg_stroke = Stroke::new(1.0, gray(52, 57, 68));
    w.inactive.fg_stroke = Stroke::new(1.0, gray(214, 219, 227));
    w.hovered.bg_fill = gray(55, 60, 72);
    w.hovered.weak_bg_fill = gray(52, 57, 69);
    w.hovered.bg_stroke = Stroke::new(1.0, gray(70, 77, 92));
    w.hovered.fg_stroke = Stroke::new(1.5, gray(244, 246, 250));
    w.active.bg_fill = gray(62, 68, 82);
    w.active.weak_bg_fill = gray(62, 68, 82);
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(2.0, Color32::WHITE);
    w.open = w.hovered;
}

/// Light mode: egui's light theme on softer, slightly cool surfaces.
fn light(v: &mut Visuals) {
    v.panel_fill = gray(238, 240, 244);
    v.window_fill = gray(252, 252, 253);
    v.faint_bg_color = gray(247, 248, 250);
    v.extreme_bg_color = Color32::WHITE;
    v.text_edit_bg_color = Some(Color32::WHITE);
    v.window_stroke = Stroke::new(1.0, gray(214, 218, 226));
    v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(40) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(35) };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, gray(222, 226, 232));
    w.inactive.weak_bg_fill = gray(228, 231, 236);
    w.inactive.bg_stroke = Stroke::new(1.0, gray(208, 213, 221));
    w.hovered.weak_bg_fill = gray(218, 222, 229);
}

/// Background of a card before its own color tint: a step above the column.
pub fn card_base(v: &Visuals) -> Color32 {
    if v.dark_mode { gray(37, 41, 49) } else { Color32::WHITE }
}

/// The soft drop shadow under cards.
pub fn card_shadow(v: &Visuals) -> Shadow {
    let alpha = if v.dark_mode { 70 } else { 18 };
    Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(alpha) }
}

/// A filled accent-color button for the main action of a place.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(ACCENT)
        .ui(ui)
}

/// A quiet button: no frame until hovered.
pub fn ghost_button(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
    Button::new(text).frame_when_inactive(false).ui(ui)
}

/// The app mark: three accent bars of decreasing length, like cards cascading down.
pub fn logo(ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
    let w = 4.0;
    let gap = (rect.width() - 3.0 * w) / 2.0;
    for (i, (len, alpha)) in [(1.0, 1.0), (0.72, 0.75), (0.45, 0.5)].into_iter().enumerate() {
        let x = rect.left() + i as f32 * (w + gap);
        let bar = egui::Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w, rect.height() * len));
        ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT.gamma_multiply(alpha));
    }
    resp
}

/// A small rounded label, e.g. 今天.
pub fn pill(ui: &mut Ui, text: &str, fill: Color32, text_color: Color32) -> Response {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).small().color(text_color)).selectable(false))
        })
        .inner
}

pub fn color32(c: Rgb) -> Color32 {
    let [r, g, b] = c.0;
    Color32::from_rgb(r, g, b)
}

/// Badge color for priority 1 (highest) ..= 5 (lowest).
pub fn priority_color(p: u8) -> Color32 {
    match p {
        1 => Color32::from_rgb(229, 57, 53),
        2 => Color32::from_rgb(245, 124, 0),
        3 => Color32::from_rgb(240, 190, 20),
        4 => Color32::from_rgb(66, 133, 244),
        _ => Color32::from_rgb(120, 130, 140),
    }
}

/// Black or white, whichever reads better on `bg`.
pub fn text_on(bg: Color32) -> Color32 {
    let lum = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
    if lum > 150.0 { Color32::from_rgb(30, 30, 30) } else { Color32::WHITE }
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
