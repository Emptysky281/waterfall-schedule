//! The 设置 window: calendar view, start at login, and default card colors.

use std::path::Path;

use eframe::egui::{self, Grid, RichText, Ui};

use super::{App, weak};
use crate::autostart::{self, Status};
use crate::model::ColorRules;
use crate::theme::DANGER;
use crate::widgets::{color_choice, dialog};

impl App {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut colors_changed = false;
        let (_, close_clicked) = dialog(ctx, "settings_window", "设置", 420.0, |ui| {
                ui.strong("日历视图");
                let mut show = self.data.settings.show_weekends;
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut show, "显示周末").changed() {
                        self.set_show_weekends(show);
                    }
                    ui.label(weak("仅控制周六、周日的显示，不影响日程数据").small());
                });

                ui.horizontal(|ui| {
                    if ui.checkbox(&mut self.data.settings.weekends_off, "周末不工作").changed() {
                        self.mark_dirty();
                    }
                    ui.label(weak("跨天任务默认不统计周六、周日，可在卡片中单独设置").small());
                });

                ui.separator();
                ui.strong("开机自启");
                self.autostart_section(ui);

                ui.separator();
                ui.strong("新卡片的默认颜色");
                ui.label(
                    weak("按新建时所在的位置决定。之后拖动、移动卡片不会改变颜色；\n每张卡片也可以在编辑窗口里单独改色（含自定义颜色）。")
                        .small(),
                );
                ui.add_space(4.0);
                let rules = &mut self.data.settings.colors;
                Grid::new("color_rules")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for (label, color) in [
                            ("今天", &mut rules.today),
                            ("明天", &mut rules.tomorrow),
                            ("后天及以后", &mut rules.later),
                            ("过去的日期", &mut rules.past),
                            ("卡片栏", &mut rules.pool),
                        ] {
                            ui.label(label);
                            colors_changed |= color_choice(ui, color);
                            ui.end_row();
                        }
                    });
                if ui.button("恢复默认颜色").clicked() {
                    *rules = ColorRules::default();
                    colors_changed = true;
                }
            });
        if colors_changed {
            self.mark_dirty(); // a setting: saved, but not undoable
        }
        if close_clicked {
            self.settings_open = false;
        }
    }

    pub(super) fn set_show_weekends(&mut self, show: bool) {
        self.data.settings.show_weekends = show;
        self.search_weekend = None;
        // Keep the leftmost day in view when the number of columns changes.
        if let Some(date) = self.leftmost_day() {
            self.scroll_to = Some((date, Some(egui::Align::Min)));
        }
        if !show {
            // Never leave a hidden selection that can still be deleted via Del.
            self.set_selection(Vec::new());
        }
        self.mark_dirty();
    }

    fn autostart_section(&mut self, ui: &mut Ui) {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => {
                ui.label(RichText::new(format!("找不到程序路径：{e}")).color(DANGER));
                return;
            }
        };
        let status = self
            .autostart
            .get_or_insert_with(|| autostart::status(autostart::ENTRY, &exe).map_err(|e| e.to_string()))
            .clone();
        let status = match status {
            Ok(s) => s,
            Err(e) => {
                ui.label(RichText::new(format!("读取开机自启设置失败：{e}")).color(DANGER));
                return;
            }
        };

        let mut on = status == Status::On;
        let resp = ui
            .checkbox(&mut on, "开机自动启动")
            .on_hover_text(format!("登录 Windows 后自动打开：\n{}", exe.display()));
        if resp.changed() {
            self.set_autostart(&exe, on);
        }
        match &status {
            Status::DisabledBySystem => {
                ui.label(weak("已在任务管理器「启动应用」中被禁用，勾选会重新启用").small());
            }
            Status::Elsewhere(command) => {
                ui.label(
                    weak(format!("当前开机启动的是另一个位置的程序：\n{command}\n勾选会改为现在这个")).small(),
                );
                if ui.small_button("移除那个启动项").clicked() {
                    self.set_autostart(&exe, false);
                }
            }
            Status::On | Status::Off => {}
        }
    }

    fn set_autostart(&mut self, exe: &Path, on: bool) {
        match autostart::set(autostart::ENTRY, exe, on) {
            Ok(()) => self.set_status(if on { "已开启开机自启" } else { "已关闭开机自启" }),
            Err(e) => self.set_error(format!("设置开机自启失败：{e}")),
        }
        self.autostart = None; // show what is really in the registry now
    }
}
