// Release builds have no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! 瀑布日程 —— 轻量日程卡片工具
//!
//! 上半部分：横向排列的日期列，每列显示分配到当天的卡片和备注。
//! 下半部分：卡片栏，存放尚未分配的卡片；把卡片拖到日期列即可分配。
//!
//! Modules:
//! - `model`   data (cards, days) and the operations on it
//! - `storage` load/save the JSON file, daily backups
//! - `history` undo/redo
//! - `export`  Markdown export
//! - `autostart` 开机自启 (Windows Run key)
//! - `single_instance` one window per data file
//! - `window_fix` closing works while minimized
//! - `app`     the UI (toolbar, date columns, card pool, editor)

mod app;
mod autostart;
mod dates;
mod export;
mod history;
mod model;
mod single_instance;
mod storage;
mod theme;
mod widgets;
mod window_fix;

use std::fs;
use std::path::Path;

use eframe::egui::{
    self, FontData, FontFamily, FontId, FontInsert, FontPriority, InsertFontFamily, TextStyle, Vec2,
};

fn main() -> eframe::Result {
    let data_path = storage::data_path();

    // One window per data file: two would overwrite each other's saves.
    let mut guard = match single_instance::start(&data_path) {
        single_instance::Instance::First(guard) => guard,
        single_instance::Instance::AlreadyRunning => {
            single_instance::activate_existing(&data_path);
            return Ok(());
        }
    };
    let listener = guard.take_listener();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("瀑布日程")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([720.0, 480.0]),
        // Window size/position and panel sizes, kept next to the data file.
        persistence_path: Some(data_path.with_file_name("window_state.ron")),
        ..Default::default()
    };
    let result = eframe::run_native(
        "瀑布日程",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            setup_style(&cc.egui_ctx);
            let hwnd = native_window(cc);
            if let Some(hwnd) = hwnd {
                window_fix::install_close_fix(hwnd);
            }
            if let Some(listener) = listener {
                // A second launch brings this window to the front.
                let ctx = cc.egui_ctx.clone();
                listener.spawn(move || {
                    if let Some(hwnd) = hwnd {
                        single_instance::bring_to_front(hwnd);
                    }
                    ctx.request_repaint();
                });
            }
            Ok(Box::new(app::App::new(data_path)))
        }),
    );
    drop(guard); // held until the window is closed
    result
}

/// The Win32 window handle, if there is one.
fn native_window(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Use Microsoft YaHei (or another CJK system font) as the primary UI font.
fn setup_fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let fonts_dir = Path::new(&windir).join("Fonts");
    for name in ["msyh.ttc", "msyh.ttf", "Deng.ttf", "simhei.ttf", "simsun.ttc"] {
        if let Ok(bytes) = fs::read(fonts_dir.join(name)) {
            ctx.add_font(FontInsert::new(
                "cjk",
                FontData::from_owned(bytes),
                vec![
                    InsertFontFamily {
                        family: FontFamily::Proportional,
                        priority: FontPriority::Highest,
                    },
                    InsertFontFamily {
                        family: FontFamily::Monospace,
                        priority: FontPriority::Lowest,
                    },
                ],
            ));
            return;
        }
    }
    // Otherwise egui's system-font fallback will try to find CJK glyphs on its own.
}

fn setup_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(19.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    });
    theme::apply(ctx);
}
