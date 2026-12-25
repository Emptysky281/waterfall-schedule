//! Top toolbar (undo/redo, week navigation, range, overdue, export, settings,
//! global search) and the status bar at the very bottom.

use std::fs;
use std::path::Path;

use eframe::egui::{self, Align, Button, Frame, Label, Layout, Margin, RichText, Stroke, StrokeKind, Ui};
use egui_extras::DatePickerButton;
use jiff::civil::Date;

use super::{App, weak};
use crate::dates::{self, days, monday_of};
use crate::export;
use crate::storage;
use crate::theme::{ACCENT, DANGER, logo};
use crate::widgets::ViewState;

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut Ui, vs: ViewState<'_>) {
        let today = vs.today;
        let panel = Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(Margin::symmetric(12, 8));
        egui::Panel::top("toolbar").frame(panel).show(ui, |ui| {
            ui.horizontal(|ui| {
                logo(ui);
                ui.label(RichText::new("瀑布日程").size(17.0).strong());
                ui.add_space(6.0);
                ui.separator();

                if ui
                    .add_enabled(self.history.can_undo(), Button::new("撤销").frame_when_inactive(false))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), Button::new("重做").frame_when_inactive(false))
                    .on_hover_text("Ctrl+Y")
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();

                let prev = ui
                    .button("‹ 上一周")
                    .on_hover_text("拖动卡片时停在这里可往前翻");
                let this_week = ui.button("今天");
                let next = ui
                    .button("下一周 ›")
                    .on_hover_text("拖动卡片时停在这里可往后翻");
                self.nav_rects = [prev.rect, next.rect];
                if vs.dragging.is_some()
                    && let Some(p) = vs.pointer
                {
                    for r in self.nav_rects.iter().filter(|r| r.contains(p)) {
                        ui.painter()
                            .rect_stroke(*r, 4, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
                    }
                }
                if prev.clicked() {
                    self.shift_week(-1);
                }
                if this_week.clicked() {
                    self.go_today();
                }
                if next.clicked() {
                    self.shift_week(1);
                }

                ui.separator();
                ui.label("从");
                let prev_start = self.start;
                ui.add(
                    DatePickerButton::new(&mut self.start)
                        .id_salt("start_date")
                        .calendar_week(false),
                );
                if self.start != prev_start {
                    self.data.settings.start = Some(self.start);
                    self.scroll_to = Some((self.start, Some(Align::Min)));
                    self.mark_dirty();
                }
                ui.label("起显示");
                let resp = ui.add(
                    egui::DragValue::new(&mut self.data.settings.num_days)
                        .range(1..=62)
                        .suffix(" 天"),
                );
                if resp.changed() {
                    self.mark_dirty(); // a view setting: saved, but not undoable
                }

                let overdue = self.data.overdue_count(today);
                if overdue > 0 {
                    ui.separator();
                    let text = RichText::new(format!("逾期 {overdue} 张 → 移到今天")).color(DANGER);
                    if ui
                        .add(
                            Button::new(text)
                                .fill(DANGER.gamma_multiply(0.14))
                                .stroke(Stroke::new(1.0, DANGER.gamma_multiply(0.5)))
                                .corner_radius(11),
                        )
                        .on_hover_text("把今天之前所有未完成的卡片移到今天（可撤销）")
                        .clicked()
                    {
                        self.roll_over_overdue();
                    }
                }

                ui.separator();
                ui.menu_button("导出", |ui| self.export_menu(ui, today));
                if ui
                    .add(Button::new("设置").selected(self.settings_open))
                    .on_hover_text("周末显示与统计、开机自启、新卡片的默认颜色")
                    .clicked()
                {
                    self.settings_open = !self.settings_open;
                    self.autostart = None; // re-read: it may have been changed in Task Manager
                }
                self.search_box(ui);
            });
        });
    }

    /// Save status on the left, shortcuts on the right.
    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let bar = Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .inner_margin(Margin::symmetric(12, 0));
        egui::Panel::bottom("status_bar").exact_size(24.0).frame(bar).show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    weak("双击编辑 · 拖卡片右边框跨多天 · 拖空白处框选 · Ctrl+拖动复制 · 选中后 Ctrl+C / Del · 右键更多操作 · Ctrl+F 搜索 · Ctrl+Z 撤销")
                        .small(),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = if self.status.is_empty() {
                        weak("就绪")
                    } else if self.status_error {
                        RichText::new(&self.status).color(DANGER)
                    } else {
                        weak(&self.status)
                    };
                    ui.add(Label::new(text.small()).truncate())
                        .on_hover_text(format!("{}\n数据文件：{}", self.status, self.path.display()));
                });
            });
        });
    }

    fn export_menu(&mut self, ui: &mut Ui, today: Date) {
        let week_start = monday_of(today);
        let week = (week_start, week_start.saturating_add(days(6)));
        let shown = self.visible_range();
        let ctx = ui.ctx().clone();

        let label = format!(
            "复制本周到剪贴板（{} – {}）",
            dates::month_day(week.0),
            dates::month_day(week.1)
        );
        if ui.button(label).clicked() {
            self.copy_markdown(&ctx, week);
            ui.close();
        }
        if ui.button("复制当前显示的日期到剪贴板").clicked() {
            self.copy_markdown(&ctx, shown);
            ui.close();
        }
        if ui.button("把当前显示的日期保存为 .md 文件").clicked() {
            self.save_markdown(shown);
            ui.close();
        }
        ui.separator();
        if ui.button("打开数据文件夹").clicked() {
            if let Some(dir) = self.path.parent() {
                open_in_explorer(dir, false);
            }
            ui.close();
        }
        if !self.data.settings.show_weekends {
            ui.label(weak("导出包含日期范围内隐藏的周末").small());
        }
        ui.label(weak("导出格式为 Markdown，可直接贴进周报").small());
    }

    fn copy_markdown(&mut self, ctx: &egui::Context, (from, to): (Date, Date)) {
        ctx.copy_text(export::markdown(&self.data, from, to));
        self.set_status(format!(
            "已复制 {} – {} 的日程到剪贴板",
            dates::month_day(from),
            dates::month_day(to)
        ));
    }

    fn save_markdown(&mut self, (from, to): (Date, Date)) {
        let dir = self.path.with_file_name("export");
        let file = dir.join(format!("日程_{from}_{to}.md"));
        let result = fs::create_dir_all(&dir)
            .and_then(|()| storage::write_atomic(&file, &export::markdown(&self.data, from, to)));
        match result {
            Ok(()) => {
                self.set_status(format!("已保存 {}", file.display()));
                open_in_explorer(&file, true);
            }
            Err(e) => self.set_error(format!("导出失败：{e}")),
        }
    }
}

/// Open a folder, or (with `select`) the folder containing a file with the file selected.
fn open_in_explorer(path: &Path, select: bool) {
    let mut cmd = std::process::Command::new("explorer");
    if select {
        cmd.arg(format!("/select,{}", path.display()));
    } else {
        cmd.arg(path);
    }
    // Best effort: failing to open a folder is not worth an error message.
    let _ = cmd.spawn();
}
