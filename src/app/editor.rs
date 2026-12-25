//! Card editor window, the "move to date" dialog and the day color dialog.

use eframe::egui::{self, Align, Grid, Key, Layout, RichText, TextEdit, Ui};
use egui_extras::DatePickerButton;

use super::{App, weak};
use crate::dates;
use crate::history::EditKind;
use crate::model::{Loc, MAX_SPAN, WeekendWork};
use crate::theme::{DANGER, ghost_button, primary_button};
use crate::widgets::{Action, color_choice, color_choice_opt, dialog, priority_choice};

/// Width of the text fields in the card editor.
const FIELD_W: f32 = 300.0;

/// A field name in the left column of a form.
fn field_label(ui: &mut Ui, text: &str) {
    ui.label(weak(text));
}

impl App {
    pub(super) fn card_editor(&mut self, ctx: &egui::Context) {
        let Some(id) = self.editing else { return };
        let Some((loc, _)) = self.data.locate(id) else {
            self.editing = None;
            return;
        };

        let mut close = false;
        let mut text_changed = false;
        let mut color_changed = false;
        let mut span_changed = false;
        let mut other_changed = false;
        let mut action: Option<Action> = None;
        let focus = std::mem::take(&mut self.focus_editor);
        let default = self.data.settings.weekend_work();
        let data = &mut self.data;

        let (_, close_clicked) = dialog(ctx, "card_editor", "编辑卡片", 400.0, |ui| {
            let Some(card) = data.card_mut(id) else { return };

            Grid::new("card_editor_form")
                .num_columns(2)
                .spacing([14.0, 10.0])
                .show(ui, |ui| {
                    field_label(ui, "标题");
                    let resp = ui.add(
                        TextEdit::singleline(&mut card.title)
                            .hint_text("卡片标题")
                            .desired_width(FIELD_W),
                    );
                    if focus {
                        resp.request_focus();
                    }
                    text_changed |= resp.changed();
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        close = true;
                    }
                    ui.end_row();

                    field_label(ui, "详情");
                    text_changed |= ui
                        .add(
                            TextEdit::multiline(&mut card.detail)
                                .hint_text("具体内容、链接、待办…")
                                .desired_rows(5)
                                .desired_width(FIELD_W),
                        )
                        .changed();
                    ui.end_row();

                    field_label(ui, "颜色");
                    color_changed |= color_choice(ui, &mut card.color);
                    ui.end_row();

                    field_label(ui, "优先级");
                    other_changed |= priority_choice(ui, &mut card.priority);
                    ui.end_row();

                    field_label(ui, "状态");
                    other_changed |= ui.checkbox(&mut card.done, "已完成").changed();
                    ui.end_row();

                    field_label(ui, "位置");
                    ui.horizontal(|ui| {
                        let where_ = match loc {
                            Loc::Pool => "卡片栏（未分配）".to_owned(),
                            Loc::Day(d) if card.is_multi_day() => format!(
                                "{} – {}",
                                dates::month_day_weekday(d),
                                dates::month_day_weekday(card.end_date(d))
                            ),
                            Loc::Day(d) => dates::full(d),
                        };
                        ui.label(where_);
                        if ui.small_button("改日期…").clicked() {
                            action = Some(Action::PickDate(id));
                        }
                    });
                    ui.end_row();

                    field_label(ui, "跨度");
                    ui.horizontal(|ui| {
                        let mut span = card.span_days();
                        let resp = ui.add(
                            egui::DragValue::new(&mut span)
                                .range(1..=MAX_SPAN)
                                .suffix(" 天"),
                        );
                        if resp.changed() {
                            card.span = span;
                            span_changed = true;
                        }
                        match loc {
                            Loc::Day(start) if card.is_multi_day() => {
                                let count = card.counted_days(start, default);
                                let policy = card.weekend_work.unwrap_or(default);
                                ui.label(weak(format!("计入 {count} 天 · {}", policy.label())).small())
                                    .on_hover_text("跨度按自然日计算。周末规则只影响统计，不改变起止日期。");
                            }
                            _ => {
                                ui.label(weak("周末规则仅影响跨天任务的统计").small());
                            }
                        }
                    });
                    ui.end_row();

                    field_label(ui, "周末");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (choice, tip) in [
                            (None, "自动跟随设置中的「周末不工作」选项"),
                            (Some(WeekendWork::Off), "只统计周一至周五"),
                            (Some(WeekendWork::Saturday), "统计周一至周六，周日休息"),
                            (Some(WeekendWork::Both), "每天都计入统计"),
                        ] {
                            let label = choice.map_or("跟随全局", WeekendWork::label);
                            let mut text = RichText::new(label);
                            if choice == card.weekend_work {
                                text = text.strong();
                            }
                            other_changed |= ui.selectable_value(&mut card.weekend_work, choice, text)
                                .on_hover_text(tip)
                                .changed();
                        }
                    });
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui
                    .button("复制")
                    .on_hover_text("复制一张放在旁边（快捷键 Ctrl+C）")
                    .clicked()
                {
                    action = Some(Action::Duplicate(id));
                }
                if matches!(loc, Loc::Day(_)) && ui.button("移回卡片栏").clicked() {
                    action = Some(Action::ToPool(id));
                }
                if ghost_button(ui, RichText::new("删除").color(DANGER))
                    .on_hover_text("删除这张卡片（快捷键 Del），可用 Ctrl+Z 撤销")
                    .clicked()
                {
                    action = Some(Action::Delete(id));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "完成").clicked() {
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
        if span_changed {
            self.changed(EditKind::CardSpan(id));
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
        if close_clicked || close {
            self.editing = None;
        }
        if let Some(a) = action {
            self.apply_actions(vec![a]);
        }
    }

    pub(super) fn move_dialog(&mut self, ctx: &egui::Context) {
        let Some((ids, mut date)) = self.move_dialog.clone() else { return };
        let ids: Vec<u64> = ids.into_iter().filter(|&id| self.data.card(id).is_some()).collect();
        let what = match ids.as_slice() {
            [] => {
                self.move_dialog = None;
                return;
            }
            [one] => format!("「{}」", self.data.card(*one).map_or("", |c| c.display_title())),
            many => format!("选中的 {} 张卡片", many.len()),
        };

        let mut decided: Option<bool> = None;
        let (_, close_clicked) = dialog(ctx, "move_dialog", "移动到日期", 280.0, |ui| {
            ui.label(format!("把{what}移动到："));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add(
                    DatePickerButton::new(&mut date)
                        .id_salt("move_to_date")
                        .calendar_week(false),
                );
                ui.label(weak(format!("周{}", dates::weekday_cn(date))));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "移动").clicked() {
                    decided = Some(true);
                }
                if ghost_button(ui, "取消").clicked() {
                    decided = Some(false);
                }
            });
        });

        if decided == Some(true) {
            self.move_cards_to_day(&ids, date);
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        self.move_dialog = if close_clicked || decided.is_some() || escape {
            None
        } else {
            Some((ids, date))
        };
    }

    /// Custom color for a date column (opened from the column's right-click menu).
    pub(super) fn day_color_dialog(&mut self, ctx: &egui::Context) {
        let Some(date) = self.day_color_dialog else { return };
        let current = self.data.days.get(&date).and_then(|d| d.color);
        let mut done = false;
        let mut set: Option<Option<crate::model::Rgb>> = None;
        let (_, close_clicked) = dialog(ctx, "day_color_dialog", "日期颜色", 320.0, |ui| {
            ui.label(format!("{} 这一列的颜色", dates::full(date)));
            ui.add_space(4.0);
            if let Some(c) = color_choice_opt(ui, current) {
                set = Some(Some(c));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "完成").clicked() {
                    done = true;
                }
                if current.is_some() && ghost_button(ui, "清除颜色").clicked() {
                    set = Some(None);
                }
            });
        });
        if let Some(color) = set {
            // Dragging around in the color picker merges into one undo step.
            self.set_day_color(date, color, EditKind::DayColor(date));
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if close_clicked || done || escape {
            self.day_color_dialog = None;
        }
    }
}
