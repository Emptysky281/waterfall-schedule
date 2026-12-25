//! The date columns (top half).

use eframe::egui::{
    self, Align, Color32, Frame, Id, Layout, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
    containers::scroll_area::{DragScroll, ScrollSource},
};
use jiff::civil::Date;

use super::{App, weak};
use crate::dates::{self, days};
use crate::model::{Card, Data, Day, Loc, Rgb, SpanEntry};
use crate::theme::{ACCENT, DANGER, WEEKEND, color32, mix, pill};
use crate::widgets::{
    Action, COL_PAD, COL_STRIDE, COL_W, DropTarget, NOTE_H, SPAN_CARD_H, SPAN_GAP,
    ViewState, card_ui, edge_autoscroll, paint_card, preset_swatches, span_card_ui, wheel_scrolls_sideways,
};

impl App {
    pub(super) fn days_panel(
        &mut self,
        ui: &mut Ui,
        mut vs: ViewState<'_>,
        actions: &mut Vec<Action>,
        drop: &mut Option<DropTarget>,
    ) {
        egui::CentralPanel::default_margins().show(ui, |ui| {
            // Dragging on empty space (not on a card) draws a selection box.
            let background = ui.interact(ui.max_rect(), ui.scope_id().with("days_marquee"), Sense::drag());
            self.marquee_input(&background);
            // Uses last frame's overflowing card areas (this frame's are not laid out yet).
            wheel_scrolls_sideways(ui, &self.overflow_zones);

            let (first, last) = self.visible_range();
            let columns: Vec<_> = (0..self.data.settings.num_days)
                .map(|i| first.saturating_add(days(i)))
                .filter(|&d| {
                    self.data.settings.show_weekends || !dates::is_weekend(d) || self.search_weekend == Some(d)
                })
                .collect();
            if columns.is_empty() {
                self.day_col_rects.clear();
                self.overflow_zones.clear();
                self.days_scroll_x = 0.0;
                self.days_max_scroll_x = 0.0;
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.label("当前日期范围只有周末，已按设置隐藏。");
                    if ui.button("显示周末").clicked() {
                        self.set_show_weekends(true);
                    }
                });
                return;
            }
            // Jump to the next displayed day for hidden targets (or the last
            // column at the right boundary). Keep an out-of-range startup inert.
            if let Some((date, align)) = vs.scroll_to
                && ((first..=last).contains(&date) || align == Some(Align::Min))
            {
                let index = columns.partition_point(|&d| d < date).min(columns.len() - 1);
                vs.scroll_to = Some((columns[index], align));
            }
            let mut spans = self.data.spanning_cards(&columns);
            let drag_span = if vs.dragging.is_some() && vs.drag_group.len() == 1 {
                self.data.card(vs.drag_group[0]).map_or(1, |c| c.span_days())
            } else {
                1
            };
            let resize_range = self.resizing.and_then(|rs| {
                let card = self.data.card(rs.id)?;
                Some((rs.start, card.end_date(rs.start)))
            });

            let mut overflow_zones = Vec::new();
            let mut col_rects: Vec<(Date, Rect)> = Vec::with_capacity(columns.len());
            // Columns have a fixed height; a day with too many cards scrolls on its own.
            let col_h = (ui.available_height() - 14.0).max(160.0);
            // Shared lanes must line up across dates. Allow room for pinned notes,
            // an overflow button and a usable scrolling list even in a short window.
            let body = col_h - HEADER_H - 2.0 * COL_PAD;
            let note_space = columns.iter().copied()
                .filter(|d| vs.note_open == Some(*d) || self.data.days.get(d).is_some_and(|day| !day.note.is_empty()))
                .filter(|d| spans.iter().any(|s| s.vis_start <= *d && *d <= s.vis_end))
                .map(|d| note_height(ui, d) + ui.spacing().item_spacing.y)
                .fold(0.0, f32::max);
            let room = (body * 0.5).min(body - note_space - MORE_H - ui.spacing().item_spacing.y - MIN_LIST_H);
            let limit = ((room / ROW_H) as usize).clamp(1, 5);
            // A hidden bar opened via the overflow menu or search must be editable in place.
            if let Some(id) = vs.resizing.or_else(|| vs.selection.last().copied()) {
                reveal_span(&mut spans, id, limit);
            }
            let out = ScrollArea::horizontal()
                .id_salt("days_scroll")
                .auto_shrink([false, false])
                // Not by dragging the background: that draws a selection box.
                .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
                .show(ui, |ui| {
                    let grid = ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for &date in &columns {
                            let band = DayBand::new(&spans, date, limit);
                            let col_rect = day_column(
                                ui,
                                date,
                                &mut self.data,
                                col_h,
                                &band,
                                drag_span,
                                vs,
                                actions,
                                drop,
                                &mut overflow_zones,
                            );
                            col_rects.push((date, col_rect));
                        }
                    }).response.rect;

                    // A single calendar surface. Paint the grid first so spanning bars
                    // naturally cover the rules, including when several lanes overlap.
                    let rule = ui.visuals().widgets.noninteractive.bg_stroke;
                    let band_top = grid.top() + HEADER_H + COL_PAD;
                    ui.painter().hline(grid.x_range(), grid.top() + HEADER_H, rule);
                    for &(_, rect) in col_rects.iter().skip(1) {
                        ui.painter().vline(rect.left(), rect.y_range(), rule);
                    }

                    // Show one continuous footprint, not an outline around each day.
                    let highlight = resize_range.or_else(|| match *drop {
                        Some(DropTarget { loc: Loc::Day(start), .. }) => {
                            Some((start, start.saturating_add(days(i64::from(drag_span - 1)))))
                        }
                        _ => None,
                    });
                    if let Some((start, end)) = highlight {
                        let footprint = col_rects
                            .iter()
                            .filter(|(date, _)| (start..=end).contains(date))
                            .map(|(_, rect)| *rect)
                            .reduce(Rect::union);
                        if let Some(rect) = footprint {
                            ui.painter().rect(
                                rect,
                                4,
                                ACCENT.gamma_multiply(0.08),
                                Stroke::new(1.5, ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                    }

                    // Multi-day cards laid out in horizontal lanes across the columns.
                    for entry in spans.iter().filter(|s| s.lane < limit) {
                        let Some(card) = self.data.card(entry.id) else { continue };
                        let Some((_, left_col)) = col_rects.iter().find(|(d, _)| *d == entry.vis_start)
                        else {
                            continue;
                        };
                        let Some((_, right_col)) = col_rects.iter().find(|(d, _)| *d == entry.vis_end)
                        else {
                            continue;
                        };
                        let y = band_top + entry.lane as f32 * ROW_H;
                        let bar_rect = Rect::from_min_max(
                            egui::pos2(left_col.left() + COL_PAD, y),
                            egui::pos2(right_col.right() - COL_PAD, y + SPAN_CARD_H),
                        );
                        span_card_ui(
                            ui,
                            card,
                            entry.start,
                            bar_rect,
                            entry.start < entry.vis_start,
                            entry.end > last,
                            vs,
                            actions,
                        );
                    }

                    if vs.dragging.is_some() || vs.resizing.is_some() {
                        edge_autoscroll(ui, ui.clip_rect(), vs.pointer, true, false);
                    }
                });
            self.overflow_zones = overflow_zones;
            self.day_col_rects = col_rects;
            self.days_scroll_x = out.state.clamped_offset().x;
            self.days_max_scroll_x = (out.content_size.x - out.inner_rect.width()).max(0.0);
        });
    }
}

/// All headers share a baseline, independent of the today badge or day color.
const HEADER_H: f32 = 42.0;
const ROW_H: f32 = SPAN_CARD_H + SPAN_GAP;
const MORE_H: f32 = 24.0;
const MIN_LIST_H: f32 = 40.0;

/// The visible rows are obstacles, not one solid block of reserved space.
#[derive(Default)]
struct DayBand<'a> {
    rows: Vec<usize>,
    hidden: Vec<&'a SpanEntry>,
}

impl<'a> DayBand<'a> {
    fn new(spans: &'a [SpanEntry], date: Date, limit: usize) -> Self {
        let mut band = Self::default();
        for span in spans.iter().filter(|s| s.vis_start <= date && date <= s.vis_end) {
            if span.lane < limit {
                band.rows.push(span.lane);
            } else {
                band.hidden.push(span);
            }
        }
        band.rows.sort_unstable();
        band
    }
}

/// Temporarily swap only the overlapping bars out of the last visible row.
/// Recompute from the original lanes every frame; never reorder stored cards.
fn reveal_span(spans: &mut [SpanEntry], id: u64, limit: usize) {
    let Some(&target) = spans.iter().find(|s| s.id == id && s.lane >= limit) else { return };
    for span in spans {
        if span.id == id {
            span.lane = limit - 1;
        } else if span.lane == limit - 1
            && span.vis_start <= target.vis_end
            && target.vis_start <= span.vis_end
        {
            span.lane = limit;
        }
    }
}

/// Use the real card renderer to measure the next single, including wrapped
/// titles, badges and details. Never skip ahead in the user's manual order.
fn fill_gaps<'a>(
    ui: &mut Ui,
    date: Date,
    rows: &[usize],
    singles: &mut std::iter::Peekable<impl Iterator<Item = (usize, &'a Card)>>,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
) -> Vec<(usize, Rect)> {
    let top = ui.cursor().top();
    let mut placed = Vec::new();
    let mut measured = None;
    for &row in rows {
        let bar_top = top + row as f32 * ROW_H;
        while bar_top > ui.cursor().top() + 1.0 {
            let Some(&(index, card)) = singles.peek() else { break };
            let height = measured.get_or_insert_with(|| {
                let mut probe = ui.new_child(UiBuilder::new().invisible());
                paint_card(&mut probe, card, COL_W, card.is_overdue(date, vs.today)).height()
            });
            if ui.cursor().top() + *height + SPAN_GAP > bar_top + 0.5 {
                break;
            }
            singles.next();
            measured = None;
            let rect = card_ui(ui, card, COL_W, Loc::Day(date), vs, actions);
            placed.push((index, rect));
        }
        ui.add_space(bar_top + ROW_H - ui.cursor().top());
    }
    placed
}

fn overflow_menu(button: &egui::Response, hidden: &[&SpanEntry], data: &Data, actions: &mut Vec<Action>) {
    egui::Popup::menu(button).show(|ui| {
        ui.set_width(300.0);
        ui.label(weak("选择跨天任务以查看和编辑").small());
        ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
            for span in hidden {
                let Some(card) = data.card(span.id) else { continue };
                let range = format!("{}–{}", dates::month_day(span.start), dates::month_day(span.end));
                let check = if card.done { "✓ " } else { "" };
                let label = format!("{check}{}  ·  {range}", card.display_title());
                let button = ui.add(egui::Button::new(label).truncate());
                if button.on_hover_text(card.display_title()).clicked() {
                    actions.push(Action::Edit(card.id));
                    ui.close();
                }
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn day_column(
    ui: &mut Ui,
    date: Date,
    data: &mut Data,
    col_h: f32,
    band: &DayBand<'_>,
    drag_span: u16,
    vs: ViewState<'_>,
    actions: &mut Vec<Action>,
    drop: &mut Option<DropTarget>,
    overflow_zones: &mut Vec<Rect>,
) -> Rect {
    let (done, total, has_overdue) = data.day_progress(date, vs.today);
    let day = data.days.entry(date).or_default();
    let is_today = date == vs.today;
    let visuals = ui.visuals();
    let day_color = day.color;
    let marker = day_color.map(color32).or_else(|| is_today.then_some(ACCENT));
    let base = visuals.faint_bg_color;
    let col_fill = match marker {
        Some(c) => mix(base, c, if visuals.dark_mode { 0.11 } else { 0.08 }),
        None => base,
    };

    let mut more_button = None;
    let mut fixed_count = 0;
    let Day { cards, note, .. } = day;
    let mut single_cards = Vec::new();
    let mut cards_top = 0.0;
    let mut cards_view = Rect::NOTHING;

    let (col_rect, col_resp) = ui
        .allocate_ui_with_layout(
            Vec2::new(COL_STRIDE, col_h),
            Layout::top_down(Align::Min),
            |ui| {
                // Senses clicks *below* the cards and buttons in it: right-clicking empty
                // space or the header opens the column menu, cards keep their own menu.
                let scope = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
                Frame::new()
                    .fill(col_fill)
                    .inner_margin(COL_PAD as i8)
                    .show(ui, |ui| {
                        ui.set_width(COL_W);
                        // Full height even when empty, so every day is an easy drop target.
                        ui.set_min_height(col_h - 2.0 * COL_PAD);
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
                                .on_hover_text(format!("{}\n右键这一列可设置颜色", dates::full(date)));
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
                                if total > 0 {
                                    let text = RichText::new(format!("{done}/{total}")).small();
                                    let text = if has_overdue { text.color(DANGER) } else { text.weak() };
                                    let mut tip = format!("已完成 {done} / 共 {total}");
                                    if has_overdue {
                                        tip.push_str("（有逾期未完成）");
                                    }
                                    ui.label(text).on_hover_text(tip);
                                }
                            });
                        });

                        ui.add_space(top + HEADER_H - ui.cursor().top());
                        let mut singles = cards.iter().enumerate().filter(|(_, c)| !c.is_multi_day()).peekable();
                        single_cards = fill_gaps(ui, date, &band.rows, &mut singles, vs, actions);
                        fixed_count = single_cards.len();
                        if !band.hidden.is_empty() {
                            let label = format!("另有 {} 项跨天任务  ▾", band.hidden.len());
                            more_button = Some(ui.add_sized([COL_W, MORE_H], egui::Button::new(label)));
                        }

                        // The remaining single-day cards scroll independently under the last bar.
                        cards_top = ui.cursor().top();
                        let bottom = top + (col_h - 2.0 * COL_PAD);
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
                            .min_scrolled_height(MIN_LIST_H)
                            .max_height((bottom - cards_top - note_space).max(MIN_LIST_H))
                            .auto_shrink([false, true])
                            .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
                            .show(ui, |ui| {
                                for (raw_idx, card) in singles {
                                    let r = card_ui(ui, card, COL_W, Loc::Day(date), vs, actions);
                                    single_cards.push((raw_idx, r));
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

    if let Some(color) = marker {
        let band = Rect::from_min_size(col_rect.min, Vec2::new(col_rect.width(), 3.0));
        ui.painter().rect_filled(band, 0, color);
    }
    let list_len = cards.len();
    let has_note = !note.is_empty();
    if let Some(button) = more_button {
        overflow_menu(&button, &band.hidden, data, actions);
    }
    col_resp.context_menu(|ui| day_menu(ui, date, day_color, has_note, actions));

    if let Some((target_date, align)) = vs.scroll_to
        && target_date == date
    {
        ui.scroll_to_rect(col_rect, align);
    }

    // Drop target detection + insertion indicator.
    if vs.dragging.is_none() {
        return col_rect;
    }
    let Some(p) = vs.pointer else {
        return col_rect;
    };
    if !col_rect.contains(p) || !ui.clip_rect().contains(p) {
        return col_rect;
    }
    // Offscreen items scrolled behind the bars must not steal an insertion
    // intended for a single card in a fixed gap.
    let vis_idx = if p.y < cards_top {
        single_cards[..fixed_count].partition_point(|(_, r)| r.center().y < p.y)
    } else {
        fixed_count + single_cards[fixed_count..].partition_point(|(_, r)| r.center().y < p.y)
    };
    let index = single_cards.get(vis_idx).map_or(list_len, |(raw, _)| *raw);
    *drop = Some(DropTarget {
        loc: Loc::Day(date),
        index,
    });
    let painter = ui.painter();
    if drag_span <= 1 {
        let mut y = if let Some((_, next)) = single_cards.get(vis_idx) {
            next.top() - 3.0
        } else if vis_idx == fixed_count {
            cards_top + 2.0
        } else {
            single_cards[vis_idx - 1].1.bottom() + 3.0
        };
        if vis_idx >= fixed_count && cards_view.height() > 4.0 {
            // Neighbouring cards may be scrolled out of view: keep the line inside it.
            y = y.clamp(cards_view.top() + 1.0, cards_view.bottom() - 1.0);
        }
        painter.hline(
            (col_rect.left() + COL_PAD)..=(col_rect.right() - COL_PAD),
            y,
            Stroke::new(3.0, ACCENT),
        );
    }
    col_rect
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
