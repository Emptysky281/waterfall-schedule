//! Global search (toolbar): card titles and details, notes, and dates, with a
//! dropdown of results. Clicking a result jumps to it.

use eframe::egui::{
    self, Align2, Area, Color32, CursorIcon, FontId, Frame, Id, Key, Order, Pos2, Response, Role,
    ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2, WidgetInfo, pos2,
};
use jiff::civil::Date;

use super::{App, weak};
use crate::dates;
use crate::model::{Hit, Loc};
use crate::theme::color32;

const POPUP_W: f32 = 380.0;
const MAX_ROWS: usize = 100;

#[derive(Clone, Copy, Debug)]
enum Target {
    Card(Loc, u64),
    Note(Date),
}

struct Row {
    target: Target,
    title: String,
    sub: String,
    /// Card color; `None` for notes.
    dot: Option<Color32>,
    done: bool,
}

impl App {
    pub(super) fn search_box(&mut self, ui: &mut Ui) {
        let resp = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("🔍 搜索卡片、备注、日期")
                .desired_width(200.0),
        );
        self.search_anchor = resp.rect;
        let resp = resp.on_hover_text("Ctrl+F；回车打开第一条结果，Esc 清空");
        if std::mem::take(&mut self.focus_search) {
            resp.request_focus();
        }
        if resp.changed() {
            self.search_weekend = None;
        }
        if resp.changed() || resp.gained_focus() {
            self.search_popup = !self.search.trim().is_empty();
        }
        if resp.lost_focus() {
            let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if escape {
                self.clear_search();
            } else if enter && let Some(row) = self.search_rows().first() {
                let target = row.target;
                self.activate(target);
            }
        }
        if !self.search.is_empty() && ui.small_button("✖").on_hover_text("清空搜索").clicked() {
            self.clear_search();
        }
    }

    fn clear_search(&mut self) {
        self.search.clear();
        self.search_weekend = None;
        self.search_popup = false;
    }

    fn search_rows(&self) -> Vec<Row> {
        let query = self.search.trim().to_lowercase();
        self.data
            .search_all(&query)
            .into_iter()
            .map(|hit| match hit {
                Hit::Card(loc, card) => {
                    let place = match loc {
                        Loc::Pool => {
                            if card.is_multi_day() {
                                format!("卡片栏 · {}天", card.span_days())
                            } else {
                                "卡片栏".to_owned()
                            }
                        }
                        Loc::Day(d) => {
                            if card.is_multi_day() {
                                format!(
                                    "{}–{}（{}）",
                                    dates::month_day(d),
                                    dates::month_day(card.end_date(d)),
                                    card.duration_text(d, self.data.settings.weekend_work())
                                )
                            } else {
                                dates::month_day_weekday(d)
                            }
                        }
                    };
                    // If only the detail matched, show where.
                    let sub = match snippet(&card.detail, &query) {
                        Some(s) if !card.title.to_lowercase().contains(&query) => format!("{place} · {s}"),
                        _ => place,
                    };
                    Row {
                        target: Target::Card(loc, card.id),
                        title: card.display_title().to_owned(),
                        sub,
                        dot: Some(color32(card.color)),
                        done: card.done,
                    }
                }
                Hit::Note(date, note) => Row {
                    target: Target::Note(date),
                    title: snippet(note, &query).unwrap_or_else(|| first_line(note)),
                    sub: format!("{} · 备注", dates::month_day_weekday(date)),
                    dot: None,
                    done: false,
                },
            })
            .collect()
    }

    pub(super) fn search_popup(&mut self, ctx: &egui::Context, pointer: Option<Pos2>) {
        if !self.search_popup || self.search.trim().is_empty() {
            return;
        }
        // A click outside the popup and the search box closes it (the query stays,
        // so matches stay highlighted).
        let pressed = ctx.input(|i| i.pointer.any_pressed());
        if pressed
            && let Some(p) = pointer
            && !self.search_popup_rect.contains(p)
            && !self.search_anchor.contains(p)
        {
            self.search_popup = false;
            return;
        }

        let rows = self.search_rows();
        let mut clicked = None;
        let area = Area::new(Id::unique("search_popup"))
            .order(Order::Foreground)
            .fixed_pos(self.search_anchor.left_bottom() + Vec2::new(0.0, 4.0))
            .show(ctx, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(POPUP_W);
                    let header = if rows.is_empty() {
                        "没有找到".to_owned()
                    } else {
                        format!("找到 {} 条 · 单击跳转，回车打开第一条", rows.len())
                    };
                    ui.label(weak(header).small());
                    ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for row in rows.iter().take(MAX_ROWS) {
                            if hit_row(ui, row).clicked() {
                                clicked = Some(row.target);
                            }
                        }
                        if rows.len() > MAX_ROWS {
                            ui.label(weak(format!(
                                "……还有 {} 条，请输入更多关键字",
                                rows.len() - MAX_ROWS
                            )));
                        }
                    });
                });
            });
        self.search_popup_rect = area.response.rect;
        if let Some(target) = clicked {
            self.activate(target);
        }
    }

    /// Show a search result: jump to its date (or open the card pool) and open it.
    fn activate(&mut self, target: Target) {
        self.search_popup = false;
        self.search_weekend = match target {
            Target::Card(Loc::Day(d), _) | Target::Note(d)
                if !self.data.settings.show_weekends && dates::is_weekend(d) => Some(d),
            _ => None,
        };
        match target {
            Target::Card(Loc::Day(date), id) => {
                self.reveal(date);
                self.scroll_to_card = Some(id); // it may be far down a long day
                self.open_editor(id, false);
            }
            Target::Card(Loc::Pool, id) => {
                if self.data.settings.pool_collapsed {
                    self.data.settings.pool_collapsed = false;
                    self.mark_dirty();
                }
                self.open_editor(id, false);
            }
            Target::Note(date) => {
                self.reveal(date);
                self.note_open = Some(date);
                self.focus_note = Some(date);
            }
        }
    }
}

/// One clickable result: color dot, title, and where it is.
fn hit_row(ui: &mut Ui, row: &Row) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {}", row.title, row.sub)));
    let visuals = ui.visuals().clone();
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4, visuals.widgets.hovered.weak_bg_fill);
    }
    let painter = ui.painter_at(rect);
    let dot_center = pos2(rect.left() + 12.0, rect.top() + 12.0);
    match row.dot {
        Some(color) => {
            painter.circle_filled(dot_center, 5.0, color);
        }
        None => {
            painter.circle_stroke(dot_center, 4.5, Stroke::new(1.5, visuals.weak_text_color()));
        }
    }
    let title_color = if row.done {
        visuals.weak_text_color()
    } else {
        visuals.text_color()
    };
    let title = if row.done { format!("✓ {}", row.title) } else { row.title.clone() };
    painter.text(
        pos2(rect.left() + 24.0, rect.top() + 3.0),
        Align2::LEFT_TOP,
        first_line(&title),
        FontId::proportional(14.0),
        title_color,
    );
    painter.text(
        pos2(rect.left() + 24.0, rect.top() + 21.0),
        Align2::LEFT_TOP,
        &row.sub,
        FontId::proportional(11.5),
        visuals.weak_text_color(),
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn first_line(s: &str) -> String {
    s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_owned()
}

/// The line of `text` that contains `query_lower`, trimmed to ~30 chars around the match.
fn snippet(text: &str, query_lower: &str) -> Option<String> {
    let line = text.lines().find(|l| l.to_lowercase().contains(query_lower))?.trim();
    const MAX: usize = 30;
    if line.chars().count() <= MAX {
        return Some(line.to_owned());
    }
    // Start a little before the match (char index of the match in the lowercased line).
    let lower = line.to_lowercase();
    let byte = lower.find(query_lower).unwrap_or(0);
    let at = lower[..byte].chars().count();
    let start = at.saturating_sub(8);
    let mut s: String = line.chars().skip(start).take(MAX).collect();
    if start > 0 {
        s.insert(0, '…');
    }
    if start + MAX < line.chars().count() {
        s.push('…');
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets() {
        assert_eq!(snippet("第一行\n带 Alpha 的行", "alpha").unwrap(), "带 Alpha 的行");
        assert!(snippet("没有", "alpha").is_none());
        let long = format!("{}关键字{}", "前".repeat(40), "后".repeat(40));
        let s = snippet(&long, "关键字").unwrap();
        assert!(s.starts_with('…') && s.ends_with('…') && s.contains("关键字"), "{s}");
        assert_eq!(first_line("\n  第二行 \n"), "第二行");
    }
}
