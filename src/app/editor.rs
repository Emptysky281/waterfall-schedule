//! Card editor window and the "move to date" dialog.

use eframe::egui::{self, Align, Id, Key, Layout, RichText, TextEdit};
use egui_extras::DatePickerButton;

use super::{App, weak};
use crate::dates;
use crate::history::EditKind;
use crate::model::Loc;
use crate::theme::DANGER;
use crate::widgets::{Action, color_choice, color_choice_opt, priority_choice};

impl App {
    pub(super) fn card_editor(&mut self, ctx: &egui::Context) {
        let Some(id) = self.editing else { return };
        let Some((loc, _)) = self.data.locate(id) else {
            self.editing = None;
            return;
        };

        let mut open = true;
        let mut close = false;
        let mut text_changed = false;
        let mut color_changed = false;
        let mut other_changed = false;
        let mut action: Option<Action> = None;
        let focus = std::mem::take(&mut self.focus_editor);
        let data = &mut self.data;
        let confirm_delete = &mut self.confirm_delete;

        egui::Window::new("编辑卡片")
            .id(Id::unique("card_editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(360.0)
            .show(ctx, |ui| {
                let Some(card) = data.card_mut(id) else { return };

                ui.label("标题");
                let resp = ui.add(
                    TextEdit::singleline(&mut card.title)
                        .hint_text("卡片标题")
                        .desired_width(f32::INFINITY),
                );
                if focus {
                    resp.request_focus();
                }
                text_changed |= resp.changed();
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    close = true;
                }

                ui.add_space(4.0);
                ui.label("详情");
                text_changed |= ui
                    .add(
                        TextEdit::multiline(&mut card.detail)
                            .hint_text("具体内容、链接、待办…")
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("颜色");
                    color_changed |= color_choice(ui, &mut card.color);
                });
                ui.horizontal(|ui| {
                    ui.label("优先级");
                    other_changed |= priority_choice(ui, &mut card.priority);
                });
                other_changed |= ui.checkbox(&mut card.done, "已完成").changed();

                ui.horizontal(|ui| {
                    let where_ = match loc {
                        Loc::Pool => "卡片栏（未分配）".to_owned(),
                        Loc::Day(d) => dates::full(d),
                    };
                    ui.label(weak(format!("位置：{where_}")));
                    if ui.small_button("改日期…").clicked() {
                        action = Some(Action::PickDate(id));
                    }
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("复制").clicked() {
                        action = Some(Action::Duplicate(id));
                    }
                    if matches!(loc, Loc::Day(_)) && ui.button("移回卡片栏").clicked() {
                        action = Some(Action::ToPool(id));
                    }
                    if *confirm_delete {
                        ui.label(RichText::new("确定删除？").color(DANGER));
                        if ui.button(RichText::new("删除").color(DANGER)).clicked() {
                            action = Some(Action::Delete(id));
                        }
                        if ui.button("取消").clicked() {
                            *confirm_delete = false;
                        }
                    } else if ui.button(RichText::new("删除").color(DANGER)).clicked() {
                        *confirm_delete = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("完成").clicked() {
                            close = true;
                        }
                    });
                });
            });

        if text_changed {
            self.changed(EditKind::CardText(id));
        }
        if color_changed {
            // Mergeable: dragging around in the color picker is one undo step.
            self.changed(EditKind::CardColor(id));
        }
        if other_changed {
            self.changed(EditKind::Discrete);
        }
        if self.dragging.is_none()
            && self.move_dialog.is_none()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            close = true;
        }
        if !open || close {
            self.editing = None;
            self.confirm_delete = false;
        }
        if let Some(a) = action {
            self.apply_actions(vec![a]);
        }
    }

    pub(super) fn move_dialog(&mut self, ctx: &egui::Context) {
        let Some((id, mut date)) = self.move_dialog else { return };
        let Some(card) = self.data.card(id) else {
            self.move_dialog = None;
            return;
        };
        let title = card.display_title().to_owned();

        let mut open = true;
        let mut decided: Option<bool> = None;
        egui::Window::new("移动到日期")
            .id(Id::unique("move_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("把「{title}」移动到："));
                ui.horizontal(|ui| {
                    ui.add(
                        DatePickerButton::new(&mut date)
                            .id_salt("move_to_date")
                            .calendar_week(false),
                    );
                    ui.label(format!("周{}", dates::weekday_cn(date)));
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("移动").clicked() {
                        decided = Some(true);
                    }
                    if ui.button("取消").clicked() {
                        decided = Some(false);
                    }
                });
            });

        if decided == Some(true) {
            self.apply_actions(vec![Action::MoveTo(id, date)]);
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        self.move_dialog = if !open || decided.is_some() || escape {
            None
        } else {
            Some((id, date))
        };
    }

    /// Custom color for a date column (opened from the column's right-click menu).
    pub(super) fn day_color_dialog(&mut self, ctx: &egui::Context) {
        let Some(date) = self.day_color_dialog else { return };
        let current = self.data.days.get(&date).and_then(|d| d.color);
        let mut open = true;
        let mut done = false;
        let mut set: Option<Option<crate::model::Rgb>> = None;
        egui::Window::new("日期颜色")
            .id(Id::unique("day_color_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("{} 这一列的颜色", dates::full(date)));
                ui.add_space(4.0);
                if let Some(c) = color_choice_opt(ui, current) {
                    set = Some(Some(c));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if current.is_some() && ui.button("清除颜色").clicked() {
                        set = Some(None);
                    }
                    if ui.button("完成").clicked() {
                        done = true;
                    }
                });
            });
        if let Some(color) = set {
            // Dragging around in the color picker merges into one undo step.
            self.set_day_color(date, color, EditKind::DayColor(date));
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if !open || done || escape {
            self.day_color_dialog = None;
        }
    }
}
