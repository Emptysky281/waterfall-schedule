//! Widgets and per-frame state shared by the panels.

use eframe::egui::{
    self, Align, CornerRadius, CursorIcon, Frame, Id, Label, Layout, Margin, Pos2, Rect, RichText,
    Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
};
use jiff::civil::Date;

use crate::dates::{self, days};
use crate::model::{Card, Loc, PRESETS, PRIORITIES, Rgb};
use crate::theme::{ACCENT, DANGER, card_base, card_shadow, color32, mix, preview, priority_color, text_on};

/// Inner width of a date column (= width of the cards in it).
pub const COL_W: f32 = 210.0;
/// Equal insets for day cards and the two ends of a spanning bar.
pub const COL_PAD: f32 = 10.0;
/// Adjacent dates share an edge. No gutters or frame strokes affect hit testing.
pub const COL_STRIDE: f32 = COL_W + 2.0 * COL_PAD;
/// Width of cards in the card pool.
pub const POOL_CARD_W: f32 = 210.0;
/// Height of a multi-day card bar in the horizontal spanning band.
pub const SPAN_CARD_H: f32 = 34.0;
/// Vertical gap between lanes in the spanning band.
pub const SPAN_GAP: f32 = 6.0;
/// Corner radius of cards.
const CARD_RADIUS: u8 = 8;
/// Width of the right-edge grab strip used to resize a card across days.
const RESIZE_EDGE_W: f32 = 10.0;

/// Size of the priority badge in a card's top-right corner.
const BADGE: Vec2 = Vec2::new(24.0, 18.0);

/// Maximum height of a note editor before it scrolls.
pub const NOTE_H: f32 = 70.0;

/// Per-frame view state handed to the widgets.
#[derive(Clone, Copy)]
pub struct ViewState<'a> {
    pub today: Date,
    pub weekend_work: crate::model::WeekendWork,
    pub dragging: Option<u64>,
    /// Card whose right edge is being dragged to change its day span.
    pub resizing: Option<u64>,
    /// Ctrl is held while dragging: dropping makes a copy.
    pub copy_drag: bool,
    /// Selected cards (click / Ctrl+click / box selection): blue outline;
    /// right-click actions, Ctrl+C, Del and dragging act on all of them.
    pub selection: &'a [u64],
    /// Whether every selected card is done (for the 标记为完成 menu item).
    pub selection_all_done: bool,
    /// The cards being dragged (the selection, if the dragged card is in it).
    pub drag_group: &'a [u64],
    /// Visible card areas of days with more cards than fit, from last frame:
    /// only there does dragging near an edge scroll the list.
    pub scroll_zones: &'a [Rect],
    /// Where each card was drawn this frame (for box selection).
    pub card_rects: &'a std::cell::RefCell<Vec<(u64, Rect)>>,
    pub pointer: Option<Pos2>,
    /// Day whose (empty) note editor was opened with the 备注 button.
    pub note_open: Option<Date>,
    /// Day whose note editor should grab keyboard focus this frame.
    pub focus_note: Option<Date>,
    /// Day column to scroll into view this frame (with optional horizontal alignment).
    pub scroll_to: Option<(Date, Option<Align>)>,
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
    /// Single click: select (highlight) only this card.
    Select(u64),
    /// Ctrl+click: add the card to the selection, or take it out.
    ToggleSelect(u64),
    /// Double click (or 编辑 in the menu): open the card editor.
    Edit(u64),
    StartDrag(u64),
    /// Start dragging the right edge of a dated card to extend/shrink its span.
    StartResize(u64),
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
    let visuals = ui.visuals().clone();
    let base = card_base(&visuals);
    let dark = visuals.dark_mode;
    // A light tint of the card's color; done cards fade toward plain.
    let tint = match (card.done, dark) {
        (true, _) => 0.06,
        (false, true) => 0.15,
        (false, false) => 0.10,
    };
    let fill = mix(base, accent, tint);
    let stroke = if overdue {
        Stroke::new(1.5, DANGER)
    } else {
        Stroke::new(1.0, mix(base, accent, if dark { 0.32 } else { 0.30 }))
    };

    let rect = ui
        .allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
            Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CARD_RADIUS)
                .shadow(card_shadow(&visuals))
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
                        RichText::new(format!("✓ {}", card.display_title()))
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
                    if card.is_multi_day() {
                        ui.add(
                            Label::new(RichText::new(format!("跨 {} 天", card.span_days())).small().weak())
                                .selectable(false),
                        );
                    }
                })
                .response
                .rect
        })
        .inner;

    let strip = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 4.0, rect.max.y));
    let strip_color = if card.done { mix(base, accent, 0.5) } else { accent };
    ui.painter().rect_filled(
        strip,
        CornerRadius {
            nw: CARD_RADIUS,
            sw: CARD_RADIUS,
            ne: 0,
            se: 0,
        },
        strip_color,
    );
    rect
}

/// The "P1" … "P5" pill. Dimmed on done cards.
fn priority_badge(ui: &mut Ui, p: u8, done: bool, base: egui::Color32) {
    let color = priority_color(p);
    let fill = if done { mix(base, color, 0.45) } else { color };
    badge(ui, &format!("P{p}"), BADGE, fill, text_on(fill));
}

fn badge(ui: &mut Ui, label: &str, size: Vec2, fill: egui::Color32, ink: egui::Color32) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    let pill = rect.shrink2(Vec2::new(0.0, 1.0));
    ui.painter().rect_filled(pill, 4, fill);
    ui.painter().text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.5),
        ink,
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

/// A painter for outlines drawn just outside a card (hover, selected, search hit).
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

/// Subtle vertical grip painted on a card's right edge when hovering/resizing it.
fn paint_resize_grip(ui: &Ui, rect: Rect, active: bool) {
    let color = if active {
        ACCENT
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.55)
    };
    let h = (rect.height() - 12.0).clamp(10.0, 18.0);
    let grip = Rect::from_center_size(Pos2::new(rect.right() - 4.0, rect.center().y), Vec2::new(3.0, h));
    ui.painter().rect_filled(grip, 2, color);
}

/// Shared right-click menu for both single-day cards and multi-day spanning bars.
fn card_context_menu(
    resp: &egui::Response,
    card: &Card,
    loc: Loc,
    selected: bool,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) {
    let id = card.id;
    let group = if selected && vs.selection.len() > 1 { vs.selection.len() } else { 1 };
    let done = if group > 1 { vs.selection_all_done } else { card.done };
    resp.context_menu(|ui| {
        if group > 1 {
            ui.label(RichText::new(format!("已选中 {group} 张卡片")).small().weak());
            ui.separator();
        } else if ui.button("编辑").clicked() {
            actions.push(Action::Edit(id));
            ui.close();
        }
        let toggle = if done { "标记为未完成" } else { "标记为完成" };
        if ui.button(toggle).clicked() {
            actions.push(Action::ToggleDone(id));
            ui.close();
        }
        let dup = if group > 1 { format!("复制这 {group} 张") } else { "复制一张".to_owned() };
        if ui.button(dup).clicked() {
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
        if (loc != Loc::Pool || group > 1) && ui.button("移回卡片栏").clicked() {
            actions.push(Action::ToPool(id));
            ui.close();
        }
        ui.separator();
        let del = if group > 1 { format!("删除这 {group} 张") } else { "删除".to_owned() };
        if ui.button(RichText::new(del).color(DANGER)).clicked() {
            actions.push(Action::Delete(id));
            ui.close();
        }
    });
}

/// A card with click (select), double-click (edit), drag (move / Ctrl = copy),
/// right-edge drag (stretch across days) and right-click (menu) handling.
pub fn card_ui(
    ui: &mut Ui,
    card: &Card,
    width: f32,
    loc: Loc,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) -> Rect {
    let overdue = matches!(loc, Loc::Day(d) if card.is_overdue(d, vs.today));
    let searching = !vs.search.is_empty();
    let hit = searching
        && (card.matches(vs.search)
            || matches!(loc, Loc::Day(d) if card.matches_date(d, vs.search)));
    let being_moved = vs.dragging.is_some() && vs.drag_group.contains(&card.id) && !vs.copy_drag;
    let being_resized = vs.resizing == Some(card.id);
    let selected = vs.selection.contains(&card.id);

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
    let can_resize = matches!(loc, Loc::Day(_));
    let on_right_edge = |p: Pos2| can_resize && p.x >= rect.right() - RESIZE_EDGE_W;
    let hovering_edge = resp.hovered() && vs.pointer.is_some_and(on_right_edge);

    let outline = outline_painter(ui, rect);
    if vs.dragging.is_none() && vs.resizing.is_none() {
        if resp.hovered() {
            outline.rect_stroke(
                rect,
                CARD_RADIUS,
                Stroke::new(1.5, ACCENT.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        if hovering_edge {
            paint_resize_grip(ui, rect, true);
            resp = resp.on_hover_cursor(CursorIcon::ResizeHorizontal);
            let tip = if overdue {
                "逾期未完成 · 拖动右边框可跨多天"
            } else {
                "拖动右边框可跨多天"
            };
            resp = resp.on_hover_text(tip);
        } else {
            if can_resize && resp.hovered() {
                paint_resize_grip(ui, rect, false);
            }
            resp = resp.on_hover_cursor(CursorIcon::Grab);
            if overdue {
                resp = resp.on_hover_text("逾期未完成");
            }
        }
    } else if being_resized {
        paint_resize_grip(ui, rect, true);
    }
    if vs.scroll_to_card == Some(card.id) {
        ui.scroll_to_rect(rect, Some(Align::Center));
    }
    if hit || selected || being_resized {
        outline.rect_stroke(rect, CARD_RADIUS, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }

    // Visible part only: a card scrolled out of view can't be box-selected.
    let visible = rect.intersect(ui.clip_rect());
    if visible.is_positive() {
        vs.card_rects.borrow_mut().push((card.id, visible));
    }

    if resp.drag_started() && vs.resizing.is_none() {
        let origin = ui.input(|i| i.pointer.press_origin());
        if origin.is_some_and(on_right_edge) {
            actions.push(Action::StartResize(card.id));
        } else {
            actions.push(Action::StartDrag(card.id));
        }
    }
    // Single click selects; double click opens the editor. (The first click of a
    // double click has already selected it.) Ctrl+click adds to / removes from
    // the selection.
    let ctrl = ui.input(|i| i.modifiers.command);
    if resp.double_clicked() && !ctrl {
        actions.push(Action::Edit(card.id));
    } else if resp.clicked() {
        actions.push(if ctrl { Action::ToggleSelect(card.id) } else { Action::Select(card.id) });
    }

    card_context_menu(&resp, card, loc, selected, vs, actions);
    rect
}

/// A multi-day card rendered as a horizontal bar spanning across `rect`.
#[allow(clippy::too_many_arguments)]
pub fn span_card_ui(
    ui: &mut Ui,
    card: &Card,
    start: Date,
    rect: Rect,
    clipped_left: bool,
    clipped_right: bool,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) -> Rect {
    let overdue = card.is_overdue(start, vs.today);
    let searching = !vs.search.is_empty();
    let hit = searching && (card.matches(vs.search) || card.matches_date(start, vs.search));
    let being_moved = vs.dragging.is_some() && vs.drag_group.contains(&card.id) && !vs.copy_drag;
    let being_resized = vs.resizing == Some(card.id);
    let selected = vs.selection.contains(&card.id);

    let accent = color32(card.color);
    let visuals = ui.visuals().clone();
    let base = card_base(&visuals);
    let dark = visuals.dark_mode;
    let tint = match (card.done, dark) {
        (true, _) => 0.06,
        (false, true) => 0.17,
        (false, false) => 0.12,
    };
    let fill = mix(base, accent, tint);
    let stroke = if overdue {
        Stroke::new(1.5, DANGER)
    } else {
        Stroke::new(1.0, mix(base, accent, if dark { 0.36 } else { 0.34 }))
    };
    let radius = CornerRadius {
        nw: if clipped_left { 0 } else { CARD_RADIUS },
        sw: if clipped_left { 0 } else { CARD_RADIUS },
        ne: if clipped_right { 0 } else { CARD_RADIUS },
        se: if clipped_right { 0 } else { CARD_RADIUS },
    };

    let visible = rect.intersect(ui.clip_rect());
    let continues_left = clipped_left || visible.left() > rect.left();
    let continues_right = clipped_right || visible.right() < rect.right();
    {
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        if being_moved {
            child.multiply_opacity(0.3);
        } else if searching && !hit {
            child.multiply_opacity(0.35);
        }
        // Paint shadow + bar background + border to the exact `rect`.
        let shadow = card_shadow(&visuals);
        child.painter().add(shadow.as_shape(rect, radius));
        child
            .painter()
            .rect(rect, radius, fill, stroke, StrokeKind::Inside);

        // Left accent strip (only on the real start edge; clipped-left shows a continuation cue).
        if !clipped_left {
            let strip = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 4.0, rect.max.y));
            let strip_color = if card.done { mix(base, accent, 0.5) } else { accent };
            child.painter().rect_filled(
                strip,
                CornerRadius {
                    nw: CARD_RADIUS,
                    sw: CARD_RADIUS,
                    ne: 0,
                    se: 0,
                },
                strip_color,
            );
        }

        // Keep the title in view when the start of a long bar scrolls off screen.
        // Only the text follows the viewport; the resize handle stays at the real end.
        let content_rect = visible.shrink2(Vec2::new(14.0, 3.0));
        if content_rect.width() >= 40.0 && content_rect.height() > 0.0 {
            let mut content = child.new_child(UiBuilder::new().max_rect(content_rect));
            content.set_clip_rect(content_rect);
            content.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if continues_right {
                    ui.add(Label::new(RichText::new("›").strong().weak()).selectable(false));
                }
                if content_rect.width() >= 140.0 {
                    if let Some(p) = card.priority {
                        priority_badge(ui, p, card.done, base);
                    }
                    let ink = if card.done { visuals.weak_text_color() } else { visuals.text_color() };
                    badge(
                        ui,
                        &format!("{} 天", card.counted_days(start, vs.weekend_work)),
                        Vec2::new(38.0, 20.0),
                        mix(fill, ink, 0.10),
                        mix(fill, ink, 0.85),
                    );
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if continues_left {
                        ui.add(Label::new(RichText::new("‹").strong().weak()).selectable(false));
                    }
                    let text = if card.done {
                        RichText::new(format!("✓ {}", card.display_title()))
                            .strikethrough()
                            .weak()
                    } else {
                        RichText::new(card.display_title()).strong()
                    };
                    ui.add(Label::new(text).truncate().selectable(false));
                    if !card.detail.trim().is_empty() && ui.available_width() > 90.0 {
                        let first_line = card
                            .detail
                            .lines()
                            .map(str::trim)
                            .find(|l| !l.is_empty())
                            .unwrap_or("");
                        if !first_line.is_empty() {
                            ui.add(
                                Label::new(RichText::new(format!("· {first_line}")).small()
                                .color(mix(fill, visuals.text_color(), 0.65)))
                                    .truncate()
                                    .selectable(false),
                            );
                        }
                    }
                });
            });
        }
    }

    let mut resp = ui.interact(rect, Id::unique(("card", card.id)), Sense::click_and_drag());
    let can_resize = !clipped_right;
    let on_right_edge = |p: Pos2| can_resize && p.x >= rect.right() - RESIZE_EDGE_W;
    let hovering_edge = resp.hovered() && vs.pointer.is_some_and(on_right_edge);

    // Always show a faint grip on the right edge of multi-day bars so resizing is discoverable.
    if can_resize {
        paint_resize_grip(ui, rect, hovering_edge || being_resized);
    }

    let outline = outline_painter(ui, rect);
    if vs.dragging.is_none() && vs.resizing.is_none() {
        if resp.hovered() {
            outline.rect_stroke(
                rect,
                radius,
                Stroke::new(1.5, ACCENT.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        if hovering_edge {
            resp = resp.on_hover_cursor(CursorIcon::ResizeHorizontal);
            resp = resp.on_hover_text("拖动右边框调整跨度天数");
        } else {
            resp = resp.on_hover_cursor(CursorIcon::Grab);
            let mut tip = format!(
                "{}–{} · {} · {}",
                dates::month_day(start),
                dates::month_day(card.end_date(start)),
                card.duration_text(start, vs.weekend_work),
                card.weekend_work.unwrap_or(vs.weekend_work).label()
            );
            if overdue {
                tip.push_str("（逾期未完成）");
            }
            if !card.detail.trim().is_empty() {
                tip.push('\n');
                tip.push_str(&preview(&card.detail));
            }
            resp = resp.on_hover_text(tip);
        }
    }
    if hit || selected || being_resized {
        outline.rect_stroke(rect, radius, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }

    if visible.is_positive() {
        vs.card_rects.borrow_mut().push((card.id, visible));
    }

    if resp.drag_started() && vs.resizing.is_none() {
        let origin = ui.input(|i| i.pointer.press_origin());
        if origin.is_some_and(on_right_edge) {
            actions.push(Action::StartResize(card.id));
        } else {
            actions.push(Action::StartDrag(card.id));
        }
    }
    let ctrl = ui.input(|i| i.modifiers.command);
    if resp.double_clicked() && !ctrl {
        actions.push(Action::Edit(card.id));
    } else if resp.clicked() {
        actions.push(if ctrl { Action::ToggleSelect(card.id) } else { Action::Select(card.id) });
    }

    card_context_menu(&resp, card, Loc::Day(start), selected, vs, actions);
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
///
/// `view` is the visible area of that ScrollArea. (Not `ui.clip_rect()`: for a list
/// that fits without scrolling, that is the whole date area — then every day's list
/// would think the pointer is at its edge and keep nudging itself, which made the
/// last cards of all days flicker.)
pub fn edge_autoscroll(ui: &Ui, view: Rect, pointer: Option<Pos2>, horizontal: bool, vertical: bool) {
    const ZONE: f32 = 48.0;
    const SPEED: f32 = 14.0;
    let Some(p) = pointer else { return };
    let r = view;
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
        #[cfg(test)]
        AUTOSCROLL_CALLS.with(|c| c.set(c.get() + 1));
        ui.scroll_with_delta(d);
    }
}

#[cfg(test)]
thread_local! {
    /// How often `edge_autoscroll` asked a list to scroll (tests only).
    pub static AUTOSCROLL_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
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

/// One of our dialog windows (card editor, settings, …): no egui title bar, but our
/// own header — the title centered over the whole width, a close button on the
/// right. (egui centers its title only in the space left of its close button.)
/// The window can still be dragged by its background.
///
/// Returns what `add_contents` returned (if the window was shown) and whether the
/// close button was clicked.
pub fn dialog<R>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (Option<R>, bool) {
    let mut close = false;
    // First time: centered on the screen (after that egui remembers where it was moved).
    let center = ctx.content_rect().center();
    let shown = egui::Window::new(title)
        .id(Id::unique(id))
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(center)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(width)
        .show(ctx, |ui| {
            close = dialog_header(ui, title);
            add_contents(ui)
        });
    (shown.and_then(|r| r.inner), close)
}

/// Centered title + close button, then a separator. Returns true if close was clicked.
fn dialog_header(ui: &mut Ui, title: &str) -> bool {
    let visuals = ui.visuals().clone();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(15.5),
        visuals.strong_text_color(),
    );

    let close_rect = Rect::from_center_size(Pos2::new(rect.right() - 11.0, rect.center().y), Vec2::splat(22.0));
    let close = ui.interact(close_rect, ui.scope_id().with("dialog_close"), Sense::click());
    close.widget_info(|| WidgetInfo::labeled(Role::Button, true, "关闭"));
    let hovered = close.hovered();
    if hovered {
        ui.painter().rect_filled(close_rect, 6, visuals.widgets.hovered.weak_bg_fill);
    }
    let color = if hovered { visuals.strong_text_color() } else { visuals.weak_text_color() };
    let (c, d) = (close_rect.center(), 4.5);
    let stroke = Stroke::new(1.5, color);
    ui.painter().line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], stroke);
    ui.painter().line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], stroke);

    ui.add_space(2.0);
    ui.separator();
    ui.add_space(4.0);
    close.on_hover_text("关闭（Esc）").clicked()
}
