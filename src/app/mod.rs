//! The application: state, the per-frame `show`, and everything that changes data.
//! The individual panels live in the child modules.

mod days;
mod editor;
mod pool;
mod search;
mod settings;
mod toolbar;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, CursorIcon, Frame, Id, Key, KeyboardShortcut, Margin, Modifiers, Order, Rect, RichText, Stroke, Ui, Vec2};
use jiff::civil::Date;

use crate::dates::{self, days, monday_of};
use crate::history::{EditKind, History};
use crate::model::{Data, Loc, MAX_SPAN, Rgb};
use crate::storage::{self, Loaded};
use crate::theme::ACCENT;
use crate::widgets::{Action, COL_STRIDE, COL_W, DropTarget, ViewState, paint_card};

/// Hovering over 上一周/下一周 this long while dragging turns the page.
const NAV_DWELL_SECS: f64 = 0.6;

/// Right-edge drag resizing a card's multi-day span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResizeState {
    id: u64,
    start: Date,
    orig_span: u16,
}

pub struct App {
    data: Data,
    path: PathBuf,
    save_blocked: bool,
    history: History,
    /// What kind of edit happened this frame (recorded into history at the end of the frame).
    pending_change: Option<EditKind>,

    start: Date,
    /// Tests pin "today"; the app uses the real date.
    today_override: Option<Date>,
    started: bool,

    dragging: Option<u64>,
    /// Right-edge drag resizing a card's span across days.
    resizing: Option<ResizeState>,
    /// Rects of the 上一周 / 下一周 buttons (for paging while dragging).
    nav_rects: [Rect; 2],
    /// Direction and start time (egui input time) of hovering over a week button while dragging.
    nav_dwell: Option<(i64, f64)>,

    /// The card open in the editor (double click). Always also selected.
    editing: Option<u64>,
    /// The highlighted cards (click, Ctrl+click, box selection); right-click
    /// actions, Ctrl+C, Del and dragging act on all of them.
    selection: Vec<u64>,
    /// The cards being dragged (all selected ones if the dragged card was selected).
    drag_group: Vec<u64>,
    /// Box selection in progress: where it started, and the selection before it
    /// (Ctrl+drag adds to that).
    marquee: Option<Marquee>,
    /// Where each card was drawn last frame (for box selection).
    card_rects: Vec<(u64, Rect)>,
    /// Whether the card pool's list overflowed last frame.
    pool_overflows: bool,
    /// Counts selections (incl. opening the editor), to tell whether a click
    /// selected a card this frame.
    selection_changes: u64,
    focus_editor: bool,
    /// Custom color dialog for this date column.
    day_color_dialog: Option<Date>,
    /// "Move to date" dialog: the cards and the chosen date.
    move_dialog: Option<(Vec<u64>, Date)>,
    quick_title: String,
    /// Global search query (toolbar).
    search: String,
    search_popup: bool,
    /// A weekend search result is temporarily visible until the query changes.
    search_weekend: Option<Date>,
    focus_search: bool,
    /// Where the search box and its result popup were last drawn.
    search_anchor: Rect,
    search_popup_rect: Rect,
    settings_open: bool,
    note_open: Option<Date>,
    focus_note: Option<Date>,
    scroll_to: Option<(Date, Option<Align>)>,
    scroll_to_card: Option<u64>,
    /// Card areas of days with more cards than fit (last frame): the wheel scrolls
    /// those vertically instead of moving the dates sideways.
    overflow_zones: Vec<Rect>,
    /// Column rects of the visible date range (last frame), for right-edge resizing.
    day_col_rects: Vec<(Date, Rect)>,
    /// Horizontal scroll state of the date columns (last frame).
    days_scroll_x: f32,
    days_max_scroll_x: f32,

    dirty_since: Option<Instant>,
    last_backup_day: Option<Date>,
    status: String,
    status_error: bool,
    close_blocked_once: bool,
    /// 开机自启 state, read from the registry when the 设置 menu opens (None = re-read).
    autostart: Option<Result<crate::autostart::Status, String>>,
}

impl App {
    pub fn new(path: PathBuf) -> Self {
        let loaded = storage::load(&path);
        Self::with_data(loaded, path)
    }

    pub fn with_data(loaded: Loaded, path: PathBuf) -> Self {
        let mut data = loaded.data;
        data.settings.num_days = data.settings.num_days.clamp(1, 62);
        let (status, status_error) = match loaded.message {
            Some(m) => (m, true),
            None => (String::new(), false),
        };
        let start = data.settings.start.unwrap_or_else(|| monday_of(dates::today()));
        Self {
            history: History::new(&data),
            data,
            path,
            save_blocked: loaded.save_blocked,
            pending_change: None,
            start,
            today_override: None,
            started: false,
            dragging: None,
            resizing: None,
            nav_rects: [Rect::NOTHING; 2],
            nav_dwell: None,
            editing: None,
            selection: Vec::new(),
            drag_group: Vec::new(),
            marquee: None,
            card_rects: Vec::new(),
            pool_overflows: false,
            selection_changes: 0,
            focus_editor: false,
            day_color_dialog: None,
            move_dialog: None,
            quick_title: String::new(),
            search: String::new(),
            search_popup: false,
            search_weekend: None,
            focus_search: false,
            search_anchor: Rect::NOTHING,
            search_popup_rect: Rect::NOTHING,
            settings_open: false,
            note_open: None,
            focus_note: None,
            scroll_to: None,
            scroll_to_card: None,
            overflow_zones: Vec::new(),
            day_col_rects: Vec::new(),
            days_scroll_x: 0.0,
            days_max_scroll_x: 0.0,
            dirty_since: None,
            last_backup_day: None,
            status,
            status_error,
            close_blocked_once: false,
            autostart: None,
        }
    }

    fn today(&self) -> Date {
        self.today_override.unwrap_or_else(dates::today)
    }

    /// Inclusive calendar range, before filtering hidden days.
    fn visible_range(&self) -> (Date, Date) {
        let last = self.start.saturating_add(days(self.data.settings.num_days - 1));
        (self.start, last)
    }

    /// Make sure `date` is in the visible range and scroll its column into view.
    fn reveal(&mut self, date: Date) {
        let (first, last) = self.visible_range();
        if date < first || date > last {
            if let Some(s) = self.data.settings.start {
                let s_last = s.saturating_add(days(self.data.settings.num_days - 1));
                if date >= s && date <= s_last {
                    self.start = s;
                    self.scroll_to = Some((date, Some(Align::Center)));
                    return;
                }
            }
            self.start = if self.data.settings.num_days >= 7 {
                monday_of(date)
            } else {
                date
            };
        }
        self.scroll_to = Some((date, Some(Align::Center)));
    }

    /// Jump to today without throwing away the configured first day when today is
    /// already inside the visible range (or inside the saved start range).
    fn go_today(&mut self) {
        let today = self.today();
        if let Some(s) = self.data.settings.start {
            let s_last = s.saturating_add(days(self.data.settings.num_days - 1));
            if today >= s && today <= s_last {
                self.start = s;
                self.scroll_to = Some((today, Some(Align::Center)));
                return;
            }
        }
        let (first, last) = self.visible_range();
        if today < first || today > last {
            self.start = if self.data.settings.num_days >= 7 {
                monday_of(today)
            } else {
                today
            };
        }
        self.scroll_to = Some((today, Some(Align::Center)));
    }

    fn leftmost_day(&self) -> Option<Date> {
        let idx = (self.days_scroll_x / COL_STRIDE).round() as usize;
        self.day_col_rects.get(idx).map(|&(date, _)| date)
    }

    /// Move one week back (`dir = -1`) or forward (`dir = 1`).
    /// If there is still room to scroll inside the current date range, scrolls
    /// horizontally while keeping `self.start` intact; only shifts `self.start`
    /// once already at the edge of the range.
    fn shift_week(&mut self, dir: i64) {
        const EDGE: f32 = 2.0;
        let can_scroll = if dir > 0 {
            self.days_scroll_x < self.days_max_scroll_x - EDGE
        } else {
            self.days_scroll_x > EDGE
        };
        if can_scroll && let Some(date) = self.leftmost_day() {
            // A week always moves seven calendar days, not seven visible columns.
            self.scroll_to = Some((date.saturating_add(days(7 * dir)), Some(Align::Min)));
            return;
        }
        self.start = self.start.saturating_add(days(7 * dir));
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_error = false;
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_error = true;
    }

    // ----- changes, undo, saving ---------------------------------------------

    /// Data needs saving (but the change is not undoable, e.g. view settings).
    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    /// An undoable edit happened this frame.
    fn changed(&mut self, kind: EditKind) {
        self.pending_change = Some(match self.pending_change {
            None => kind,
            Some(k) if k == kind => k,
            Some(_) => EditKind::Discrete,
        });
        self.mark_dirty();
    }

    fn commit_history(&mut self) {
        if let Some(kind) = self.pending_change.take() {
            self.history.record(&self.data, kind, Instant::now());
        }
    }

    fn undo(&mut self) {
        self.commit_history();
        if self.history.undo(&mut self.data) {
            self.after_undo_redo("已撤销");
        }
    }

    fn redo(&mut self) {
        self.commit_history();
        if self.history.redo(&mut self.data) {
            self.after_undo_redo("已重做");
        }
    }

    fn after_undo_redo(&mut self, msg: &str) {
        self.dragging = None;
        self.resizing = None;
        self.mark_dirty();
        self.set_status(msg);
    }

    fn save(&mut self) -> bool {
        if self.save_blocked {
            self.dirty_since = None;
            return false;
        }
        let today = self.today();
        let mut backup_error = None;
        if self.last_backup_day != Some(today) {
            match storage::daily_backup(&self.path, today) {
                Ok(_) => self.last_backup_day = Some(today),
                Err(e) => backup_error = Some(e),
            }
        }
        self.data.prune();
        match storage::save(&self.path, &self.data) {
            Ok(()) => {
                self.dirty_since = None;
                let now = jiff::ZonedDateTime::now();
                match backup_error {
                    // Still saved, but say that the backup failed.
                    Some(e) => self.set_error(format!("已保存，但每日备份失败：{e}")),
                    None => self.set_status(format!("已保存 {}", now.strftime("%H:%M:%S"))),
                }
                true
            }
            Err(e) => {
                // Retry on the next debounce tick.
                self.dirty_since = Some(Instant::now());
                self.set_error(format!("保存失败：{e}"));
                false
            }
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        const DEBOUNCE: Duration = Duration::from_millis(800);
        let (closing, focused) = ctx.input(|i| (i.viewport().close_requested(), i.focused));
        let Some(since) = self.dirty_since else { return };
        // Save right away when the window loses focus (e.g. it is being minimized:
        // a minimized window gets no frames, so a debounced save would wait until
        // it is shown again).
        if closing || !focused || since.elapsed() >= DEBOUNCE {
            let ok = self.save();
            if closing && !ok && !self.save_blocked && !self.close_blocked_once {
                // Give the user a chance to see the error; a second close goes through.
                self.close_blocked_once = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        } else {
            ctx.request_repaint_after(DEBOUNCE - since.elapsed());
        }
    }

    /// A new card, colored by the default color rules for where it is created.
    fn new_card(&mut self, loc: Loc, title: String) -> u64 {
        let today = self.today();
        self.data.new_card(loc, title, today)
    }

    /// Select (highlight) a card. Selecting another card closes the editor:
    /// editing takes a double click.
    fn select(&mut self, id: u64) {
        self.selection_changes += 1;
        if self.editing.is_some_and(|e| e != id) {
            self.editing = None;
        }
        self.selection = vec![id];
    }

    /// Ctrl+click: add the card to the selection, or take it out.
    fn toggle_select(&mut self, id: u64) {
        self.selection_changes += 1;
        self.editing = None;
        if let Some(i) = self.selection.iter().position(|&s| s == id) {
            self.selection.remove(i);
        } else {
            self.selection.push(id);
        }
    }

    fn set_selection(&mut self, ids: Vec<u64>) {
        if ids.len() != 1 || self.editing != ids.first().copied() {
            self.editing = None;
        }
        self.selection = ids;
    }

    fn open_editor(&mut self, id: u64, focus: bool) {
        self.selection_changes += 1;
        self.editing = Some(id);
        self.selection = vec![id];
        self.focus_editor = focus;
    }

    /// The cards an action on `id` applies to: the whole selection if `id` is
    /// part of it, otherwise just `id`.
    fn targets(&self, id: u64) -> Vec<u64> {
        if self.selection.contains(&id) {
            self.data.in_display_order(&self.selection)
        } else {
            vec![id]
        }
    }

    fn move_cards_to_day(&mut self, ids: &[u64], date: Date) {
        if self.data.move_cards(ids, Loc::Day(date), usize::MAX) {
            self.changed(EditKind::Discrete);
            let what = if ids.len() > 1 { format!("{} 张卡片", ids.len()) } else { String::new() };
            self.set_status(format!("已把{what}移到 {}", dates::month_day_weekday(date)));
        }
    }

    // ----- the frame -----------------------------------------------------------

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let today = self.today();
        if !self.started {
            self.started = true;
            self.scroll_to = Some((today, Some(Align::Center)));
        }
        self.shortcuts(&ctx);
        // Decided before the UI runs: did this frame's click land on the main window
        // (not on a dialog or popup)? Used to close the card editor at the end.
        let main_ui_click = main_ui_clicked(&ctx);
        let selection_changes_before = self.selection_changes;

        let search = self.search.trim().to_lowercase();
        let (pointer, ctrl) = ctx.input(|i| (i.pointer.latest_pos(), i.modifiers.command));
        // Cards deleted elsewhere (undo, …) drop out of the selection.
        self.selection.retain(|&id| self.data.card(id).is_some());
        let selection = self.selection.clone();
        let drag_group = self.drag_group.clone();
        let scroll_zones = self.overflow_zones.clone();
        let card_rects = std::cell::RefCell::new(Vec::new());
        let vs = ViewState {
            today,
            weekend_work: self.data.settings.weekend_work(),
            dragging: self.dragging,
            resizing: self.resizing.map(|r| r.id),
            copy_drag: self.dragging.is_some() && ctrl,
            selection: &selection,
            selection_all_done: selection
                .iter()
                .all(|&id| self.data.card(id).is_some_and(|c| c.done)),
            drag_group: &drag_group,
            scroll_zones: &scroll_zones,
            card_rects: &card_rects,
            pointer,
            note_open: self.note_open,
            // One-shot requests: consumed by this frame.
            focus_note: self.focus_note.take(),
            scroll_to: self.scroll_to.take(),
            scroll_to_card: self.scroll_to_card.take(),
            search: &search,
        };
        let mut actions = Vec::new();
        let mut drop = None;

        // Panels must be added before the central panel; the first bottom panel is lowest.
        self.toolbar(ui, vs);
        self.status_bar(ui);
        self.pool_panel(ui, vs, &mut actions, &mut drop);
        self.days_panel(ui, vs, &mut actions, &mut drop);
        self.card_editor(&ctx);
        self.move_dialog(&ctx);
        self.settings_window(&ctx);
        self.day_color_dialog(&ctx);
        self.search_popup(&ctx, pointer);

        self.card_rects = card_rects.take(); // (`vs` still borrows the cell)
        if !actions.is_empty() {
            self.apply_actions(actions);
        }
        self.handle_drag(&ctx, vs, drop);
        self.handle_resize(&ctx, vs);
        self.marquee_update(&ctx);
        if main_ui_click && self.resizing.is_none() {
            // Clicking anywhere else deselects and closes the editor — unless the
            // click was on a card (then that card got selected / opened instead).
            if self.selection_changes == selection_changes_before {
                self.editing = None;
                self.selection.clear();
            }
            self.day_color_dialog = None;
        }
        self.commit_history();
        // One-shot requests made this frame are handled on the next one.
        if self.scroll_to.is_some() || self.scroll_to_card.is_some() || self.focus_note.is_some() {
            ctx.request_repaint();
        }
        self.autosave(&ctx);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let find = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
        if ctx.input_mut(|i| i.consume_shortcut(&find)) {
            self.focus_search = true;
            ctx.request_repaint();
        }
        // A focused text field gets Ctrl+Z for its own text undo.
        if self.dragging.is_some() || self.resizing.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        let redo_shift = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        let redo_y = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
        let (do_undo, do_redo) = ctx.input_mut(|i| {
            // Check Ctrl+Shift+Z first: Ctrl+Z also matches it.
            let redo = i.consume_shortcut(&redo_shift) || i.consume_shortcut(&redo_y);
            let undo = !redo && i.consume_shortcut(&undo);
            (undo, redo)
        });
        if do_undo {
            self.undo();
            ctx.request_repaint();
        } else if do_redo {
            self.redo();
            ctx.request_repaint();
        }
        // Esc: the editor closes itself; with only a selection, Esc deselects.
        if self.editing.is_none()
            && !self.selection.is_empty()
            && self.marquee.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.selection.clear();
            ctx.request_repaint();
        }
        // Del deletes the selected cards. Not while typing: then Del deletes text
        // (we returned above).
        if let Some(&id) = self.selection.first()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
        {
            self.apply_actions(vec![Action::Delete(id)]);
            ctx.request_repaint();
        }
        // Ctrl+C copies the selected cards. The window layer delivers Ctrl+C as a
        // clipboard `Event::Copy`, not as a key press (a key press is accepted too).
        if !self.selection.is_empty()
            && ctx.input_mut(|i| {
                match i.events.iter().position(|e| matches!(e, egui::Event::Copy)) {
                    Some(pos) => {
                        i.events.remove(pos);
                        true
                    }
                    None => i.consume_key(Modifiers::COMMAND, Key::C),
                }
            })
        {
            let ids = self.data.in_display_order(&self.selection);
            self.copy_selected(&ids);
            ctx.request_repaint();
        }
    }

    /// Ctrl+C: an exact copy right after each card, in the same day or the card
    /// pool. The copies become the selection (and a single copy the edited card,
    /// if the editor is open), so pressing Ctrl+C again makes more.
    fn copy_selected(&mut self, ids: &[u64]) {
        let new_ids = self.data.duplicate_cards(ids);
        let Some(&last) = new_ids.last() else { return };
        self.changed(EditKind::Discrete);
        if self.editing.is_some() && new_ids.len() == 1 {
            self.open_editor(last, false);
        } else {
            self.set_selection(new_ids.clone());
        }
        self.scroll_to_card = Some(last); // in case it lands below a long day's fold
        let msg = if new_ids.len() == 1 {
            let title = self.data.card(last).map_or("", |c| c.display_title()).to_owned();
            format!("已复制一张「{title}」，Ctrl+Z 可撤销")
        } else {
            format!("已复制 {} 张卡片，Ctrl+Z 可撤销", new_ids.len())
        };
        self.set_status(msg);
    }

    fn apply_actions(&mut self, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Select(id) => self.select(id),
                Action::ToggleSelect(id) => self.toggle_select(id),
                Action::Edit(id) => self.open_editor(id, false),
                Action::StartDrag(id) => {
                    self.drag_group = self.targets(id);
                    self.dragging = Some(id);
                }
                Action::StartResize(id) => {
                    if let Some((Loc::Day(start), _)) = self.data.locate(id)
                        && let Some(card) = self.data.card(id)
                    {
                        self.dragging = None;
                        self.drag_group.clear();
                        self.marquee = None;
                        self.resizing = Some(ResizeState {
                            id,
                            start,
                            orig_span: card.span_days(),
                        });
                    }
                }
                Action::ToggleDone(id) => {
                    // A group: all done, unless all already are (then all not done).
                    let ids = self.targets(id);
                    let all_done = ids.iter().all(|&i| self.data.card(i).is_some_and(|c| c.done));
                    for &i in &ids {
                        if let Some(c) = self.data.card_mut(i) {
                            c.done = !all_done;
                        }
                    }
                    self.changed(EditKind::Discrete);
                }
                Action::Duplicate(id) => {
                    if self.selection.contains(&id) && self.selection.len() > 1 {
                        let ids = self.targets(id);
                        self.copy_selected(&ids);
                    } else if let Some(new_id) = self.data.duplicate(id) {
                        if self.editing == Some(id) {
                            self.open_editor(new_id, true);
                        }
                        self.changed(EditKind::Discrete);
                    }
                }
                Action::ToPool(id) => {
                    let ids = self.targets(id);
                    if self.data.move_cards(&ids, Loc::Pool, usize::MAX) {
                        self.changed(EditKind::Discrete);
                    }
                }
                Action::Delete(id) => {
                    let ids = self.targets(id);
                    let title = self.data.card(id).map(|c| c.display_title().to_owned());
                    let n = self.data.delete_cards(&ids);
                    if n > 0 {
                        self.changed(EditKind::Discrete);
                        let msg = match (n, title) {
                            (1, Some(t)) => format!("已删除「{t}」，Ctrl+Z 可撤销"),
                            _ => format!("已删除 {n} 张卡片，Ctrl+Z 可撤销"),
                        };
                        self.set_status(msg);
                    }
                    if self.editing.is_some_and(|e| ids.contains(&e)) {
                        self.editing = None;
                    }
                    self.selection.retain(|s| !ids.contains(s));
                }
                Action::MoveTo(id, date) => {
                    let ids = self.targets(id);
                    self.move_cards_to_day(&ids, date);
                }
                Action::PickDate(id) => {
                    let date = match self.data.locate(id) {
                        Some((Loc::Day(d), _)) => d,
                        _ => self.today(),
                    };
                    self.move_dialog = Some((self.targets(id), date));
                }
                Action::NewIn(loc) => {
                    let id = self.new_card(loc, String::new());
                    self.scroll_to_card = Some(id);
                    self.open_editor(id, true);
                    self.changed(EditKind::Discrete);
                }
                Action::OpenNote(date) => {
                    self.note_open = Some(date);
                    self.focus_note = Some(date);
                }
                Action::CloseNote(date) => {
                    if self.note_open == Some(date) {
                        self.note_open = None;
                    }
                }
                Action::NoteChanged(date) => self.changed(EditKind::Note(date)),
                Action::DayColor(date, color) => self.set_day_color(date, color, EditKind::Discrete),
                Action::PickDayColor(date) => self.day_color_dialog = Some(date),
            }
        }
    }

    fn set_day_color(&mut self, date: Date, color: Option<Rgb>, kind: EditKind) {
        let day = self.data.days.entry(date).or_default();
        if day.color != color {
            day.color = color;
            self.changed(kind);
        }
    }

    fn roll_over_overdue(&mut self) {
        let today = self.today();
        let n = self.data.roll_over_overdue(today);
        if n > 0 {
            self.changed(EditKind::Discrete);
            self.set_status(format!("已把 {n} 张逾期卡片移到今天"));
            self.reveal(today);
        }
    }

    // ----- drag & drop -----------------------------------------------------------

    fn handle_drag(&mut self, ctx: &egui::Context, vs: ViewState<'_>, drop: Option<DropTarget>) {
        let Some(id) = self.dragging else {
            self.nav_dwell = None;
            self.drag_group.clear();
            return;
        };
        let group = if self.drag_group.is_empty() { vec![id] } else { self.drag_group.clone() };

        let (released, down, escape, copy, time) = ctx.input(|i| {
            (
                i.pointer.any_released(),
                i.pointer.any_down(),
                i.key_pressed(Key::Escape),
                i.modifiers.command,
                i.time,
            )
        });
        if escape {
            self.dragging = None;
            self.nav_dwell = None;
            self.drag_group.clear();
            return;
        }
        if released || !down {
            if let Some(t) = drop {
                if copy {
                    let new_ids = self.data.copy_cards(&group, t.loc, t.index);
                    if !new_ids.is_empty() {
                        self.changed(EditKind::Discrete);
                        self.set_status(if new_ids.len() == 1 {
                            "已复制一张".to_owned()
                        } else {
                            format!("已复制 {} 张卡片", new_ids.len())
                        });
                    }
                } else if self.data.move_cards(&group, t.loc, t.index) {
                    self.changed(EditKind::Discrete);
                }
            }
            self.dragging = None;
            self.nav_dwell = None;
            self.drag_group.clear();
            return;
        }

        // Turn the page by hovering over 上一周 / 下一周.
        let dir = vs.pointer.and_then(|p| {
            if self.nav_rects[0].contains(p) {
                Some(-1)
            } else if self.nav_rects[1].contains(p) {
                Some(1)
            } else {
                None
            }
        });
        self.nav_dwell = match (dir, self.nav_dwell) {
            (Some(d), Some((d0, since))) if d == d0 => {
                if time - since >= NAV_DWELL_SECS {
                    self.shift_week(d);
                    Some((d, time))
                } else {
                    Some((d0, since))
                }
            }
            (Some(d), _) => Some((d, time)),
            (None, _) => None,
        };

        // Floating copy of the card that follows the pointer.
        if let (Some(card), Some(p)) = (self.data.card(id), vs.pointer) {
            egui::Area::new(Id::unique("drag_ghost"))
                .order(Order::Tooltip)
                .fixed_pos(p + Vec2::new(12.0, 8.0))
                .interactable(false)
                .show(ctx, |ui| {
                    ui.multiply_opacity(0.9);
                    let rect = paint_card(ui, card, COL_W, false);
                    if group.len() > 1 {
                        // A count badge for a group.
                        let center = rect.left_top() + Vec2::new(2.0, 2.0);
                        ui.painter().circle_filled(center, 11.0, ACCENT);
                        ui.painter().text(
                            center,
                            egui::Align2::CENTER_CENTER,
                            group.len().to_string(),
                            egui::FontId::proportional(12.0),
                            egui::Color32::WHITE,
                        );
                    }
                    if copy {
                        ui.painter().text(
                            rect.right_top() + Vec2::new(-6.0, 4.0),
                            egui::Align2::RIGHT_TOP,
                            "+ 复制",
                            egui::FontId::proportional(12.0),
                            ACCENT,
                        );
                    }
                });
        }
        ctx.set_cursor_icon(match (drop.is_some(), copy, dir.is_some()) {
            (true, true, _) => CursorIcon::Copy,
            (true, false, _) | (false, _, true) => CursorIcon::Grabbing,
            (false, _, false) => CursorIcon::NoDrop,
        });
        ctx.request_repaint();
    }

    /// Right-edge drag resizing a card's multi-day span.
    fn handle_resize(&mut self, ctx: &egui::Context, vs: ViewState<'_>) {
        let Some(rs) = self.resizing else { return };
        let (released, down, escape) = ctx.input(|i| {
            (
                i.pointer.any_released(),
                i.pointer.any_down(),
                i.key_pressed(Key::Escape),
            )
        });
        if escape {
            if let Some(card) = self.data.card_mut(rs.id) {
                card.span = rs.orig_span;
            }
            self.resizing = None;
            return;
        }

        // Use the real date under the pointer: Friday to Monday is four calendar
        // days even when the two columns are adjacent or the start is hidden.
        if let Some(p) = vs.pointer
            && let Some(&(end, _)) = self
                .day_col_rects
                .iter()
                .find(|(_, rect)| p.x < rect.right())
                .or_else(|| self.day_col_rects.last())
            && let Some(card) = self.data.card_mut(rs.id)
        {
            let span = dates::days_between(rs.start, end) + 1;
            card.span = span.clamp(1, i64::from(MAX_SPAN)) as u16;
        }

        if released || !down {
            if let Some(card) = self.data.card(rs.id)
                && card.span_days() != rs.orig_span
            {
                let title = card.display_title();
                if !card.is_multi_day() {
                    self.set_status(format!("已将「{title}」调整为单日任务，Ctrl+Z 可撤销"));
                } else {
                    let end = card.end_date(rs.start);
                    let duration = card.duration_text(rs.start, vs.weekend_work);
                    self.set_status(format!(
                        "已将「{title}」调整为 {}–{}（{duration}），Ctrl+Z 可撤销",
                        dates::month_day(rs.start),
                        dates::month_day(end),
                    ));
                }
                self.changed(EditKind::Discrete);
            }
            self.resizing = None;
            return;
        }

        // Live floating badge showing the target date range while dragging.
        if let (Some(card), Some(p)) = (self.data.card(rs.id), vs.pointer) {
            let span = card.span_days();
            let end = card.end_date(rs.start);
            let label = if span == 1 {
                format!("{} · 1天", dates::month_day(rs.start))
            } else {
                format!(
                    "{} – {} · {}",
                    dates::month_day(rs.start),
                    dates::month_day(end),
                    card.duration_text(rs.start, vs.weekend_work)
                )
            };
            egui::Area::new(Id::unique("resize_tip"))
                .order(Order::Tooltip)
                .fixed_pos(p + Vec2::new(14.0, -28.0))
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(ui.visuals().window_fill)
                        .stroke(Stroke::new(1.0, ACCENT))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(label).small().strong());
                        });
                });
        }
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// A box selection being drawn.
#[derive(Clone, Debug)]
struct Marquee {
    origin: egui::Pos2,
    /// The selection when it started; with Ctrl the box adds to it.
    base: Vec<u64>,
    additive: bool,
}

impl App {
    /// Start / stop a box selection from a drag on the background of a panel.
    fn marquee_input(&mut self, background: &egui::Response) {
        if background.drag_started() && self.dragging.is_none() && self.resizing.is_none() {
            let (origin, additive) = background
                .ctx
                .input(|i| (i.pointer.press_origin(), i.modifiers.command));
            if let Some(origin) = origin {
                self.editing = None;
                self.marquee = Some(Marquee {
                    origin,
                    base: if additive { self.selection.clone() } else { Vec::new() },
                    additive,
                });
            }
        }
    }

    /// Update the selection from the box, draw it, and end it when released.
    fn marquee_update(&mut self, ctx: &egui::Context) {
        let Some(m) = self.marquee.clone() else { return };
        let (pointer, down, escape) =
            ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_pressed(Key::Escape)));
        if escape {
            self.selection = m.base;
            self.marquee = None;
            return;
        }
        let Some(p) = pointer else { return };
        let rect = Rect::from_two_pos(m.origin, p);
        let mut selection = m.base.clone();
        for &(id, r) in &self.card_rects {
            if r.intersects(rect) && !selection.contains(&id) {
                selection.push(id);
            }
        }
        self.selection = self.data.in_display_order(&selection);
        if !down {
            self.marquee = None;
            self.selection_changes += 1; // not a "click on empty space"
            let n = self.selection.len();
            if n > 1 || (m.additive && n > 0) {
                self.set_status(format!("已选中 {n} 张卡片 · 右键、拖动、Ctrl+C、Del 对它们一起生效"));
            }
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("marquee")));
        painter.rect_filled(rect, 2, ACCENT.gamma_multiply(0.12));
        painter.rect_stroke(rect, 2, egui::Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
        ctx.request_repaint();
    }
}

/// Was there a primary click this frame on the main window itself — not on a
/// window (card editor, dialogs) or a popup (menus, color picker, search results)?
fn main_ui_clicked(ctx: &egui::Context) -> bool {
    let pos = ctx.input(|i| {
        if i.pointer.primary_clicked() {
            i.pointer.interact_pos()
        } else {
            None
        }
    });
    // The main window's panels are not areas: no layer is found there.
    pos.is_some_and(|p| ctx.layer_id_at(p).is_none_or(|l| l.order == Order::Background))
}

/// Small "(N)" style helper used by several panels.
fn weak(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).weak()
}
