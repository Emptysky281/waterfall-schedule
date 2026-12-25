//! End-to-end UI tests: real pointer/keyboard events through egui, no window needed.

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Role, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::Date;

use super::App;
use crate::model::{BLUE, BROWN, Data, GRAY, Loc, PURPLE, YELLOW};
use crate::storage::Loaded;
use crate::widgets::COL_W;

fn date(s: &str) -> Date {
    s.parse().unwrap()
}

/// Pool: 咖啡(1) 体检(2); 12-02 (= "today"): 周会(3) 健身(4).
/// Shows 14 days from 11-30 (wider than the 1700 px window, so it can scroll).
fn harness() -> Harness<'static, App> {
    build(|_| {}, |_| {})
}

fn harness_with(customize: impl FnOnce(&mut Data)) -> Harness<'static, App> {
    build(customize, |_| {})
}

fn build(customize: impl FnOnce(&mut Data), customize_app: impl FnOnce(&mut App)) -> Harness<'static, App> {
    build_with_frame_time(customize, customize_app, None)
}

fn build_with_frame_time(
    customize: impl FnOnce(&mut Data),
    customize_app: impl FnOnce(&mut App),
    frame_time: Option<f32>,
) -> Harness<'static, App> {
    let mut data = Data::default();
    data.add_card(Loc::Pool, "咖啡".into());
    data.add_card(Loc::Pool, "体检".into());
    data.add_card(Loc::Day(date("2026-12-02")), "周会".into());
    data.add_card(Loc::Day(date("2026-12-02")), "健身".into());
    customize(&mut data);
    let loaded = Loaded {
        data,
        message: None,
        save_blocked: true, // never touch the disk in tests
    };
    let mut app = App::with_data(loaded, std::env::temp_dir().join("wf_unused.json"));
    app.start = date("2026-11-30");
    app.today_override = Some(date("2026-12-02"));
    app.data.settings.num_days = 14;
    customize_app(&mut app);
    let mut builder = Harness::builder().with_size(Vec2::new(1700.0, 900.0));
    if let Some(dt) = frame_time {
        builder = builder.with_step_dt(dt);
    }
    let mut h = builder
        // The date-picker icon comes from a system emoji font, which the
        // headless context doesn't have; draw a box instead of panicking.
        .allow_missing_glyphs()
        .with_context_setup(|ctx| {
            crate::setup_fonts(ctx);
            crate::setup_style(ctx);
        })
        .build_ui_state(|ui, app: &mut App| app.show(ui), app);
    h.run_ok();
    h
}

fn center_of(h: &Harness<'_, App>, label: &str) -> Pos2 {
    h.get_by_label(label).rect().center()
}

/// Somewhere neutral to click (the pool's heading).
fn elsewhere(h: &Harness<'_, App>) -> Pos2 {
    center_of(h, "卡片栏")
}

/// A point inside the column of `day_label` (e.g. "12月3日"), below its header.
fn in_column(h: &Harness<'_, App>, day_label: &str) -> Pos2 {
    center_of(h, day_label) + Vec2::new(0.0, 150.0)
}

fn steps(h: &mut Harness<'_, App>, n: usize) {
    for _ in 0..n {
        h.step();
    }
}

/// Press at `from`, move in steps to `to`. Returns without releasing.
fn drag_to(h: &mut Harness<'_, App>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for i in 1..=12 {
        h.hover_at(from.lerp(to, i as f32 / 12.0));
        h.step();
    }
}

/// Release the button at `at`, with `modifiers` held down (e.g. Ctrl) since the frame before.
fn release(h: &mut Harness<'_, App>, at: Pos2, modifiers: Modifiers) {
    if modifiers != Modifiers::NONE {
        h.event(Event::ModifiersChanged(modifiers));
        h.step();
    }
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    steps(h, 2);
    if modifiers != Modifiers::NONE {
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.step();
    }
}

fn drag_and_drop(h: &mut Harness<'_, App>, from: Pos2, to: Pos2) {
    drag_to(h, from, to);
    release(h, to, Modifiers::NONE);
}

/// Press and release at a position (a plain left click).
fn click_at(h: &mut Harness<'_, App>, pos: Pos2) {
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    steps(h, 2);
}

fn ctrl(h: &mut Harness<'_, App>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    steps(h, 2);
}

fn ids_on(h: &Harness<'_, App>, d: &str) -> Vec<u64> {
    h.state().data.list(Loc::Day(date(d))).iter().map(|c| c.id).collect()
}

fn pool_ids(h: &Harness<'_, App>) -> Vec<u64> {
    h.state().data.pool.iter().map(|c| c.id).collect()
}

fn note_editors(h: &Harness<'_, App>) -> usize {
    h.query_all_by_role(Role::MultilineTextInput).count()
}

/// The 备注 button in the header of the column titled `day_label`.
fn note_button(h: &Harness<'_, App>, day_label: &str) -> Rect {
    let day = h.get_by_label(day_label).rect();
    h.get_all_by_role_and_label(Role::Button, "备注")
        .map(|n| n.rect())
        .find(|r| {
            r.left() > day.left()
                && r.right() <= day.left() + COL_W + 0.5
                && (r.center().y - day.center().y).abs() < 15.0
        })
        .expect("备注 button in this column's header")
}

fn wheel_down(h: &mut Harness<'_, App>, at: Pos2) {
    h.hover_at(at);
    h.step();
    h.event(Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, -3.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    steps(h, 40);
}

// ----- drag & drop ---------------------------------------------------------------

#[test]
fn drag_pool_card_onto_date() {
    let mut h = harness();
    let (from, to) = (center_of(&h, "咖啡"), in_column(&h, "12月3日"));
    drag_to(&mut h, from, to);
    assert_eq!(h.state().dragging, Some(1), "drag should have started");
    release(&mut h, to, Modifiers::NONE);
    assert_eq!(h.state().dragging, None);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1]);
    assert_eq!(pool_ids(&h), vec![2]);
    // Moving a card from the pool onto a date keeps its color (no rule applied).
    assert_eq!(h.state().data.card(1).unwrap().color, GRAY);
}

#[test]
fn drag_reorders_within_a_date() {
    let mut h = harness();
    let from = center_of(&h, "健身");
    let to = h.get_by_label("周会").rect().left_top() + Vec2::new(40.0, 2.0);
    drag_and_drop(&mut h, from, to);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![4, 3]);
}

#[test]
fn drag_date_card_back_to_pool() {
    let mut h = harness();
    let from = center_of(&h, "周会");
    // Left half of 咖啡 -> goes before it.
    let to = h.get_by_label("咖啡").rect().left_center() + Vec2::new(4.0, 0.0);
    drag_and_drop(&mut h, from, to);
    assert_eq!(pool_ids(&h), vec![3, 1, 2]);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![4]);
}

#[test]
fn escape_cancels_drag() {
    let mut h = harness();
    let (from, to) = (center_of(&h, "咖啡"), in_column(&h, "12月4日"));
    drag_to(&mut h, from, to);
    h.key_press(Key::Escape);
    h.step();
    release(&mut h, to, Modifiers::NONE);
    assert!(ids_on(&h, "2026-12-04").is_empty());
    assert_eq!(pool_ids(&h), vec![1, 2]);
}

#[test]
fn ctrl_drag_copies() {
    let mut h = harness();
    let (from, to) = (center_of(&h, "咖啡"), in_column(&h, "12月3日"));
    drag_to(&mut h, from, to);
    release(&mut h, to, Modifiers::COMMAND);
    assert_eq!(pool_ids(&h), vec![1, 2], "original stays in the pool");
    assert_eq!(ids_on(&h, "2026-12-03"), vec![5]);
    assert_eq!(h.state().data.card(5).unwrap().title, "咖啡");
}

#[test]
fn hovering_next_week_while_dragging_turns_the_page() {
    let mut h = harness();
    let from = center_of(&h, "咖啡");
    let next = center_of(&h, "下一周 ›");
    drag_to(&mut h, from, next);
    steps(&mut h, 3); // 0.75 s of hovering (step = 0.25 s)
    // First dwell scrolls within the 14-day range while keeping start intact.
    assert_eq!(h.state().start, date("2026-11-30"), "configured start date stays fixed");
    // Move off the button while the horizontal scroll settles so a second dwell doesn't fire.
    let off = next + Vec2::new(0.0, 50.0);
    h.hover_at(off);
    steps(&mut h, 4);
    assert!(h.state().days_scroll_x > 100.0, "scrolled right into next week");
    // Now drop it on a day of the scrolled-in week.
    let to = in_column(&h, "12月9日");
    for i in 1..=6 {
        h.hover_at(off.lerp(to, i as f32 / 6.0));
        h.step();
    }
    release(&mut h, to, Modifiers::NONE);
    assert_eq!(h.state().start, date("2026-11-30"), "start date still preserved");
    assert_eq!(ids_on(&h, "2026-12-09"), vec![1]);
}

// ----- editor, context menu ---------------------------------------------------------

/// Double-click a card (by its title): two clicks in two frames, 0.1 s apart.
/// (A plain test step advances the clock by more than egui's 0.3 s double-click
/// window, so the frame time is set explicitly. egui also only counts one click per
/// frame, so the clicks can't share a frame.) Then let the editor window finish its
/// sizing pass.
fn double_click(h: &mut Harness<'_, App>, title: &str) {
    let pos = center_of(h, title);
    h.hover_at(pos);
    h.step();
    for _ in 0..2 {
        let now = h.ctx.input(|i| i.time);
        h.input_mut().time = Some(now + 0.1);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    // `RawInput` keeps an explicit time for later frames: move past the double-click
    // window (so the next click is a fresh single click), then let the clock run again.
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 1.0);
    h.step();
    h.input_mut().time = None;
    steps(h, 3);
}

/// Open a card in the editor (double click).
fn open_card(h: &mut Harness<'_, App>, title: &str) {
    double_click(h, title);
    assert!(h.state().editing.is_some(), "editor opened for {title}");
}

#[test]
fn single_click_selects_and_double_click_opens_the_editor() {
    let mut h = harness();
    h.get_by_label("体检").click();
    steps(&mut h, 3);
    assert_eq!(h.state().selection, vec![2], "single click highlights the card");
    assert_eq!(h.state().editing, None, "…but does not open the editor");
    assert!(h.query_by_label("已完成").is_none());

    double_click(&mut h, "体检");
    assert_eq!(h.state().editing, Some(2));
    assert_eq!(h.state().selection, vec![2]);
    h.get_by_label("已完成").click();
    h.step();
    assert!(h.state().data.card(2).unwrap().done);
}

#[test]
fn menu_edit_still_opens_the_editor() {
    let mut h = harness();
    h.get_by_label("咖啡").click_secondary();
    steps(&mut h, 2);
    h.get_by_label("编辑").click();
    steps(&mut h, 2);
    assert_eq!(h.state().editing, Some(1));
}

#[test]
fn escape_closes_the_editor_then_deselects() {
    let mut h = harness();
    open_card(&mut h, "体检");
    h.key_press(Key::Escape);
    steps(&mut h, 2);
    assert_eq!(h.state().editing, None, "first Esc closes the editor");
    assert_eq!(h.state().selection, vec![2], "…the card stays highlighted");
    h.key_press(Key::Escape);
    steps(&mut h, 2);
    assert_eq!(h.state().selection, Vec::<u64>::new(), "second Esc deselects");
}

#[test]
fn context_menu_moves_card_to_tomorrow() {
    let mut h = harness();
    h.get_by_label("咖啡").click_secondary();
    steps(&mut h, 2);
    h.get_by_label("移动到").hover();
    steps(&mut h, 3);
    h.get_by_label_contains("明天").click();
    steps(&mut h, 2);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1]);
}

#[test]
fn pick_date_dialog_moves_card() {
    let mut h = harness();
    h.state_mut().apply_actions(vec![crate::widgets::Action::PickDate(1)]);
    steps(&mut h, 2);
    assert_eq!(h.state().move_dialog, Some((vec![1], date("2026-12-02"))));
    // (The calendar popup itself is egui_extras'; set the chosen date directly.)
    h.state_mut().move_dialog = Some((vec![1], date("2027-01-05")));
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "移动").click();
    steps(&mut h, 2);
    assert_eq!(h.state().move_dialog, None);
    assert_eq!(ids_on(&h, "2027-01-05"), vec![1]);
}

// ----- undo / redo ----------------------------------------------------------------

#[test]
fn undo_and_redo_a_drag() {
    let mut h = harness();
    let (from, to) = (center_of(&h, "咖啡"), in_column(&h, "12月3日"));
    drag_and_drop(&mut h, from, to);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1]);

    ctrl(&mut h, Key::Z);
    assert_eq!(pool_ids(&h), vec![1, 2]);
    assert!(ids_on(&h, "2026-12-03").is_empty());

    ctrl(&mut h, Key::Y);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1]);
}

#[test]
fn undo_restores_a_deleted_card() {
    let mut h = harness();
    h.state_mut().apply_actions(vec![crate::widgets::Action::Delete(3)]);
    h.step();
    assert!(h.state().data.card(3).is_none());
    h.get_by_role_and_label(Role::Button, "撤销").click();
    steps(&mut h, 2);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4]);
}

#[test]
fn typing_a_note_is_one_undo_step() {
    let mut h = harness();
    let button = note_button(&h, "12月3日");
    click_at(&mut h, button.center());
    for s in ["开", "会"] {
        h.event(Event::Text(s.into()));
        steps(&mut h, 1);
    }
    assert_eq!(h.state().data.days[&date("2026-12-03")].note, "开会");
    let away = elsewhere(&h);
    click_at(&mut h, away); // unfocus: Ctrl+Z inside a text field is the field's own undo
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.list(Loc::Day(date("2026-12-03"))).len(), 0);
    assert!(h.state().data.days.get(&date("2026-12-03")).is_none_or(|d| d.note.is_empty()));
    assert!(!h.state().history.can_undo());
}

// ----- notes ----------------------------------------------------------------------

#[test]
fn existing_note_is_shown_and_empty_ones_are_not() {
    let h = harness_with(|d| {
        d.days.entry(date("2026-12-01")).or_default().note = "交周报".into();
    });
    assert_eq!(note_editors(&h), 1, "only the day with a note has a note box");
    assert!(h.query_all_by_value("交周报").next().is_some());
}

#[test]
fn note_button_opens_focused_editor() {
    let mut h = harness();
    assert_eq!(note_editors(&h), 0);
    let button = note_button(&h, "12月3日");
    click_at(&mut h, button.center());
    assert_eq!(note_editors(&h), 1);
    h.event(Event::Text("开会".into()));
    h.step();
    assert_eq!(h.state().data.days[&date("2026-12-03")].note, "开会");
    let away = elsewhere(&h);
    click_at(&mut h, away);
    assert_eq!(note_editors(&h), 1, "non-empty note stays visible");
}

#[test]
fn empty_note_hides_again_when_unfocused() {
    let mut h = harness();
    let button = note_button(&h, "12月4日");
    click_at(&mut h, button.center());
    assert_eq!(note_editors(&h), 1);
    let away = elsewhere(&h);
    click_at(&mut h, away);
    assert_eq!(note_editors(&h), 0);
    assert_eq!(h.state().note_open, None);
}

#[test]
fn note_box_height_follows_text() {
    let mut h = harness_with(|d| {
        d.days.entry(date("2026-12-01")).or_default().note = "短".into();
        d.days.entry(date("2026-12-03")).or_default().note = "1\n2\n3\n4\n5\n6\n7".into();
    });
    steps(&mut h, 3); // heights settle after a frame
    let mut heights: Vec<f32> = h
        .query_all_by_role(Role::MultilineTextInput)
        .map(|n| n.rect().height())
        .collect();
    heights.sort_by(f32::total_cmp);
    assert_eq!(heights.len(), 2);
    assert!(heights[0] < 30.0, "one-line note is one line tall: {heights:?}");
    assert!(heights[1] > heights[0] * 2.0, "long note is taller: {heights:?}");
}

// ----- overdue, search, export, navigation -------------------------------------------------

#[test]
fn overdue_cards_roll_over_to_today() {
    let mut h = harness_with(|d| {
        let done = d.add_card(Loc::Day(date("2026-11-30")), "已做完".into());
        d.card_mut(done).unwrap().done = true;
        d.add_card(Loc::Day(date("2026-12-01")), "没做完".into()); // id 6
    });
    h.get_by_label_contains("逾期 1 张").click();
    steps(&mut h, 2);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4, 6]);
    assert!(ids_on(&h, "2026-12-01").is_empty());
    assert_eq!(ids_on(&h, "2026-11-30"), vec![5], "done card stays");
    assert!(
        h.query_by_role_and_label(Role::Button, "逾期 1 张 → 移到今天").is_none(),
        "button gone"
    );
    assert!(h.state().status.contains("1 张逾期"));
}

#[test]
fn export_copies_markdown() {
    let mut h = harness();
    h.get_by_label("导出").click();
    steps(&mut h, 2);
    h.get_by_label_contains("复制本周").click();
    steps(&mut h, 2);
    assert!(h.state().status.contains("已复制"), "{}", h.state().status);
}

#[test]
fn scrolls_to_today_on_open() {
    // Today is the 13th column: off-screen unless the view scrolls to it.
    let h = build(|_| {}, |app| app.today_override = Some(date("2026-12-12")));
    let r = h.get_by_label("12月12日").rect();
    assert!(r.left() >= 0.0 && r.right() <= 1700.0, "today visible: {r:?}");
}

#[test]
fn wheel_scrolls_dates_sideways() {
    let mut h = harness();
    let before = h.get_by_label("12月5日").rect().left();
    let at = in_column(&h, "12月3日");
    wheel_down(&mut h, at);
    let after = h.get_by_label("12月5日").rect().left();
    assert!(after < before - 100.0, "dates should move left: {before} -> {after}");
}

#[test]
fn wheel_over_card_pool_is_untouched() {
    let mut h = harness();
    let before = h.get_by_label("12月5日").rect().left();
    let at = center_of(&h, "咖啡");
    wheel_down(&mut h, at);
    assert_eq!(h.get_by_label("12月5日").rect().left(), before);
}

#[test]
fn header_fits_in_column() {
    // Worst case: today's column, two-digit day, two-digit counts.
    // Header = 12月12日 今天 | 12/12 [备注] [+].
    let mut h = harness_with(|d| {
        for i in 0..12 {
            let id = d.add_card(Loc::Day(date("2026-12-12")), format!("任务{i}"));
            d.card_mut(id).unwrap().done = true;
        }
    });
    h.state_mut().start = date("2026-12-08");
    h.state_mut().today_override = Some(date("2026-12-12"));
    h.run_ok();

    let day = h.get_by_label("12月12日").rect();
    let in_header = |r: &Rect| r.left() > day.left() && (r.center().y - day.center().y).abs() < 15.0;
    // (The toolbar also has a 今天 button; take the tag inside the column header.)
    let today_tag = h
        .get_all_by_role_and_label(Role::Label, "今天")
        .map(|n| n.rect())
        .find(in_header)
        .expect("今天 tag in the header");
    let count = h.get_by_label("12/12").rect();
    let note = note_button(&h, "12月12日");
    let plus = h
        .get_all_by_role_and_label(Role::Button, "+")
        .map(|n| n.rect())
        .find(|r| in_header(r) && r.left() >= note.left())
        .expect("+ button next to 备注");
    let all = format!("day={day:?} 今天={today_tag:?} count={count:?} 备注={note:?} +={plus:?}");
    assert!(today_tag.right() <= count.left(), "今天 overlaps the count: {all}");
    assert!(count.right() <= note.left(), "count overlaps 备注: {all}");
    assert!(note.right() <= plus.left(), "备注 overlaps +: {all}");
    assert!(plus.right() <= day.left() + COL_W + 0.5, "+ sticks out of the column: {all}");
}

// ----- colors ---------------------------------------------------------------------

/// The + button in the header of the column titled `day_label`.
fn plus_button(h: &Harness<'_, App>, day_label: &str) -> Rect {
    let day = h.get_by_label(day_label).rect();
    h.get_all_by_role_and_label(Role::Button, "+")
        .map(|n| n.rect())
        .find(|r| {
            r.left() > day.left()
                && r.right() <= day.left() + COL_W + 0.5
                && (r.center().y - day.center().y).abs() < 15.0
        })
        .expect("+ button in this column's header")
}

/// Click a column's + and return the new card's color (closes the editor again).
fn new_card_color_on(h: &mut Harness<'_, App>, day_label: &str) -> crate::model::Rgb {
    let plus = plus_button(h, day_label);
    click_at(h, plus.center());
    let id = h.state().editing.expect("editor opened for the new card");
    let color = h.state().data.card(id).unwrap().color;
    h.state_mut().editing = None;
    steps(h, 2);
    color
}

#[test]
fn new_cards_follow_the_color_rules() {
    let mut h = harness(); // today = 12-02
    assert_eq!(new_card_color_on(&mut h, "12月2日"), YELLOW, "today");
    assert_eq!(new_card_color_on(&mut h, "12月3日"), BROWN, "tomorrow");
    assert_eq!(new_card_color_on(&mut h, "12月4日"), BLUE, "day after tomorrow");
    assert_eq!(new_card_color_on(&mut h, "12月5日"), BLUE, "later");
    assert_eq!(new_card_color_on(&mut h, "12月1日"), GRAY, "past");

    let new = center_of(&h, "+ 新建卡片");
    click_at(&mut h, new);
    let id = h.state().editing.unwrap();
    assert_eq!(h.state().data.locate(id).unwrap().0, Loc::Pool);
    assert_eq!(h.state().data.card(id).unwrap().color, PURPLE, "card pool");
}

#[test]
fn editor_color_change_is_one_undo_step() {
    let mut h = harness();
    open_card(&mut h, "体检");
    h.get_by_role_and_label(Role::Button, "棕").click();
    steps(&mut h, 2);
    assert_eq!(h.state().data.card(2).unwrap().color, BROWN);
    h.get_by_role_and_label(Role::Button, "黄").click();
    steps(&mut h, 2);
    assert_eq!(h.state().data.card(2).unwrap().color, YELLOW);
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(2).unwrap().color, GRAY, "quick color changes undo together");
}

#[test]
fn settings_window_changes_the_rules() {
    // Opening the window reads the autostart registry entry, but the test never
    // clicks that checkbox, so the real startup entries are not touched (writing is
    // tested on a scratch key in `autostart::tests`).
    let mut h = harness();
    h.get_by_label("设置").click();
    steps(&mut h, 3);
    assert!(h.query_by_label("开机自动启动").is_some());
    assert!(h.state().autostart.as_ref().is_some_and(|s| s.is_ok()));

    let row = h.get_by_label("明天").rect();
    let blue = h
        .get_all_by_role_and_label(Role::Button, "蓝")
        .map(|n| n.rect())
        .find(|r| (r.center().y - row.center().y).abs() < 12.0)
        .expect("蓝 swatch in the 明天 row");
    click_at(&mut h, blue.center());
    assert_eq!(h.state().data.settings.colors.tomorrow, BLUE);
    assert!(h.state().dirty_since.is_some() || h.state().save_blocked);

    h.state_mut().settings_open = false;
    steps(&mut h, 2);
    assert_eq!(new_card_color_on(&mut h, "12月3日"), BLUE);
}

// ----- card pool collapse ---------------------------------------------------------

#[test]
fn pool_collapses_and_still_accepts_drops() {
    let mut h = harness();
    h.get_by_label("▼ 收起").click();
    steps(&mut h, 2);
    assert!(h.state().data.settings.pool_collapsed);
    assert!(h.query_by_label("咖啡").is_none(), "pool cards hidden");

    // Drag a date card onto the collapsed bar: it goes back to the pool.
    let from = center_of(&h, "周会");
    let to = h.get_by_label_contains("卡片栏里有").rect().center();
    drag_and_drop(&mut h, from, to);
    assert_eq!(pool_ids(&h), vec![1, 2, 3]);

    h.get_by_label("▲ 展开卡片栏").click();
    steps(&mut h, 2);
    assert!(!h.state().data.settings.pool_collapsed);
    assert!(h.query_by_label("咖啡").is_some());
}

// ----- global search --------------------------------------------------------------

/// Ctrl+F, then type into the search box.
fn search_for(h: &mut Harness<'_, App>, text: &str) {
    ctrl(h, Key::F);
    h.event(Event::Text(text.into()));
    steps(h, 2);
    assert_eq!(h.state().search, text);
}

#[test]
fn search_finds_notes_and_jumps_to_them() {
    let mut h = harness_with(|d| {
        d.days.entry(date("2026-12-20")).or_default().note = "交周报\n带电脑".into();
    });
    search_for(&mut h, "周报");
    assert!(h.state().search_popup);
    h.get_by_label_contains("交周报").click();
    steps(&mut h, 3);
    assert!(!h.state().search_popup, "popup closes after a jump");
    assert_eq!(h.state().start, date("2026-12-14"), "the note's week is shown");
    assert_eq!(h.state().note_open, Some(date("2026-12-20")));
    assert_eq!(h.state().search, "周报", "query stays, so matches stay highlighted");
}

#[test]
fn search_finds_cards_far_away_and_opens_them() {
    let mut h = harness_with(|d| {
        d.add_card(Loc::Day(date("2026-12-20")), "年会彩排".into()); // id 5, not visible
    });
    search_for(&mut h, "年会");
    h.get_by_label_contains("年会彩排").click();
    steps(&mut h, 3);
    assert_eq!(h.state().start, date("2026-12-14"));
    assert_eq!(h.state().editing, Some(5));
}

#[test]
fn search_by_date_lists_that_day() {
    let mut h = harness();
    search_for(&mut h, "12月2日");
    // One result row per card on that day: "周会 12月2日 周三", "健身 12月2日 周三".
    assert_eq!(h.query_all_by_label_contains("12月2日 周三").count(), 2);
}

#[test]
fn enter_opens_the_first_result_even_with_the_pool_collapsed() {
    let mut h = build(|_| {}, |app| app.data.settings.pool_collapsed = true);
    search_for(&mut h, "体检");
    h.key_press(Key::Enter);
    steps(&mut h, 2);
    assert_eq!(h.state().editing, Some(2));
    assert!(!h.state().data.settings.pool_collapsed, "pool opened to show the card");
}

#[test]
fn escape_clears_and_click_outside_closes() {
    let mut h = harness();
    search_for(&mut h, "咖啡");
    let away = in_column(&h, "12月6日");
    click_at(&mut h, away);
    assert!(!h.state().search_popup, "click outside closes the popup");
    assert_eq!(h.state().search, "咖啡", "but keeps the query");

    h.state_mut().search.clear();
    search_for(&mut h, "x");
    h.key_press(Key::Escape);
    steps(&mut h, 2);
    assert!(h.state().search.is_empty());
}

// ----- editor closes on outside click ------------------------------------------------

#[test]
fn clicking_elsewhere_closes_the_editor() {
    let mut h = harness();
    open_card(&mut h, "体检");
    let empty = in_column(&h, "12月5日");
    click_at(&mut h, empty);
    assert_eq!(h.state().editing, None);
    assert_eq!(h.state().selection, Vec::<u64>::new(), "and deselects");
}

#[test]
fn clicking_elsewhere_deselects() {
    let mut h = harness();
    h.get_by_label("体检").click();
    steps(&mut h, 2);
    assert_eq!(h.state().selection, vec![2]);
    let empty = in_column(&h, "12月5日");
    click_at(&mut h, empty);
    assert_eq!(h.state().selection, Vec::<u64>::new());
}

#[test]
fn single_click_on_another_card_selects_it_and_closes_the_editor() {
    let mut h = harness();
    open_card(&mut h, "体检");
    // A single click on the card being edited keeps the editor open.
    let same = center_of(&h, "体检");
    click_at(&mut h, same);
    assert_eq!(h.state().editing, Some(2));
    // A single click on another card only selects it.
    let other = center_of(&h, "咖啡");
    click_at(&mut h, other);
    assert_eq!(h.state().selection, vec![1]);
    assert_eq!(h.state().editing, None);
    // Editing that one takes a double click.
    double_click(&mut h, "咖啡");
    assert_eq!(h.state().editing, Some(1));
}

#[test]
fn clicks_inside_the_editor_keep_it_open() {
    let mut h = harness();
    open_card(&mut h, "体检");
    let inside = center_of(&h, "详情");
    click_at(&mut h, inside);
    assert_eq!(h.state().editing, Some(2));
    h.get_by_role_and_label(Role::Button, "绿").click();
    steps(&mut h, 2);
    assert_eq!(h.state().editing, Some(2));
}

// ----- date column colors ------------------------------------------------------------

fn right_click_at(h: &mut Harness<'_, App>, pos: Pos2) {
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    steps(h, 2);
}

fn day_color(h: &Harness<'_, App>, d: &str) -> Option<crate::model::Rgb> {
    h.state().data.days.get(&date(d)).and_then(|day| day.color)
}

#[test]
fn column_color_from_right_click_menu() {
    let mut h = harness();
    let at = in_column(&h, "12月3日");
    right_click_at(&mut h, at);
    h.get_by_role_and_label(Role::Button, "棕").click();
    steps(&mut h, 2);
    assert_eq!(day_color(&h, "2026-12-03"), Some(BROWN));
    assert!(h.query_by_label("自定义颜色…").is_none(), "menu closed");

    right_click_at(&mut h, at);
    h.get_by_label("清除颜色").click();
    steps(&mut h, 2);
    assert_eq!(day_color(&h, "2026-12-03"), None);

    ctrl(&mut h, Key::Z);
    assert_eq!(day_color(&h, "2026-12-03"), Some(BROWN), "undoable");
}

#[test]
fn right_click_on_a_card_still_opens_the_card_menu() {
    let mut h = harness();
    let card = center_of(&h, "周会");
    right_click_at(&mut h, card);
    assert!(h.query_by_label("移动到").is_some(), "card menu");
    assert!(h.query_by_label("自定义颜色…").is_none(), "not the column menu");
}

#[test]
fn custom_column_color_dialog() {
    let mut h = harness();
    let at = in_column(&h, "12月4日");
    right_click_at(&mut h, at);
    h.get_by_label("自定义颜色…").click();
    steps(&mut h, 2);
    assert_eq!(h.state().day_color_dialog, Some(date("2026-12-04")));
    h.step(); // a new window's first frame is an invisible sizing pass
    h.get_by_role_and_label(Role::Button, "粉").click();
    steps(&mut h, 2);
    assert_eq!(day_color(&h, "2026-12-04"), Some(crate::model::PINK));
    assert!(h.state().day_color_dialog.is_some(), "stays open while choosing");
    let away = in_column(&h, "12月6日");
    click_at(&mut h, away);
    assert_eq!(h.state().day_color_dialog, None, "closes on a click elsewhere");
}

// ----- priority ------------------------------------------------------------------------

fn badge(h: &Harness<'_, App>, label: &str) -> Option<Rect> {
    h.query_by_role_and_label(Role::Label, label).map(|n| n.rect())
}

#[test]
fn priority_is_set_in_the_editor_and_shown_on_the_card() {
    let mut h = harness();
    assert!(badge(&h, "P2").is_none());
    open_card(&mut h, "体检");
    h.get_by_role_and_label(Role::Button, "P2").click();
    steps(&mut h, 2);
    assert_eq!(h.state().data.card(2).unwrap().priority, Some(2));
    assert!(badge(&h, "P2").is_some(), "badge on the card");

    h.get_by_role_and_label(Role::Button, "无").click();
    steps(&mut h, 2);
    assert_eq!(h.state().data.card(2).unwrap().priority, None);
    assert!(badge(&h, "P2").is_none());

    let away = in_column(&h, "12月5日");
    click_at(&mut h, away);
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(2).unwrap().priority, Some(2), "undoable");
}

#[test]
fn priority_stays_when_dragged_to_the_card_pool() {
    let mut h = harness_with(|d| d.card_mut(3).unwrap().priority = Some(1));
    let from = center_of(&h, "周会");
    let to = h.get_by_label("咖啡").rect().left_center() + Vec2::new(4.0, 0.0);
    drag_and_drop(&mut h, from, to);
    assert_eq!(h.state().data.locate(3).unwrap().0, Loc::Pool);
    assert_eq!(h.state().data.card(3).unwrap().priority, Some(1));
    let b = badge(&h, "P1").expect("badge still shown in the card pool");
    assert!(b.top() > center_of(&h, "卡片栏").y, "…on the card in the pool");
}

#[test]
fn badge_sits_top_right_and_long_titles_wrap_before_it() {
    let long = "这是一个很长很长的卡片标题，用来检查换行时不会压到优先级标签";
    let h = harness_with(|d| {
        let id = d.add_card(Loc::Day(date("2026-12-03")), long.into());
        d.card_mut(id).unwrap().priority = Some(3);
    });
    let title = h.get_by_label(long).rect();
    let b = badge(&h, "P3").unwrap();
    let day = h.get_by_label("12月3日").rect();
    assert!(title.height() > 25.0, "title wraps: {title:?}");
    assert!(title.right() <= b.left(), "title {title:?} overlaps badge {b:?}");
    assert!((b.top() - title.top()).abs() < 4.0, "badge on the first line: {b:?} vs {title:?}");
    assert!(b.right() <= day.left() + COL_W + 0.5, "badge inside the card: {b:?}");
}

// ----- scrolling inside a day with many cards -----------------------------------------

/// 12-03 gets 25 cards (far more than fit) and a note; the other days stay short.
fn long_day() -> Harness<'static, App> {
    harness_with(|d| {
        for i in 0..25 {
            d.add_card(Loc::Day(date("2026-12-03")), format!("长列表{i}"));
        }
        d.days.entry(date("2026-12-03")).or_default().note = "长的一天".into();
    })
}

fn wheel_down_with(h: &mut Harness<'_, App>, at: Pos2, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.hover_at(at);
    h.step();
    h.event(Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, -3.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers,
    });
    steps(h, 40);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

fn top_of(h: &Harness<'_, App>, label: &str) -> f32 {
    h.get_by_label(label).rect().top()
}

#[test]
fn wheel_over_a_long_day_scrolls_its_cards() {
    let mut h = long_day();
    let (cards_before, dates_before) = (top_of(&h, "长列表0"), h.get_by_label("12月5日").rect().left());
    let at = center_of(&h, "长列表2");
    wheel_down(&mut h, at);
    let cards_after = top_of(&h, "长列表0");
    assert!(cards_after < cards_before - 50.0, "cards scroll up: {cards_before} -> {cards_after}");
    assert_eq!(h.get_by_label("12月5日").rect().left(), dates_before, "dates stay");
}

#[test]
fn wheel_over_the_header_of_a_long_day_moves_the_dates() {
    let mut h = long_day();
    let (cards_before, dates_before) = (top_of(&h, "长列表0"), h.get_by_label("12月5日").rect().left());
    let at = center_of(&h, "12月3日"); // header, above the line
    wheel_down(&mut h, at);
    assert!(h.get_by_label("12月5日").rect().left() < dates_before - 100.0, "dates move");
    assert_eq!(top_of(&h, "长列表0"), cards_before, "cards stay");
}

#[test]
fn shift_wheel_over_a_long_day_moves_the_dates() {
    let mut h = long_day();
    let (cards_before, dates_before) = (top_of(&h, "长列表0"), h.get_by_label("12月5日").rect().left());
    let at = center_of(&h, "长列表2");
    wheel_down_with(&mut h, at, Modifiers::SHIFT);
    assert!(h.get_by_label("12月5日").rect().left() < dates_before - 50.0, "dates move");
    assert_eq!(top_of(&h, "长列表0"), cards_before, "cards stay");
}

#[test]
fn a_long_day_keeps_its_height_and_note() {
    let short = harness();
    let h = long_day();
    assert_eq!(h.state().overflow_zones.len(), 1, "only 12-03 overflows");
    let pool_y = center_of(&h, "卡片栏").y;
    assert_eq!(pool_y, center_of(&short, "卡片栏").y, "the column does not push the card pool down");
    let note = h.query_all_by_value("长的一天").next().expect("note shown").rect();
    assert!(note.bottom() < pool_y, "note stays visible at the bottom: {note:?}");
    let zone = h.state().overflow_zones[0];
    assert!(zone.bottom() <= note.top(), "cards end above the note: {zone:?} {note:?}");
}

#[test]
fn dragging_near_the_bottom_of_a_long_day_scrolls_it() {
    let mut h = long_day();
    let zone = h.state().overflow_zones[0];
    let before = top_of(&h, "长列表0");
    let from = center_of(&h, "咖啡");
    let to = zone.center_bottom() - Vec2::new(0.0, 8.0);
    drag_to(&mut h, from, to);
    steps(&mut h, 8);
    assert!(top_of(&h, "长列表0") < before - 30.0, "auto-scrolls while dragging");
    release(&mut h, to, Modifiers::NONE);
    assert!(ids_on(&h, "2026-12-03").contains(&1), "dropped into that day");
}

#[test]
fn search_scrolls_a_long_day_to_the_found_card() {
    let mut h = long_day();
    let zone = h.state().overflow_zones[0];
    assert!(!zone.contains(center_of(&h, "长列表24")), "starts out of view");
    search_for(&mut h, "长列表24");
    h.get_by_role_and_label(Role::Button, "长列表24 12月3日 周四").click();
    steps(&mut h, 4);
    let zone = h.state().overflow_zones[0];
    let card = center_of(&h, "长列表24");
    assert!(zone.contains(card), "found card scrolled into view: {card:?} in {zone:?}");
}

#[test]
fn note_box_shrinks_again_when_line_breaks_are_deleted() {
    let mut h = harness_with(|d| {
        // (3 lines fit without the note box scrolling, so the text's rect is the box's.)
        d.days.entry(date("2026-12-03")).or_default().note = "1\n2\n3".into();
    });
    steps(&mut h, 3);
    let note_rect = |h: &Harness<'_, App>| h.query_all_by_role(Role::MultilineTextInput).next().unwrap().rect();
    let tall = note_rect(&h);
    // Select everything in the note and type one line: the line breaks are gone.
    click_at(&mut h, tall.center());
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.step();
    h.event(Event::Text("1".into()));
    steps(&mut h, 4);
    assert_eq!(h.state().data.days[&date("2026-12-03")].note, "1");
    let short = note_rect(&h);
    assert!(short.height() < tall.height() - 20.0, "box shrinks: {tall:?} -> {short:?}");
    assert!(
        (short.bottom() - tall.bottom()).abs() < 2.0,
        "and stays at the bottom of the column, no gap below: {tall:?} -> {short:?}"
    );
}

// ----- card outline --------------------------------------------------------------------

/// The blue 2 px outline drawn around the edited (or search-matching) card:
/// (card rect, clip rect) for each one painted in the last frame.
fn card_outlines(h: &Harness<'_, App>) -> Vec<(Rect, Rect)> {
    use eframe::egui::{Shape, StrokeKind};
    h.output()
        .shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            Shape::Rect(r)
                if r.stroke.width == 2.0
                    && r.stroke.color == crate::theme::ACCENT
                    && r.stroke_kind == StrokeKind::Outside =>
            {
                Some((r.rect, cs.clip_rect))
            }
            _ => None,
        })
        .collect()
}

fn assert_outline_fully_visible(h: &mut Harness<'_, App>, card_title: &str) {
    h.get_by_label(card_title).click();
    steps(h, 2);
    assert!(!h.state().selection.is_empty());
    let title = h.get_by_label(card_title).rect();
    let (card, clip) = card_outlines(h)
        .into_iter()
        .find(|(r, _)| r.contains(title.center()))
        .expect("outline drawn around the card");
    let outline = card.expand(2.0);
    assert!(clip.contains_rect(outline), "{card_title}: outline {outline:?} is clipped by {clip:?}");
}

#[test]
fn outline_of_the_first_card_in_a_day_is_not_clipped() {
    let mut h = harness();
    assert_outline_fully_visible(&mut h, "周会"); // first card on 12-02
}

#[test]
fn outline_of_a_card_in_the_first_pool_row_is_not_clipped() {
    let mut h = harness();
    assert_outline_fully_visible(&mut h, "咖啡");
}

#[test]
fn outline_of_a_card_scrolled_half_out_stays_out_of_the_header() {
    let mut h = long_day();
    let at = center_of(&h, "长列表2");
    wheel_down(&mut h, at);
    let zone = h.state().overflow_zones[0];
    // The first card whose title is (partly) visible: the one cut off at the top.
    let (i, _) = (0..25)
        .map(|i| (i, h.get_by_label(&format!("长列表{i}")).rect()))
        .find(|(_, r)| r.bottom() > zone.top())
        .unwrap();
    h.state_mut().selection = vec![5 + i]; // 长列表i has id 5 + i
    steps(&mut h, 2);
    let (card, clip) = card_outlines(&h)
        .into_iter()
        .find(|(r, _)| r.top() < zone.top() && r.bottom() > zone.top())
        .expect("outline of a card cut off at the top of the list");
    assert!(clip.top() >= zone.top() - 0.5, "outline of {card:?} may spill above the list: clip {clip:?}, list {zone:?}");
}

// ----- deleting --------------------------------------------------------------------------

#[test]
fn delete_button_deletes_in_one_click() {
    let mut h = harness();
    open_card(&mut h, "体检");
    h.get_by_role_and_label(Role::Button, "删除").click();
    steps(&mut h, 2);
    assert!(h.state().data.card(2).is_none(), "deleted right away, no confirmation");
    assert_eq!(h.state().editing, None, "editor closed");
    assert!(h.state().status.contains("已删除「体检」"), "{}", h.state().status);
}

#[test]
fn del_key_deletes_the_clicked_card() {
    let mut h = harness();
    h.get_by_label("周会").click(); // single click: selected, editor not open
    steps(&mut h, 2);
    assert_eq!((h.state().selection.clone(), h.state().editing), (vec![3], None));
    h.key_press(Key::Delete);
    steps(&mut h, 2);
    assert!(h.state().data.card(3).is_none());
    assert_eq!(ids_on(&h, "2026-12-02"), vec![4]);
    assert_eq!(h.state().selection, Vec::<u64>::new());

    ctrl(&mut h, Key::Z);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4], "undo brings it back");
}

#[test]
fn del_while_typing_only_deletes_text() {
    let mut h = harness();
    open_card(&mut h, "体检");
    // Click into the title field, go to the start, press Del: deletes the first character.
    let title_field = h
        .get_all_by_value("体检")
        .map(|n| n.rect())
        .find(|r| r.width() > 200.0) // the editor's title input (not the card itself)
        .expect("title field");
    click_at(&mut h, title_field.center());
    h.key_press(Key::Home);
    h.step();
    h.key_press(Key::Delete);
    steps(&mut h, 2);
    let card = h.state().data.card(2).expect("card is still there");
    assert_eq!(card.title, "检");
    assert_eq!(h.state().editing, Some(2));
}

#[test]
fn del_with_no_card_selected_does_nothing() {
    let mut h = harness();
    h.key_press(Key::Delete);
    steps(&mut h, 2);
    assert_eq!(pool_ids(&h), vec![1, 2]);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4]);
}

// ----- Ctrl+C copies the selected card ----------------------------------------------------

/// Ctrl+C the way the real window delivers it (a clipboard event, not a key press).
fn press_ctrl_c(h: &mut Harness<'_, App>) {
    h.event(Event::Copy);
    steps(h, 2);
}

#[test]
fn ctrl_c_copies_the_clicked_card_right_after_it() {
    let mut h = harness_with(|d| {
        let c = d.card_mut(3).unwrap();
        c.priority = Some(2);
        c.detail = "10:00".into();
        c.color = crate::model::TEAL;
    });
    h.get_by_label("周会").click();
    steps(&mut h, 2);
    press_ctrl_c(&mut h);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 5, 4], "copy right after the original, same day");
    let (orig, copy) = (h.state().data.card(3).unwrap().clone(), h.state().data.card(5).unwrap());
    assert_eq!((&copy.title, &copy.detail, copy.color, copy.priority), (&orig.title, &orig.detail, orig.color, orig.priority));
    assert_eq!(h.state().selection, vec![5], "the copy is now selected");
    assert_eq!(h.state().editing, None, "editor stays closed");
    assert!(h.state().status.contains("已复制一张「周会」"), "{}", h.state().status);

    ctrl(&mut h, Key::Z);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4], "undoable");
}

#[test]
fn ctrl_c_in_the_card_pool_and_twice_in_a_row() {
    let mut h = harness();
    h.get_by_label("咖啡").click();
    steps(&mut h, 2);
    press_ctrl_c(&mut h);
    // A plain Ctrl+C key press works as well.
    h.key_press_modifiers(Modifiers::COMMAND, Key::C);
    steps(&mut h, 2);
    assert_eq!(pool_ids(&h), vec![1, 5, 6, 2], "both copies in the card pool, after the original");
    assert_eq!(h.state().data.card(6).unwrap().title, "咖啡");
}

#[test]
fn ctrl_c_while_typing_copies_text_not_the_card() {
    let mut h = harness();
    open_card(&mut h, "体检");
    let title_field = h
        .get_all_by_value("体检")
        .map(|n| n.rect())
        .find(|r| r.width() > 200.0)
        .expect("title field");
    click_at(&mut h, title_field.center());
    press_ctrl_c(&mut h);
    assert_eq!(pool_ids(&h), vec![1, 2], "no card copied");
}

#[test]
fn ctrl_c_with_no_card_selected_does_nothing() {
    let mut h = harness();
    press_ctrl_c(&mut h);
    assert_eq!(pool_ids(&h), vec![1, 2]);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4]);
}

#[test]
fn real_double_click_two_frames_apart() {
    // 30 fps: the second click arrives a few frames after the first, as with a real
    // mouse. The first click selects; the second (a double click) opens the editor.
    let mut h = build_with_frame_time(|_| {}, |_| {}, Some(1.0 / 30.0));
    let pos = center_of(&h, "体检");
    h.hover_at(pos);
    h.step();
    let mut after_first = (Vec::new(), None);
    for k in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
        if k == 0 {
            after_first = (h.state().selection.clone(), h.state().editing);
        }
    }
    steps(&mut h, 3);
    assert_eq!(after_first, (vec![2], None), "first click only selects");
    assert_eq!(h.state().editing, Some(2), "second click opens the editor");
}

#[test]
fn dialog_close_button_and_title() {
    let mut h = harness();
    open_card(&mut h, "体检");
    assert!(h.query_by_role_and_label(Role::Label, "编辑卡片").is_some(), "title shown in our own header");
    h.get_by_role_and_label(Role::Button, "关闭").click();
    steps(&mut h, 2);
    assert_eq!(h.state().editing, None, "× closes the editor");
    assert_eq!(h.state().selection, vec![2], "the card stays selected");
}

// ----- holding a dragged card at the top of a day (flicker bug) -----------------------

#[test]
fn holding_a_drag_at_the_top_of_a_day_does_not_nudge_any_list() {
    use crate::widgets::AUTOSCROLL_CALLS;
    let mut h = harness_with(|d| {
        d.add_card(Loc::Day(date("2026-12-03")), "三号A".into());
    });
    let from = center_of(&h, "咖啡");
    // The top edge of the first card: inside the cards area, within its edge zone.
    let to = h.get_by_label("三号A").rect().center_top() + Vec2::new(0.0, 2.0);
    drag_to(&mut h, from, to);
    AUTOSCROLL_CALLS.with(|c| c.set(0));
    steps(&mut h, 5);
    // No day overflows, so no list may scroll. (Before the fix, all 14 lists treated
    // the pointer as being at their edge and nudged themselves every frame.)
    assert_eq!(AUTOSCROLL_CALLS.with(|c| c.get()), 0);
    release(&mut h, to, Modifiers::NONE);
    assert_eq!(ids_on(&h, "2026-12-03").first(), Some(&1), "dropped at the top");
}

// ----- selecting several cards ---------------------------------------------------------------

fn ctrl_click(h: &mut Harness<'_, App>, title: &str) {
    let pos = center_of(h, title);
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::COMMAND,
        });
        h.step();
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    steps(h, 2);
}

fn sel(h: &Harness<'_, App>) -> Vec<u64> {
    let mut s = h.state().selection.clone();
    s.sort();
    s
}

/// Select 咖啡 (1) and 体检 (2) in the card pool.
fn select_both_pool_cards(h: &mut Harness<'_, App>) {
    h.get_by_label("咖啡").click();
    steps(h, 2);
    ctrl_click(h, "体检");
    assert_eq!(sel(h), vec![1, 2]);
}

#[test]
fn ctrl_click_adds_and_removes() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    ctrl_click(&mut h, "周会");
    assert_eq!(sel(&h), vec![1, 2, 3]);
    ctrl_click(&mut h, "体检");
    assert_eq!(sel(&h), vec![1, 3], "Ctrl+click again takes it out");
    h.get_by_label("健身").click();
    steps(&mut h, 2);
    assert_eq!(sel(&h), vec![4], "a plain click selects only that card");
}

#[test]
fn box_select_in_the_card_pool() {
    let mut h = harness();
    // From empty space right of the pool cards, up-left across both of them.
    let a = h.get_by_label("咖啡").rect();
    let b = h.get_by_label("体检").rect();
    let from = Pos2::new(b.right() + 300.0, b.bottom() + 60.0);
    let to = Pos2::new(a.left() + 5.0, a.center().y);
    drag_and_drop(&mut h, from, to);
    assert_eq!(sel(&h), vec![1, 2]);
    assert!(h.state().status.contains("已选中 2 张"), "{}", h.state().status);
}

#[test]
fn box_select_across_days_and_ctrl_box_adds() {
    let mut h = harness();
    // From the empty lower part of 12-01 up-right across 12-02's two cards.
    let from = in_column(&h, "12月1日") + Vec2::new(0.0, 150.0);
    let to = h.get_by_label("周会").rect().center_top() + Vec2::new(0.0, -3.0);
    drag_and_drop(&mut h, from, to);
    assert_eq!(sel(&h), vec![3, 4]);

    // Ctrl + box adds the card pool cards.
    let b = h.get_by_label("体检").rect();
    let from = Pos2::new(b.right() + 300.0, b.bottom() + 60.0);
    let to = h.get_by_label("咖啡").rect().center();
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    drag_to(&mut h, from, to);
    release(&mut h, to, Modifiers::COMMAND);
    assert_eq!(sel(&h), vec![1, 2, 3, 4]);

    h.key_press(Key::Escape);
    steps(&mut h, 2);
    assert!(sel(&h).is_empty(), "Esc clears the selection");
}

#[test]
fn del_and_ctrl_c_act_on_the_whole_selection() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    press_ctrl_c(&mut h);
    assert_eq!(pool_ids(&h), vec![1, 5, 2, 6], "each copied right after its original");
    assert_eq!(sel(&h), vec![5, 6], "the copies are selected now");
    assert!(h.state().status.contains("已复制 2 张"));

    h.key_press(Key::Delete);
    steps(&mut h, 2);
    assert_eq!(pool_ids(&h), vec![1, 2]);
    assert!(h.state().status.contains("已删除 2 张"));
    ctrl(&mut h, Key::Z);
    assert_eq!(pool_ids(&h), vec![1, 5, 2, 6], "one undo brings both back");
}

#[test]
fn dragging_one_selected_card_moves_the_group() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    let (from, to) = (center_of(&h, "体检"), in_column(&h, "12月3日"));
    drag_and_drop(&mut h, from, to);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1, 2], "both, in their order");
    assert!(pool_ids(&h).is_empty());
    ctrl(&mut h, Key::Z);
    assert_eq!(pool_ids(&h), vec![1, 2], "one undo step");
}

#[test]
fn ctrl_dragging_a_group_copies_it() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    let (from, to) = (center_of(&h, "咖啡"), in_column(&h, "12月3日"));
    drag_to(&mut h, from, to);
    release(&mut h, to, Modifiers::COMMAND);
    assert_eq!(pool_ids(&h), vec![1, 2], "originals stay");
    assert_eq!(ids_on(&h, "2026-12-03"), vec![5, 6]);
}

#[test]
fn dragging_an_unselected_card_moves_only_it() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    let (from, to) = (center_of(&h, "周会"), in_column(&h, "12月3日"));
    drag_and_drop(&mut h, from, to);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![3]);
    assert_eq!(pool_ids(&h), vec![1, 2]);
}

#[test]
fn right_click_menu_acts_on_the_whole_selection() {
    let mut h = harness();
    select_both_pool_cards(&mut h);
    h.get_by_label("体检").click_secondary();
    steps(&mut h, 2);
    assert!(h.query_by_label("已选中 2 张卡片").is_some(), "menu says it is for 2 cards");
    assert!(h.query_by_label("编辑").is_none(), "no 编辑 for a group");
    h.get_by_label("标记为完成").click();
    steps(&mut h, 2);
    assert!(h.state().data.card(1).unwrap().done && h.state().data.card(2).unwrap().done);

    h.get_by_label_contains("咖啡").click_secondary(); // (done cards show "✓ 咖啡")
    steps(&mut h, 2);
    h.get_by_label("移动到").hover();
    steps(&mut h, 3);
    h.get_by_label_contains("明天").click();
    steps(&mut h, 2);
    assert_eq!(ids_on(&h, "2026-12-03"), vec![1, 2]);
}

// ----- keeping configured start date on Today / Prev / Next week -------------------------

#[test]
fn today_and_week_buttons_keep_configured_start_date() {
    let mut h = build(
        |d| {
            d.settings.num_days = 30;
            d.settings.start = Some(date("2026-12-01"));
        },
        |app| {
            app.start = date("2026-12-01");
            app.today_override = Some(date("2026-12-07"));
        },
    );
    steps(&mut h, 4);
    assert_eq!(h.state().start, date("2026-12-01"));

    // Clicking "下一周 ›" scrolls right within the 30-day range without resetting `start`.
    let scroll_before = h.state().days_scroll_x;
    h.get_by_role_and_label(Role::Button, "下一周 ›").click();
    steps(&mut h, 6);
    assert_eq!(h.state().start, date("2026-12-01"), "next week keeps start date");
    assert!(h.state().days_scroll_x > scroll_before, "scrolled right");

    // Clicking "今天" keeps `start = 2026-12-01` (does NOT reset first day to 2026-12-07).
    h.get_by_role_and_label(Role::Button, "今天").click();
    steps(&mut h, 6);
    assert_eq!(h.state().start, date("2026-12-01"), "today button keeps configured start");

    // Clicking "‹ 上一周" from scrolled position scrolls left without changing `start`.
    h.get_by_role_and_label(Role::Button, "‹ 上一周").click();
    steps(&mut h, 6);
    assert_eq!(h.state().start, date("2026-12-01"), "prev week scrolls back to start");
    assert!(h.state().days_scroll_x < 5.0, "back at left edge");

    // Clicking "‹ 上一周" once ALREADY at the left edge shifts start back a week,
    // and clicking "今天" restores the pinned start date.
    h.get_by_role_and_label(Role::Button, "‹ 上一周").click();
    steps(&mut h, 3);
    assert_eq!(h.state().start, date("2026-11-24"));
    h.get_by_role_and_label(Role::Button, "今天").click();
    steps(&mut h, 6);
    assert_eq!(h.state().start, date("2026-12-01"), "today restores pinned start date");
}

// ----- multi-day spanning cards ----------------------------------------------------------

#[test]
fn dragging_right_edge_stretches_card_across_days_and_shrinks_back() {
    let mut h = harness(); // 12-02 has 周会 (id 3)
    steps(&mut h, 2);
    let card_rect = h
        .state()
        .card_rects
        .iter()
        .find(|(id, _)| *id == 3)
        .expect("周会 card rect")
        .1;
    let dec4_col = h
        .state()
        .day_col_rects
        .iter()
        .find(|(d, _)| *d == date("2026-12-04"))
        .expect("12-04 col rect")
        .1;

    // Grab the right edge of 周会 (on 12-02) and drag right into 12-04 -> 3-day span.
    let from = Pos2::new(card_rect.right() - 4.0, card_rect.center().y);
    let to = Pos2::new(dec4_col.center().x, card_rect.center().y);
    drag_to(&mut h, from, to);
    assert_eq!(h.state().resizing.map(|r| r.id), Some(3));
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 3, "live preview is 3 days");
    release(&mut h, to, Modifiers::NONE);
    steps(&mut h, 2);
    assert_eq!(h.state().resizing, None);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 3);

    // The spanning bar now covers from 12-02's left to 12-04's right.
    let span_rect = h
        .state()
        .card_rects
        .iter()
        .find(|(id, _)| *id == 3)
        .expect("周会 spanning rect")
        .1;
    assert!(
        span_rect.width() > 2.0 * crate::widgets::COL_W,
        "bar spans across columns: {span_rect:?}"
    );

    // Drag its right edge back into 12-02 -> shrinks back to a single-day card.
    let dec2_col = h
        .state()
        .day_col_rects
        .iter()
        .find(|(d, _)| *d == date("2026-12-02"))
        .expect("12-02 col rect")
        .1;
    let edge = Pos2::new(span_rect.right() - 4.0, span_rect.center().y);
    let back = Pos2::new(dec2_col.center().x, span_rect.center().y);
    drag_to(&mut h, edge, back);
    release(&mut h, back, Modifiers::NONE);
    steps(&mut h, 2);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 1);

    // Undo restores the 3-day span; another undo restores the original 1-day card.
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 3);
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 1);
}

#[test]
fn escape_cancels_right_edge_resize() {
    let mut h = harness();
    steps(&mut h, 2);
    let card_rect = h.state().card_rects.iter().find(|(id, _)| *id == 3).unwrap().1;
    let dec4_col = h
        .state()
        .day_col_rects
        .iter()
        .find(|(d, _)| *d == date("2026-12-04"))
        .unwrap()
        .1;
    let from = Pos2::new(card_rect.right() - 4.0, card_rect.center().y);
    let to = Pos2::new(dec4_col.center().x, card_rect.center().y);
    drag_to(&mut h, from, to);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 3);
    h.key_press(Key::Escape);
    steps(&mut h, 2);
    assert_eq!(h.state().resizing, None);
    assert_eq!(h.state().data.card(3).unwrap().span_days(), 1, "reverted on Esc");
}

#[test]
fn ongoing_multi_day_card_is_not_overdue_in_toolbar() {
    let mut h = harness_with(|d| {
        // Starts on 12-01 (yesterday), spans 3 days (12-01..12-03); today is 12-02.
        let id = d.add_card(Loc::Day(date("2026-12-01")), "跨天任务".into());
        d.card_mut(id).unwrap().span = 3;
    });
    steps(&mut h, 2);
    assert!(
        h.query_by_label_contains("逾期").is_none(),
        "still in progress through tomorrow, not overdue"
    );
}

#[test]
fn spanning_card_supports_double_click_drag_and_overdue_rollover() {
    let mut h = harness_with(|d| {
        // Ongoing multi-day card (12-01..12-03, today = 12-02) -> not overdue.
        let a = d.add_card(Loc::Day(date("2026-12-01")), "持续开发".into());
        d.card_mut(a).unwrap().span = 3;
        // Expired multi-day card (11-29..12-01, today = 12-02) -> overdue.
        let b = d.add_card(Loc::Day(date("2026-11-29")), "已结束调研".into());
        d.card_mut(b).unwrap().span = 3;
    });
    steps(&mut h, 2);

    // Only the expired multi-day card counts as overdue (1 card).
    h.get_by_role_and_label(Role::Button, "逾期 1 张 → 移到今天").click();
    steps(&mut h, 2);
    assert_eq!(h.state().data.locate(5).map(|(l, _)| l), Some(Loc::Day(date("2026-12-01"))));
    assert_eq!(h.state().data.locate(6).map(|(l, _)| l), Some(Loc::Day(date("2026-12-02"))));
    assert_eq!(h.state().data.card(6).unwrap().span_days(), 3, "span preserved after rollover");

    // Dragging the body of the spanning bar (id 5) moves it to 12-03 while preserving its 3-day span.
    let bar = h.state().card_rects.iter().find(|(id, _)| *id == 5).unwrap().1;
    let from = bar.center();
    let to = in_column(&h, "12月3日");
    drag_to(&mut h, from, to);
    release(&mut h, to, Modifiers::NONE);
    steps(&mut h, 2);
    assert_eq!(h.state().data.locate(5).map(|(l, _)| l), Some(Loc::Day(date("2026-12-03"))));
    assert_eq!(h.state().data.card(5).unwrap().span_days(), 3);

    // Double-clicking the spanning bar opens the card editor.
    double_click(&mut h, "持续开发");
    assert_eq!(h.state().editing, Some(5));
}

#[test]
fn days_without_spanning_cards_are_not_pushed_down() {
    // Baseline: top of the first card in a day column when no multi-day cards exist.
    let base_top = {
        let mut h = harness_with(|d| {
            d.add_card(Loc::Day(date("2026-12-04")), "无跨天日卡片".into());
        });
        steps(&mut h, 2);
        h.state()
            .card_rects
            .iter()
            .find(|(id, _)| *id == 5)
            .unwrap()
            .1
            .top()
    };

    // Now add 2 overlapping multi-day cards on 12-01..12-02 (2 lanes),
    // 1 multi-day card on 12-05..12-06 (1 lane), and single-day cards on 12-02, 12-04, 12-05.
    let mut h = harness_with(|d| {
        let s1 = d.add_card(Loc::Day(date("2026-12-01")), "跨天一".into()); // id 5
        d.card_mut(s1).unwrap().span = 2;
        let s2 = d.add_card(Loc::Day(date("2026-12-01")), "跨天二".into()); // id 6
        d.card_mut(s2).unwrap().span = 2;
        let s3 = d.add_card(Loc::Day(date("2026-12-05")), "跨天三".into()); // id 7
        d.card_mut(s3).unwrap().span = 2;
        d.add_card(Loc::Day(date("2026-12-04")), "无跨天日卡片".into()); // id 8
        d.add_card(Loc::Day(date("2026-12-05")), "单跨天日卡片".into()); // id 9
    });
    steps(&mut h, 2);

    let rect_of = |id: u64| {
        h.state()
            .card_rects
            .iter()
            .find(|(cid, _)| *cid == id)
            .unwrap_or_else(|| panic!("missing rect for card {id}"))
            .1
    };
    let s1 = rect_of(5);
    let s2 = rect_of(6);
    let s3 = rect_of(7);
    let on_two_lane_day = rect_of(3); // 周会 on 12-02 (2 spanning lanes)
    let on_zero_lane_day = rect_of(8); // on 12-04 (0 spanning lanes)
    let on_one_lane_day = rect_of(9); // on 12-05 (1 spanning lane)

    // 12-04 has no multi-day cards: its card stays right at the baseline top.
    assert!(
        (on_zero_lane_day.top() - base_top).abs() < 1.0,
        "uncovered day should start at top ({base_top}), got {}",
        on_zero_lane_day.top()
    );
    // 12-02 has 2 lanes: its first single-day card sits strictly below both bars.
    assert!(
        on_two_lane_day.top() > s1.bottom().max(s2.bottom()),
        "2-lane day card should sit below both bars"
    );
    // 12-05 has only 1 lane: strictly below its own bar, and strictly higher than the 2-lane day.
    assert!(on_one_lane_day.top() > s3.bottom(), "1-lane day card sits below its bar");
    assert!(
        on_one_lane_day.top() < on_two_lane_day.top() - 20.0,
        "1-lane day ({}) should sit higher than 2-lane day ({})",
        on_one_lane_day.top(),
        on_two_lane_day.top()
    );
}

#[test]
fn spanning_bar_aligns_with_day_cards_on_a_continuous_grid() {
    use crate::widgets::COL_STRIDE;
    let h = harness_with(|d| {
        d.card_mut(3).unwrap().span = 2;
        let end = date("2026-12-03");
        d.days.entry(end).or_default().color = Some(BLUE);
        d.add_card(Loc::Day(end), "结束日".into());
        d.add_card(Loc::Day(date("2026-12-04")), "普通日期".into());
    });
    let cols = &h.state().day_col_rects;
    for pair in cols.windows(2) {
        let (a, b) = (pair[0].1, pair[1].1);
        assert!((a.right() - b.left()).abs() < 0.5, "gap between {a:?} and {b:?}");
        assert!((a.width() - COL_STRIDE).abs() < 0.5, "incorrect stride: {a:?}");
    }
    let rect = |id| h.state().card_rects.iter().find(|(cid, _)| *cid == id).unwrap().1;
    let bar = rect(3);
    assert!((bar.left() - rect(4).left()).abs() < 0.5);
    assert!((bar.right() - rect(5).right()).abs() < 0.5);
    assert!((bar.top() - rect(6).top()).abs() < 0.5);
    assert!(bar.contains_rect(h.get_by_label("2 天").rect()));
}

#[test]
fn long_span_keeps_its_title_in_view_when_scrolled() {
    let h = build(
        |d| {
            let id = d.add_card(Loc::Day(date("2026-11-30")), "长任务".into());
            d.card_mut(id).unwrap().span = 14;
        },
        |app| app.today_override = Some(date("2026-12-07")),
    );
    assert!(h.state().day_col_rects[0].1.right() < 0.0);
    let bar = h.state().card_rects.iter().find(|(id, _)| *id == 5).unwrap().1;
    assert!(bar.contains_rect(h.get_by_label("长任务").rect()));
    assert!(bar.contains_rect(h.get_by_label("14 天").rect()));
}

// ----- weekend visibility -------------------------------------------------------

#[test]
fn weekend_setting_roundtrips_without_changing_cards_or_notes() {
    let sat = date("2026-12-05");
    let mut h = harness_with(|d| {
        d.add_card(Loc::Day(sat), "周末读书".into());
        d.days.get_mut(&sat).unwrap().note = "还书".into();
    });
    let original = h.state().data.days[&sat].clone();
    assert!(h.query_by_label("周末读书").is_some());
    h.get_by_label("设置").click();
    steps(&mut h, 3);
    h.get_by_label("显示周末").click();
    steps(&mut h, 3);
    let app = h.state();
    assert!(!app.data.settings.show_weekends);
    assert_eq!(app.day_col_rects.len(), 10);
    assert!(app.day_col_rects.iter().all(|(d, _)| !crate::dates::is_weekend(*d)));
    assert!(h.query_by_label("周末读书").is_none());
    assert_eq!(note_editors(&h), 0);
    assert!(!app.history.can_undo());
    let saved = serde_json::to_vec(&app.data).unwrap();
    let restored: Data = serde_json::from_slice(&saved).unwrap();
    assert!(!restored.settings.show_weekends);
    assert_eq!(restored.days[&sat], original);
    h.get_by_label("显示周末").click();
    steps(&mut h, 3);
    assert_eq!(h.state().day_col_rects.len(), 14);
    assert!(h.query_by_label("周末读书").is_some());
    assert_eq!(note_editors(&h), 1);
}

#[test]
fn weekday_resize_friday_to_monday_counts_calendar_days() {
    let mut h = harness_with(|d| {
        d.settings.show_weekends = false;
        d.add_card(Loc::Day(date("2026-12-04")), "周五任务".into());
    });
    let friday = h.state().card_rects.iter().find(|(id, _)| *id == 5).unwrap().1;
    let monday = h.state().day_col_rects[5];
    assert_eq!(monday.0, date("2026-12-07"));
    let from = Pos2::new(friday.right() - 4.0, friday.center().y);
    let to = Pos2::new(monday.1.center().x, friday.center().y);
    drag_and_drop(&mut h, from, to);
    assert_eq!(h.state().data.card(5).unwrap().span_days(), 4);
    let bar = h.state().card_rects.iter().find(|(id, _)| *id == 5).unwrap().1;
    assert!((bar.width() - COL_W - crate::widgets::COL_STRIDE).abs() < 1.0);
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(5).unwrap().span_days(), 1);
    assert!(!h.state().data.settings.show_weekends);
}

#[test]
fn hidden_weekend_does_not_reserve_a_spanning_lane() {
    let h = harness_with(|d| {
        d.settings.show_weekends = false;
        for (start, title, span) in [
            ("2026-12-04", "周五至周日", 3),
            ("2026-12-05", "只有周末", 2),
            ("2026-12-05", "周六至周一", 3),
        ] {
            let id = d.add_card(Loc::Day(date(start)), title.into());
            d.card_mut(id).unwrap().span = span;
        }
    });
    let friday = h.get_by_label("周五至周日").rect();
    let monday = h.get_by_label("周六至周一").rect();
    assert_eq!(friday.top(), monday.top());
    assert!(friday.right() < monday.left());
    assert!(h.query_by_label("只有周末").is_none());
}

#[test]
fn weekend_search_reveals_only_the_matching_date_temporarily() {
    let mut h = harness_with(|d| {
        d.settings.show_weekends = false;
        d.days.entry(date("2026-12-06")).or_default().note = "周日看展".into();
    });
    search_for(&mut h, "看展");
    h.get_by_label_contains("周日看展").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("12月6日").is_some());
    assert!(h.query_by_label("12月5日").is_none());
    assert_eq!(note_editors(&h), 1);
    h.get_by_role_and_label(Role::Button, "✖").click();
    steps(&mut h, 3);
    assert!(h.query_by_label("12月6日").is_none());
    assert!(!h.state().data.settings.show_weekends);
}

#[test]
fn weekend_only_range_can_be_restored_in_place() {
    let mut h = build(|d| d.settings.show_weekends = false, |app| {
        app.start = date("2026-12-05");
        app.data.settings.num_days = 2;
    });
    assert!(h.state().day_col_rects.is_empty());
    h.get_by_role_and_label(Role::Button, "显示周末").click();
    steps(&mut h, 3);
    assert_eq!(h.state().day_col_rects.len(), 2);
    assert_eq!(h.state().start, date("2026-12-05"));
}

#[test]
fn weekday_week_buttons_move_five_columns() {
    let mut h = build(|d| d.settings.show_weekends = false, |app| {
        app.data.settings.num_days = 28;
    });
    h.get_by_role_and_label(Role::Button, "下一周 ›").click();
    steps(&mut h, 12);
    // egui leaves a small margin when aligning a column to the left edge.
    let first_full = h.state().day_col_rects.iter().find(|(_, r)| r.left() >= 0.0).unwrap();
    assert_eq!(first_full.0, date("2026-12-07"));
    h.get_by_role_and_label(Role::Button, "‹ 上一周").click();
    steps(&mut h, 12);
    assert!(h.state().days_scroll_x < 5.0);
}

// ----- dense calendars and weekend accounting ---------------------------------

#[test]
fn single_cards_fill_cross_day_gaps_without_overlapping_or_changing_order() {
    // Two bars end on Tuesday. The third starts on Tuesday in row 3 and
    // continues into Wednesday, leaving a two-row hole above it.
    let mut h = harness_with(|d| {
        for title in ["前一项", "前二项"] {
            let id = d.add_card(Loc::Day(date("2026-11-30")), title.into());
            d.card_mut(id).unwrap().span = 2;
        }
        let id = d.add_card(Loc::Day(date("2026-12-01")), "续到周三".into());
        d.card_mut(id).unwrap().span = 2;
        d.card_mut(3).unwrap().detail = "先确认议程".into();
        d.card_mut(4).unwrap().detail = "带水杯".into();
    });
    let rect = |h: &Harness<'_, App>, id| h.state().card_rects.iter().find(|(i, _)| *i == id).unwrap().1;
    assert!(rect(&h, 3).bottom() < rect(&h, 7).top());
    assert!(rect(&h, 4).top() > rect(&h, 7).bottom());
    assert_eq!(h.query_all_by_label("周会").count(), 1);
    let from = rect(&h, 4).center();
    let to = rect(&h, 3).center_top() + Vec2::new(0.0, 3.0);
    drag_and_drop(&mut h, from, to);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![4, 3]);
    assert!(rect(&h, 4).bottom() < rect(&h, 7).top());
    assert!(rect(&h, 3).top() > rect(&h, 7).bottom());
    ctrl(&mut h, Key::Z);
    assert_eq!(ids_on(&h, "2026-12-02"), vec![3, 4]);
}

#[test]
fn dense_spans_leave_space_and_overflow_items_open_in_the_editor() {
    let mut h = harness_with(|d| {
        for i in 0..20 {
            let id = d.add_card(Loc::Day(date("2026-12-02")), format!("并行项目{i}"));
            d.card_mut(id).unwrap().span = 2;
        }
        d.days.get_mut(&date("2026-12-02")).unwrap().note = "留出备注".into();
    });
    let col = h.state().day_col_rects[2].1;
    let first = h.get_by_label("周会").rect();
    let note = h.query_all_by_value("留出备注").next().unwrap().rect();
    assert!(col.contains_rect(first) && first.bottom() < note.top());
    assert!(col.contains_rect(note));
    assert!(!h.state().card_rects.iter().any(|(id, _)| *id == 24));
    let more = h.query_all_by_label_contains("项跨天任务").find(|n| col.contains(n.rect().center())).unwrap().rect();
    click_at(&mut h, more.center());
    steps(&mut h, 4);
    h.get_by_label_contains("并行项目6  ·").click();
    steps(&mut h, 3);
    assert_eq!(h.state().editing, Some(11));
    assert!(h.state().card_rects.iter().any(|(id, _)| *id == 11));
    assert_eq!(h.state().data.day_progress(date("2026-12-02"), date("2026-12-02")).1, 22);
}

#[test]
fn weekend_count_switch_and_card_override_are_independent_of_visibility() {
    use crate::model::WeekendWork;
    let mut h = harness_with(|d| {
        let id = d.add_card(Loc::Day(date("2026-12-04")), "跨周评审".into());
        d.card_mut(id).unwrap().span = 4;
    });
    assert!(badge(&h, "4 天").is_some());
    h.get_by_label("设置").click();
    steps(&mut h, 3);
    h.get_by_label("周末不工作").click();
    steps(&mut h, 3);
    assert!(h.state().data.settings.weekends_off);
    assert!(h.state().data.settings.show_weekends);
    assert!(badge(&h, "2 天").is_some());
    h.state_mut().settings_open = false;
    steps(&mut h, 2);
    open_card(&mut h, "跨周评审");
    for (label, choice, days) in [
        ("周六工作", Some(WeekendWork::Saturday), 3),
        ("周末工作", Some(WeekendWork::Both), 4),
        ("周末休息", Some(WeekendWork::Off), 2),
        ("跟随全局", None, 2),
    ] {
        h.get_by_label(label).click();
        steps(&mut h, 2);
        let card = h.state().data.card(5).unwrap();
        assert_eq!(card.weekend_work, choice);
        assert_eq!(card.span_days(), 4);
        assert!(badge(&h, &format!("{days} 天")).is_some());
    }
    let away = elsewhere(&h);
    click_at(&mut h, away);
    ctrl(&mut h, Key::Z);
    assert_eq!(h.state().data.card(5).unwrap().weekend_work, Some(WeekendWork::Off));
    assert!(h.state().data.settings.weekends_off);
}

#[test]
fn a_new_single_uses_the_hole_until_its_title_outgrows_it() {
    let mut h = harness_with(|d| {
        for start in ["2026-12-01", "2026-12-02"] {
            let id = d.add_card(Loc::Day(date(start)), start.into());
            d.card_mut(id).unwrap().span = 2;
        }
    });
    let plus = plus_button(&h, "12月3日");
    click_at(&mut h, plus.center());
    let id = h.state().editing.unwrap();
    let rect = |h: &Harness<'_, App>, id| h.state().card_rects.iter().find(|(i, _)| *i == id).unwrap().1;
    assert!(rect(&h, id).bottom() < rect(&h, 6).top());
    h.event(Event::Text("这个标题很长很长，应该换行并且自动挪到跨天任务条下面，不能和任务条重叠".into()));
    steps(&mut h, 4);
    assert!(rect(&h, id).top() > rect(&h, 6).bottom());
    assert_eq!(h.state().editing, Some(id));
}

#[test]
fn short_window_keeps_the_note_and_single_day_list_usable() {
    let mut h = harness_with(|d| {
        d.settings.pool_collapsed = true;
        for i in 0..18 {
            let id = d.add_card(Loc::Day(date("2026-12-02")), format!("重叠任务{i}"));
            d.card_mut(id).unwrap().span = 3;
        }
        d.days.get_mut(&date("2026-12-02")).unwrap().note = "第一条\n第二条\n第三条\n第四条".into();
    });
    h.set_size(Vec2::new(1396.0, 480.0));
    steps(&mut h, 8);
    let note = h.query_all_by_role(Role::MultilineTextInput).next().unwrap().rect();
    let single = h.get_by_label("周会").rect();
    assert!(single.bottom() < note.top());
    let pool = h.get_by_label("▲ 展开卡片栏").rect();
    assert!(note.bottom() < pool.top(), "{note:?} {pool:?} single: {single:?} col: {:?}, zones: {:?}", h.state().day_col_rects[2], h.state().overflow_zones);
    let n = h.state().card_rects.iter().filter(|(id, _)| *id >= 5).count();
    assert!((1..=3).contains(&n));
}
