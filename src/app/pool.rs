//! The card pool (bottom half): unassigned cards and quick add.
//! Can be collapsed to a thin bar, which still accepts dropped cards.

use eframe::egui::{
    self, Align, Key, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
    containers::scroll_area::{DragScroll, ScrollSource},
};

use super::{App, weak};
use crate::history::EditKind;
use crate::model::Loc;
use crate::theme::{ACCENT, primary_button};
use crate::widgets::{Action, DropTarget, POOL_CARD_W, ViewState, card_ui, edge_autoscroll};

impl App {
    pub(super) fn pool_panel(
        &mut self,
        ui: &mut Ui,
        vs: ViewState<'_>,
        actions: &mut Vec<Action>,
        drop: &mut Option<DropTarget>,
    ) {
        if self.data.settings.pool_collapsed {
            self.pool_bar(ui, vs, drop);
        } else {
            self.pool_expanded(ui, vs, actions, drop);
        }
    }

    fn set_pool_collapsed(&mut self, collapsed: bool) {
        self.data.settings.pool_collapsed = collapsed;
        self.mark_dirty(); // a view setting: saved, but not undoable
    }

    /// Collapsed: a thin bar. Dropping a card on it puts the card back in the pool.
    fn pool_bar(&mut self, ui: &mut Ui, vs: ViewState<'_>, drop: &mut Option<DropTarget>) {
        egui::Panel::bottom("pool_collapsed")
            .exact_size(36.0)
            .show(ui, |ui| {
                let zone = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    if ui
                        .button("▲ 展开卡片栏")
                        .on_hover_text("显示卡片栏")
                        .clicked()
                    {
                        self.set_pool_collapsed(false);
                    }
                    ui.label(weak(format!("卡片栏里有 {} 张卡片", self.data.pool.len())));
                    if vs.dragging.is_some() {
                        ui.label(weak("拖到这里放回卡片栏").small());
                    }
                });
                if vs.dragging.is_some()
                    && let Some(p) = vs.pointer
                    && zone.contains(p)
                {
                    ui.painter()
                        .rect_stroke(zone.shrink(2.0), 6, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
                    *drop = Some(DropTarget {
                        loc: Loc::Pool,
                        index: self.data.pool.len(),
                    });
                }
            });
    }

    fn pool_expanded(
        &mut self,
        ui: &mut Ui,
        vs: ViewState<'_>,
        actions: &mut Vec<Action>,
        drop: &mut Option<DropTarget>,
    ) {
        egui::Panel::bottom("pool")
            .resizable(true)
            .default_size(290.0)
            .min_size(140.0)
            .show(ui, |ui| {
                let zone = ui.max_rect();
                ui.add_space(6.0);
                self.pool_header(ui, vs);
                ui.separator();
                // Dragging on empty space below the header draws a selection box.
                let below = Rect::from_min_max(egui::pos2(zone.left(), ui.cursor().top()), zone.max);
                let background = ui.interact(below, ui.scope_id().with("pool_marquee"), Sense::drag());
                self.marquee_input(&background);
                let pool_overflows = self.pool_overflows;

                let searching = !vs.search.is_empty();
                let pool = &self.data.pool;
                let visible: Vec<usize> = pool
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.matches(vs.search))
                    .map(|(i, _)| i)
                    .collect();
                let mut rects: Vec<(usize, Rect)> = Vec::with_capacity(visible.len());

                let out = ScrollArea::vertical()
                    .id_salt("pool_scroll")
                    .auto_shrink([false, false])
                    .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
                    .show(ui, |ui| {
                        const GAP: f32 = 10.0;
                        let per_row = (((ui.available_width() + GAP) / (POOL_CARD_W + GAP))
                            .floor() as usize)
                            .max(1);
                        for row in visible.chunks(per_row) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = GAP;
                                for &i in row {
                                    let r = card_ui(ui, &pool[i], POOL_CARD_W, Loc::Pool, vs, actions);
                                    rects.push((i, r));
                                }
                            });
                            ui.add_space(4.0);
                        }
                        if visible.is_empty() {
                            ui.add_space(10.0);
                            let hint = if searching && !pool.is_empty() {
                                "卡片栏里没有匹配的卡片"
                            } else if pool.is_empty() {
                                "卡片栏是空的。在上方输入标题按回车即可新建卡片，然后把它拖到某一天。"
                            } else {
                                ""
                            };
                            ui.label(weak(hint));
                        }
                        if vs.dragging.is_some() && pool_overflows {
                            edge_autoscroll(ui, ui.clip_rect(), vs.pointer, false, true);
                        }
                    });
                self.pool_overflows = out.content_size.y > out.inner_rect.height() + 0.5;

                // Drop target detection + insertion indicator.
                let Some(p) = vs.pointer else { return };
                if vs.dragging.is_none() || !zone.contains(p) {
                    return;
                }
                let painter = ui.painter();
                painter.rect_stroke(zone.shrink(2.0), 6, Stroke::new(2.0, ACCENT), StrokeKind::Inside);

                let mut index = pool.len();
                let mut marker: Option<(f32, Rect)> = None;
                if !searching {
                    if let Some(&(i, r)) = rects.iter().find(|(_, r)| r.contains(p)) {
                        if p.x < r.center().x {
                            index = i;
                            marker = Some((r.left() - 5.0, r));
                        } else {
                            index = i + 1;
                            marker = Some((r.right() + 5.0, r));
                        }
                    } else if let Some(&(_, r)) = rects.last() {
                        marker = Some((r.right() + 5.0, r));
                    }
                }
                if let Some((x, r)) = marker {
                    painter.vline(x, r.y_range(), Stroke::new(3.0, ACCENT));
                }
                *drop = Some(DropTarget {
                    loc: Loc::Pool,
                    index,
                });
            });
    }

    fn pool_header(&mut self, ui: &mut Ui, vs: ViewState<'_>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("卡片栏").size(16.0).strong());
            ui.label(weak(format!("{} 张", self.data.pool.len())).small());
            ui.separator();

            let resp = ui.add(
                TextEdit::singleline(&mut self.quick_title)
                    .hint_text("输入标题，回车快速新建")
                    .desired_width(200.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let clicked = primary_button(ui, "+ 新建卡片").clicked();
            if enter || clicked {
                let title = self.quick_title.trim().to_owned();
                if !title.is_empty() {
                    self.new_card(Loc::Pool, title);
                    self.quick_title.clear();
                    self.changed(EditKind::Discrete);
                    if enter {
                        resp.request_focus();
                    }
                } else if clicked {
                    let id = self.new_card(Loc::Pool, String::new());
                    self.open_editor(id, true);
                    self.changed(EditKind::Discrete);
                }
            }
            if !vs.search.is_empty() {
                ui.label(weak("搜索中：只显示匹配的卡片").small());
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new("▼ 收起").frame_when_inactive(false))
                    .on_hover_text("收起卡片栏（收起后仍可把卡片拖回来）")
                    .clicked()
                {
                    self.set_pool_collapsed(true);
                }
            });
        });
    }
}
