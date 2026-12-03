//! Widgets and per-frame state shared by the panels.

use eframe::egui::{
    self, Align, CornerRadius, CursorIcon, Frame, Id, Label, Layout, Margin, Pos2, Rect, RichText,
    Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};
use jiff::civil::Date;

use crate::dates::{self, days};
use crate::model::{Card, Loc, PRESETS, PRIORITIES, Rgb};
use crate::theme::{ACCENT, DANGER, color32, mix, preview, priority_color, text_on};

/// Inner width of a date column (= width of the cards in it).
pub const COL_W: f32 = 210.0;
/// Width of cards in the card pool.
pub const POOL_CARD_W: f32 = 210.0;
/// Size of the priority badge in a card's top-right corner.
const BADGE: Vec2 = Vec2::new(24.0, 18.0);

/// Maximum height of a note editor before it scrolls.
pub const NOTE_H: f32 = 70.0;

/// Per-frame view state handed to the widgets.
#[derive(Clone, Copy)]
pub struct ViewState<'a> {
    pub today: Date,
    pub dragging: Option<u64>,
    /// Ctrl is held while dragging: dropping makes a copy.
    pub copy_drag: bool,
    pub editing: Option<u64>,
    pub pointer: Option<Pos2>,
    /// Day whose (empty) note editor was opened with the 备注 button.
    pub note_open: Option<Date>,
    /// Day whose note editor should grab keyboard focus this frame.
    pub focus_note: Option<Date>,
    /// Day column to scroll into view this frame.
    pub scroll_to: Option<Date>,
    /// Card to scroll into view (inside its day's own scrolling card list).
    pub scroll_to_card: Option<u64>,
    /// Lowercase search query; empty when not searching.
    pub search: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct DropTarget {
    pub loc: Loc,
    pub index: usize,
}

/// Things the widgets ask the app to do once the frame's UI is built.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Edit(u64),
    StartDrag(u64),
    ToggleDone(u64),
    Duplicate(u64),
    ToPool(u64),
    Delete(u64),
    MoveTo(u64, Date),
    /// Open the "move to date" dialog for a card.
    PickDate(u64),
    NewIn(Loc),
    OpenNote(Date),
    CloseNote(Date),
    NoteChanged(Date),
    /// Set (or clear) a date column's color (a menu pick: its own undo step).
    DayColor(Date, Option<Rgb>),
    /// Open the custom color dialog for a date column.
    PickDayColor(Date),
}

/// Paint a card (no interaction). Returns the card rectangle.
pub fn paint_card(ui: &mut Ui, card: &Card, width: f32, overdue: bool) -> Rect {
    let accent = color32(card.color);
    let base = ui.visuals().extreme_bg_color;
    let dark = ui.visuals().dark_mode;
    let fill = mix(base, accent, if dark { 0.20 } else { 0.10 });
    let stroke = if overdue {
        Stroke::new(1.5, DANGER)
    } else {
        Stroke::new(1.0, mix(base, accent, if dark { 0.55 } else { 0.40 }))
    };

    let rect = ui
        .allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
            Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(6)
                .inner_margin(Margin {
                    left: 13,
                    right: 8,
                    top: 6,
                    bottom: 7,
                })
                .show(ui, |ui| {
                    let inner_w = width - 23.0;
                    ui.set_width(inner_w);
                    // (`strong` would override `weak`, so done cards don't use it.)
                    let text = if card.done {
                        RichText::new(format!("✔ {}", card.display_title()))
                            .strikethrough()
                            .weak()
                    } else {
                        RichText::new(card.display_title()).strong()
                    };
                    let title = Label::new(text).wrap().selectable(false);
                    match card.priority {
                        // Title on the left (narrower, so it wraps before the badge),
                        // priority badge in the top-right corner.
                        Some(p) => {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let title_w = inner_w - BADGE.x - 4.0;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(title_w, 0.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_min_width(title_w);
                                        ui.add(title);
                                    },
                                );
                                priority_badge(ui, p, card.done, base);
                            });
                        }
                        None => {
                            ui.add(title);
                        }
                    }
                    if !card.detail.trim().is_empty() {
                        ui.add(
                            Label::new(RichText::new(preview(&card.detail)).small().weak())
                                .wrap()
                                .selectable(false),
                        );
                    }
                })
                .response
                .rect
        })
        .inner;

    let strip = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 5.0, rect.max.y));
    ui.painter().rect_filled(
        strip,
        CornerRadius {
            nw: 6,
            sw: 6,
            ne: 0,
            se: 0,
        },
        accent,
    );
    rect
}

/// The "P1" … "P5" pill. Dimmed on done cards.
fn priority_badge(ui: &mut Ui, p: u8, done: bool, base: egui::Color32) {
    let (rect, resp) = ui.allocate_exact_size(BADGE, Sense::hover());
    let label = format!("P{p}");
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label));
    let color = priority_color(p);
    let fill = if done { mix(base, color, 0.45) } else { color };
    let pill = rect.shrink2(Vec2::new(0.0, 1.0));
    ui.painter().rect_filled(pill, 4, fill);
    ui.painter().text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.5),
        text_on(fill),
    );
}

/// Priority picker: 无 / P1 … P5. Returns true if changed.
pub fn priority_choice(ui: &mut Ui, priority: &mut Option<u8>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui
            .add(egui::Button::new("无").selected(priority.is_none()))
            .on_hover_text("不设优先级")
            .clicked()
            && priority.is_some()
        {
            *priority = None;
            changed = true;
        }
        for p in PRIORITIES {
            let color = priority_color(p);
            let selected = *priority == Some(p);
            let text = RichText::new(format!("P{p}")).strong();
            let button = if selected {
                egui::Button::new(text.color(text_on(color))).fill(color)
            } else {
                egui::Button::new(text.color(color))
            };
            let tip = match p {
                1 => "P1 最高",
                5 => "P5 最低",
                _ => "1 最高，5 最低",
            };
            if ui.add(button).on_hover_text(tip).clicked() && !selected {
                *priority = Some(p);
                changed = true;
            }
        }
    });
    changed
}

/// A painter for outlines drawn just outside a card (hover, editing, search hit).
///
/// Cards sit in vertical scroll areas, which clip at the top and bottom of what is
/// visible — that would cut the outline of a card touching that edge (e.g. the
/// first card of a day). So allow a few pixels more on a side where the card is
/// fully shown; where a card is scrolled partly out of view, clip as usual, so its
/// outline can't spill over the column header.
fn outline_painter(ui: &Ui, card: Rect) -> egui::Painter {
    const ROOM: f32 = 3.0;
    let view = ui.clip_rect();
    let mut clip = view;
    if card.top() >= view.top() - 0.5 {
        clip.min.y -= ROOM;
    }
    if card.bottom() <= view.bottom() + 0.5 {
        clip.max.y += ROOM;
    }
    // (`with_clip_rect` can only shrink the clip; growing it needs `set_clip_rect`.
    // Safe here: the room is the gap around the list, inside its own column.)
    let mut painter = ui.painter().clone();
    painter.set_clip_rect(clip);
    painter
}

/// A card with click (edit), drag (move / Ctrl = copy) and right-click (menu) handling.
pub fn card_ui(
    ui: &mut Ui,
    card: &Card,
    width: f32,
    loc: Loc,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) -> Rect {
    let overdue = !card.done && matches!(loc, Loc::Day(d) if d < vs.today);
    let searching = !vs.search.is_empty();
    let hit = searching
        && (card.matches(vs.search)
            || matches!(loc, Loc::Day(d) if dates::search_text(d).contains(vs.search)));
    let being_moved = vs.dragging == Some(card.id) && !vs.copy_drag;

    let rect = ui
        .scope(|ui| {
            if being_moved {
                ui.multiply_opacity(0.3);
            } else if searching && !hit {
                ui.multiply_opacity(0.35);
            }
            paint_card(ui, card, width, overdue)
        })
        .inner;

    let mut resp = ui.interact(rect, Id::unique(("card", card.id)), Sense::click_and_drag());
    let outline = outline_painter(ui, rect);
    if vs.dragging.is_none() {
        if resp.hovered() {
            outline.rect_stroke(
                rect,
                6,
                Stroke::new(1.5, ACCENT.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        resp = resp.on_hover_cursor(CursorIcon::Grab);
        if overdue {
            resp = resp.on_hover_text("逾期未完成");
        }
    }
    if vs.scroll_to_card == Some(card.id) {
        ui.scroll_to_rect(rect, Some(Align::Center));
    }
    if hit || vs.editing == Some(card.id) {
        outline.rect_stroke(rect, 6, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }

    if resp.drag_started() {
        actions.push(Action::StartDrag(card.id));
    }
    if resp.clicked() {
        actions.push(Action::Edit(card.id));
    }

    let id = card.id;
    let done = card.done;
    resp.context_menu(|ui| {
        if ui.button("编辑").clicked() {
            actions.push(Action::Edit(id));
            ui.close();
        }
        let toggle = if done { "标记为未完成" } else { "标记为完成" };
        if ui.button(toggle).clicked() {
            actions.push(Action::ToggleDone(id));
            ui.close();
        }
        if ui.button("复制一张").clicked() {
            actions.push(Action::Duplicate(id));
            ui.close();
        }
        ui.menu_button("移动到", |ui| {
            let today = vs.today;
            let (later_label, later) = match loc {
                Loc::Day(d) => ("推迟一周", d.saturating_add(days(7))),
                Loc::Pool => ("一周后", today.saturating_add(days(7))),
            };
            let choices = [
                ("今天", today),
                ("明天", today.saturating_add(days(1))),
                (later_label, later),
            ];
            for (label, date) in choices {
                let text = format!("{label}（{}）", dates::month_day_weekday(date));
                if ui.button(text).clicked() {
                    actions.push(Action::MoveTo(id, date));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("选择日期…").clicked() {
                actions.push(Action::PickDate(id));
                ui.close();
            }
        });
        if loc != Loc::Pool && ui.button("移回卡片栏").clicked() {
            actions.push(Action::ToPool(id));
            ui.close();
        }
        ui.separator();
        if ui.button(RichText::new("删除").color(DANGER)).clicked() {
            actions.push(Action::Delete(id));
            ui.close();
        }
    });

    rect
}

/// A row of preset color swatches; the one equal to `current` gets a ring.
/// Returns the clicked preset, if any.
pub fn preset_swatches(ui: &mut Ui, current: Option<Rgb>) -> Option<Rgb> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let ring = Stroke::new(2.0, ui.visuals().text_color());
        for (name, preset) in PRESETS {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            ui.painter().circle_filled(rect.center(), 8.0, color32(preset));
            if current == Some(preset) {
                ui.painter().circle_stroke(rect.center(), 10.5, ring);
            }
            if resp.on_hover_text(name).clicked() {
                picked = Some(preset);
            }
        }
    });
    picked
}

/// Preset swatches plus a "custom color" picker, for a color that may be unset.
/// Returns the new color if it was changed.
pub fn color_choice_opt(ui: &mut Ui, current: Option<Rgb>) -> Option<Rgb> {
    let mut picked = None;
    ui.horizontal(|ui| {
        picked = preset_swatches(ui, current);
        ui.add_space(6.0);
        let ring = Stroke::new(2.0, ui.visuals().text_color());
        let shown = current.or(picked).unwrap_or_default();
        let mut rgb = shown.0;
        let tip = match current {
            Some(c) => format!("自定义颜色（当前 {}）", c.hex()),
            None => "自定义颜色".to_owned(),
        };
        let resp = ui.color_edit_button_srgb(&mut rgb).on_hover_text(tip);
        let is_custom = current.is_some_and(|c| !PRESETS.iter().any(|(_, p)| *p == c));
        if is_custom {
            ui.painter()
                .rect_stroke(resp.rect.expand(2.0), 4, ring, StrokeKind::Outside);
        }
        if rgb != shown.0 {
            picked = Some(Rgb(rgb));
        }
    });
    picked.filter(|c| Some(*c) != current)
}

/// Preset swatches plus a "custom color" picker. Returns true if changed.
pub fn color_choice(ui: &mut Ui, color: &mut Rgb) -> bool {
    match color_choice_opt(ui, Some(*color)) {
        Some(c) => {
            *color = c;
            true
        }
        None => false,
    }
}

/// While dragging, scroll the enclosing ScrollArea when the pointer nears its edges.
pub fn edge_autoscroll(ui: &Ui, pointer: Option<Pos2>, horizontal: bool, vertical: bool) {
    const ZONE: f32 = 48.0;
    const SPEED: f32 = 14.0;
    let Some(p) = pointer else { return };
    let r = ui.clip_rect();
    if !r.contains(p) {
        return;
    }
    let speed = |dist: f32| SPEED * (1.0 - (dist / ZONE).clamp(0.0, 1.0));
    let mut d = Vec2::ZERO;
    if horizontal {
        if p.x < r.left() + ZONE {
            d.x = speed(p.x - r.left());
        } else if p.x > r.right() - ZONE {
            d.x = -speed(r.right() - p.x);
        }
    }
    if vertical {
        if p.y < r.top() + ZONE {
            d.y = speed(p.y - r.top());
        } else if p.y > r.bottom() - ZONE {
            d.y = -speed(r.bottom() - p.y);
        }
    }
    if d != Vec2::ZERO {
        ui.scroll_with_delta(d);
    }
}

/// Over the date area the mouse wheel scrolls left/right (egui's default is up/down).
///
/// Except over `vertical_zones` (the card areas of days with more cards than fit):
/// there the wheel is left alone, so it scrolls that day's cards up and down.
/// Shift+wheel always scrolls left/right (egui turns it into a sideways delta itself).
pub fn wheel_scrolls_sideways(ui: &Ui, vertical_zones: &[Rect]) {
    /// One wheel notch only moves ~40 px; columns are ~230 px wide.
    const WHEEL_X_SPEED: f32 = 2.0;
    if !ui.rect_contains_pointer(ui.max_rect()) {
        return; // includes "covered by the editor window or a menu"
    }
    let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
    if pointer.is_some_and(|p| vertical_zones.iter().any(|z| z.contains(p))) {
        return;
    }
    ui.ctx().input_mut(|i| {
        let d = i.smooth_scroll_delta;
        if d.x == 0.0 && d.y != 0.0 && !i.modifiers.shift {
            let trackpad = matches!(
                i.scroll_source(),
                Some(egui::MouseWheelSource::Trackpad | egui::MouseWheelSource::Momentum)
            );
            let speed = if trackpad { 1.0 } else { WHEEL_X_SPEED };
            i.smooth_scroll_delta = Vec2::new(d.y * speed, 0.0);
        }
    });
}
