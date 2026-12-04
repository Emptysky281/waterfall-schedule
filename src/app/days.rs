//! The date columns (top half).

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Id, Layout, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
    containers::scroll_area::{DragScroll, ScrollSource},
};
use jiff::civil::Date;

use super::{App, weak};
use crate::dates::{self, days};
use crate::model::{Day, Loc, Rgb};
use crate::theme::{ACCENT, DANGER, WEEKEND, color32, mix, pill};
use crate::widgets::{
    Action, COL_W, DropTarget, NOTE_H, ViewState, card_ui, edge_autoscroll, preset_swatches,
    wheel_scrolls_sideways,
};

impl App {
    pub(super) fn days_panel(
        &mut self,
        ui: &mut Ui,
        vs: ViewState<'_>,
        actions: &mut Vec<Action>,
        drop: &mut Option<DropTarget>,
    ) {
        egui::CentralPanel::default_margins().show(ui, |ui| {
            // Dragging on empty space (not on a card) draws a selection box.
            let background = ui.interact(ui.max_rect(), ui.scope_id().with("days_marquee"), Sense::drag());
            self.marquee_input(&background);
            // Uses last frame's overflowing card areas (this frame's are not laid out yet).
            wheel_scrolls_sideways(ui, &self.overflow_zones);
            let mut overflow_zones = Vec::new();
            // Columns have a fixed height; a day with too many cards scrolls on its own.
            let col_h = (ui.available_height() - 14.0).max(160.0);
            ScrollArea::horizontal()
                .id_salt("days_scroll")
                .auto_shrink([false, false])
                // Not by dragging the background: that draws a selection box.
                .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for i in 0..self.data.settings.num_days {
                            let date = self.start.saturating_add(days(i));
                            let day = self.data.days.entry(date).or_default();
                            day_column(ui, date, day, col_h, vs, actions, drop, &mut overflow_zones);
                        }
                    });
                    if vs.dragging.is_some() {
                        edge_autoscroll(ui, ui.clip_rect(), vs.pointer, true, false);
                    }
                });
            self.overflow_zones = overflow_zones;
        });
    }
}

/// Corner radius of the date columns.
const COL_RADIUS: u8 = 10;

#[allow(clippy::too_many_arguments)]
fn day_column(
    ui: &mut Ui,
    date: Date,
    day: &mut Day,
    col_h: f32,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
    drop: &mut Option<DropTarget>,
    overflow_zones: &mut Vec<Rect>,
) {
    let is_today = date == vs.today;
    let is_past = date < vs.today;
    let visuals = ui.visuals().clone();
    let day_color = day.color;
    // Tints blend with the (opaque) panel color. (`faint_bg_color` is transparent in
    // dark mode, so blending with it gave today's column an almost black background.)
    let base = visuals.panel_fill;
    let (col_fill, mut col_stroke) = match day_color {
        Some(c) => {
            let c = color32(c);
            let t = if visuals.dark_mode { 0.16 } else { 0.12 };
            (mix(base, c, t), Stroke::new(1.0, mix(base, c, 0.55)))
        }
        None if is_today => (mix(base, ACCENT, 0.10), visuals.widgets.noninteractive.bg_stroke),
        None => (visuals.faint_bg_color, visuals.widgets.noninteractive.bg_stroke),
    };
    if is_today {
        col_stroke = Stroke::new(1.5, ACCENT);
    }

    let done = day.done_count();
    let Day { cards, note, .. } = day;
    let mut card_rects: Vec<Rect> = Vec::with_capacity(cards.len());
    let mut cards_top = 0.0;
    let mut cards_view = Rect::NOTHING;

    let (col_rect, col_resp) = ui
        .allocate_ui_with_layout(
            Vec2::new(COL_W + 16.0, col_h),
            Layout::top_down(Align::Min),
            |ui| {
                // Senses clicks *below* the cards and buttons in it: right-clicking empty
                // space or the header opens the column menu, cards keep their own menu.
                let scope = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
                Frame::new()
                    .fill(col_fill)
                    .stroke(col_stroke)
                    .corner_radius(COL_RADIUS)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(COL_W);
                        // Full height even when empty, so every day is an easy drop target.
                        ui.set_min_height(col_h - 16.0);
                        let top = ui.cursor().top();

                        // Header: 12月3日 周三 | 1/3 [备注] [+]
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.spacing_mut().button_padding = Vec2::new(4.0, 1.0);
                            let mut title = RichText::new(dates::month_day(date)).size(16.0).strong();
                            if is_today {
                                title = title.color(ACCENT);
                            }
                            ui.label(title)
                                .on_hover_text(format!("{}
右键这一列可设置颜色", dates::full(date)));
                            // Today shows a 今天 pill instead of the weekday (the hover has it).
                            if is_today {
                                pill(ui, "今天", ACCENT, Color32::WHITE);
                            } else {
                                let t = RichText::new(format!("周{}", dates::weekday_cn(date)));
                                ui.label(if dates::is_weekend(date) { t.color(WEEKEND) } else { t.weak() });
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                // Quiet buttons: a frame only on hover.
                                if ui
                                    .add(egui::Button::new("+").small().frame_when_inactive(false))
                                    .on_hover_text("在这一天新建卡片")
                                    .clicked()
                                {
                                    actions.push(Action::NewIn(Loc::Day(date)));
                                }
                                let tip = if note.is_empty() { "添加备注" } else { "编辑备注" };
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("备注").small())
                                            .small()
                                            .frame_when_inactive(false),
                                    )
                                    .on_hover_text(tip)
                                    .clicked()
                                {
                                    actions.push(Action::OpenNote(date));
                                }
                                if !cards.is_empty() {
                                    let total = cards.len();
                                    let text = RichText::new(format!("{done}/{total}")).small();
                                    let overdue = is_past && done < total;
                                    let text = if overdue { text.color(DANGER) } else { text.weak() };
                                    let mut tip = format!("已完成 {done} / 共 {total}");
                                    if overdue {
                                        tip.push_str("（有逾期未完成）");
                                    }
                                    ui.label(text).on_hover_text(tip);
                                }
                            });
                        });
                        ui.separator();

                        // Cards (the "waterfall"): between the header and the note box,
                        // scrolling on their own when there are more than fit.
                        cards_top = ui.cursor().top();
                        let bottom = top + (col_h - 16.0);
                        // The note box only exists if there is a note, or the 备注 button opened it.
                        let note_visible = !note.is_empty() || vs.note_open == Some(date);
                        let note_space = if note_visible {
                            note_height(ui, date) + ui.spacing().item_spacing.y
                        } else {
                            0.0
                        };
                        // This day's visible card list, if it overflowed last frame.
                        let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
                        let my_zone = vs
                            .scroll_zones
                            .iter()
                            .find(|z| (left..=right).contains(&z.center().x))
                            .copied();
                        let out = ScrollArea::vertical()
                            .id_salt(("cards_scroll", date))
                            .max_height((bottom - cards_top - note_space).max(40.0))
                            .auto_shrink([false, true])
                            .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
                            .show(ui, |ui| {
                                for card in cards.iter() {
                                    card_rects.push(card_ui(ui, card, COL_W, Loc::Day(date), vs, actions));
                                }
                                // Only a list that can scroll scrolls at its own edges.
                                if vs.dragging.is_some()
                                    && let Some(zone) = my_zone
                                {
                                    edge_autoscroll(ui, zone, vs.pointer, false, true);
                                }
                            });
                        cards_view = out.inner_rect;
                        if out.content_size.y > out.inner_rect.height() + 0.5 {
                            // Here the wheel scrolls this column instead of the dates.
                            overflow_zones.push(out.inner_rect.intersect(ui.clip_rect()));
                        }

                        if note_visible {
                            note_block(ui, date, note, bottom, vs, actions);
                        }
                    })
                    .response
                    .rect
                });
                (scope.inner, scope.response)
            },
        )
        .inner;

    if let Some(c) = day_color {
        let band = Rect::from_min_size(col_rect.min, Vec2::new(col_rect.width(), 4.0));
        let radius = CornerRadius { nw: COL_RADIUS, ne: COL_RADIUS, sw: 0, se: 0 };
        ui.painter().rect_filled(band, radius, color32(c));
    }
    let has_note = !note.is_empty();
    col_resp.context_menu(|ui| day_menu(ui, date, day_color, has_note, actions));

    if vs.scroll_to == Some(date) {
        ui.scroll_to_rect(col_rect, None);
    }

    // Drop target detection + insertion indicator.
    if vs.dragging.is_none() {
        return;
    }
    let Some(p) = vs.pointer else { return };
    if !col_rect.contains(p) || !ui.clip_rect().contains(p) {
        return;
    }
    let index = card_rects.iter().filter(|r| r.center().y < p.y).count();
    *drop = Some(DropTarget {
        loc: Loc::Day(date),
        index,
    });
    let painter = ui.painter();
    painter.rect_stroke(col_rect, COL_RADIUS, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    let mut y = if card_rects.is_empty() {
        cards_top + 2.0
    } else if index == 0 {
        card_rects[0].top() - 3.0
    } else {
        card_rects[index - 1].bottom() + 3.0
    };
    if cards_view.height() > 4.0 {
        // Neighbouring cards may be scrolled out of view: keep the line inside it.
        y = y.clamp(cards_view.top() + 1.0, cards_view.bottom() - 1.0);
    }
    painter.hline(
        (col_rect.left() + 10.0)..=(col_rect.right() - 10.0),
        y,
        Stroke::new(3.0, ACCENT),
    );
}

fn note_height_id(date: Date) -> Id {
    Id::unique(("note_block_height", date))
}

/// Height of a day's note block. It can't be known before layout, so this is
/// last frame's measurement.
fn note_height(ui: &Ui, date: Date) -> f32 {
    ui.data(|d| d.get_temp(note_height_id(date))).unwrap_or(48.0)
}

/// The note editor, pinned so its bottom sits at `bottom` (notes line up across
/// columns). Its height follows the text, up to [`NOTE_H`], then it scrolls.
fn note_block(
    ui: &mut Ui,
    date: Date,
    note: &mut String,
    bottom: f32,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) {
    let height_id = note_height_id(date);
    let last_h = note_height(ui, date);
    let filler = bottom - last_h - ui.cursor().top();
    if filler > 0.0 {
        ui.add_space(filler);
    }
    let block_top = ui.cursor().top();

    let visuals = ui.visuals().clone();
    // Outline the note when it matches the global search, like matching cards.
    let search_hit = !vs.search.is_empty()
        && !note.is_empty()
        && (note.to_lowercase().contains(vs.search) || dates::search_text(date).contains(vs.search));
    let stroke = if search_hit {
        Stroke::new(2.0, ACCENT)
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    ui.label(RichText::new("备注").small().weak());
    let framed = Frame::new()
        .fill(visuals.extreme_bg_color)
        .stroke(stroke)
        .corner_radius(4)
        .inner_margin(4)
        .show(ui, |ui| {
            // The date area turns the wheel into horizontal scrolling;
            // this lets a long note still scroll with the wheel.
            ui.style_mut().always_scroll_the_only_direction = true;
            ScrollArea::vertical()
                .id_salt(("note_scroll", date))
                .max_height(NOTE_H)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(note)
                            .id_salt(("note", date))
                            .frame(Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .desired_rows(1)
                            .hint_text("写点备注…"),
                    )
                })
                .inner
        });
    let resp = framed.inner;

    // Measure the block itself. (Not `ui.min_rect()`: the column has a minimum
    // height, so that bottom never moves up and the note could only ever grow.)
    let h = framed.response.rect.bottom() - block_top;
    if (h - last_h).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(height_id, h));
        ui.ctx().request_repaint(); // re-place it with the right height
    }

    if resp.changed() {
        actions.push(Action::NoteChanged(date));
    }
    if vs.focus_note == Some(date) {
        resp.request_focus();
    } else if note.is_empty() && !resp.has_focus() {
        // Opened via the button but left empty: hide it again.
        actions.push(Action::CloseNote(date));
    }
}

/// Right-click menu of a date column: its color, plus a few shortcuts.
fn day_menu(ui: &mut Ui, date: Date, color: Option<Rgb>, has_note: bool, actions: &mut Vec<Action>) {
    ui.label(weak(format!("{} 的颜色", dates::month_day_weekday(date))).small());
    if let Some(c) = preset_swatches(ui, color) {
        actions.push(Action::DayColor(date, Some(c)));
        ui.close();
    }
    if ui.button("自定义颜色…").clicked() {
        actions.push(Action::PickDayColor(date));
        ui.close();
    }
    if color.is_some() && ui.button("清除颜色").clicked() {
        actions.push(Action::DayColor(date, None));
        ui.close();
    }
    ui.separator();
    if ui.button("在这一天新建卡片").clicked() {
        actions.push(Action::NewIn(Loc::Day(date)));
        ui.close();
    }
    if ui.button(if has_note { "编辑备注" } else { "添加备注" }).clicked() {
        actions.push(Action::OpenNote(date));
        ui.close();
    }
}
