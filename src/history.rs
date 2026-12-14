//! Undo / redo using whole-data snapshots (the data is small, so this is cheap
//! and can't get out of sync with the operations).

use std::time::{Duration, Instant};

use jiff::civil::Date;

use crate::model::Data;

const MAX_STEPS: usize = 100;
/// Edits of the same thing closer together than this are one undo step
/// (keystrokes in one text field, dragging around in a color picker).
const MERGE_WINDOW: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    /// Move, delete, new card, color… — always its own undo step.
    Discrete,
    /// Typing in a day's note.
    Note(Date),
    /// Typing in a card's title or detail.
    CardText(u64),
    /// Changing a card's color.
    CardColor(u64),
    /// Changing a card's multi-day span in the editor.
    CardSpan(u64),
    /// Changing a date column's color.
    DayColor(Date),
}

impl EditKind {
    fn mergeable(self) -> bool {
        !matches!(self, Self::Discrete)
    }
}

pub struct History {
    undo: Vec<Data>,
    redo: Vec<Data>,
    /// The data as of the last recorded change: what an undo of the next change restores.
    base: Data,
    last_text: Option<(EditKind, Instant)>,
}

impl History {
    pub fn new(data: &Data) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            base: data.clone(),
            last_text: None,
        }
    }

    /// Call after `data` was changed by an edit of `kind` (at most once per frame).
    pub fn record(&mut self, data: &Data, kind: EditKind, now: Instant) {
        let merge = kind.mergeable()
            && self
                .last_text
                .is_some_and(|(k, t)| k == kind && now.duration_since(t) < MERGE_WINDOW);
        if merge {
            self.base = data.clone();
        } else {
            self.undo.push(std::mem::replace(&mut self.base, data.clone()));
            if self.undo.len() > MAX_STEPS {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_text = kind.mergeable().then_some((kind, now));
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, data: &mut Data) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        let current = restore(data, prev);
        self.redo.push(current);
        self.base = data.clone();
        self.last_text = None;
        true
    }

    pub fn redo(&mut self, data: &mut Data) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = restore(data, next);
        self.undo.push(current);
        self.base = data.clone();
        self.last_text = None;
        true
    }
}

/// Replace `data` with `snapshot` but keep the current view settings
/// (how many days are shown is not something to undo). Returns the old data.
fn restore(data: &mut Data, snapshot: Data) -> Data {
    let settings = data.settings.clone();
    let old = std::mem::replace(data, snapshot);
    data.settings = settings;
    old
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Loc;

    fn titles(d: &Data) -> Vec<&str> {
        d.pool.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn undo_and_redo_discrete_edits() {
        let mut d = Data::default();
        let mut h = History::new(&d);
        let t = Instant::now();
        d.add_card(Loc::Pool, "a".into());
        h.record(&d, EditKind::Discrete, t);
        d.add_card(Loc::Pool, "b".into());
        h.record(&d, EditKind::Discrete, t);

        assert!(h.undo(&mut d));
        assert_eq!(titles(&d), ["a"]);
        assert!(h.undo(&mut d));
        assert!(titles(&d).is_empty());
        assert!(!h.undo(&mut d));
        assert!(h.redo(&mut d));
        assert!(h.redo(&mut d));
        assert_eq!(titles(&d), ["a", "b"]);
        assert!(!h.redo(&mut d));
    }

    #[test]
    fn typing_merges_into_one_step_until_a_pause() {
        let mut d = Data::default();
        let id = d.add_card(Loc::Pool, String::new());
        let mut h = History::new(&d);
        let t0 = Instant::now();
        for (i, s) in ["开", "开会", "开会了"].iter().enumerate() {
            d.card_mut(id).unwrap().title = (*s).into();
            h.record(&d, EditKind::CardText(id), t0 + Duration::from_millis(300 * i as u64));
        }
        // Pause, then type more: a new step.
        d.card_mut(id).unwrap().title = "开会了！".into();
        h.record(&d, EditKind::CardText(id), t0 + Duration::from_secs(5));

        assert!(h.undo(&mut d));
        assert_eq!(d.card(id).unwrap().title, "开会了");
        assert!(h.undo(&mut d));
        assert_eq!(d.card(id).unwrap().title, "");
        assert!(!h.can_undo());
    }

    #[test]
    fn different_fields_are_separate_steps() {
        let mut d = Data::default();
        let a = d.add_card(Loc::Pool, String::new());
        let mut h = History::new(&d);
        let t = Instant::now();
        d.card_mut(a).unwrap().title = "x".into();
        h.record(&d, EditKind::CardText(a), t);
        let day: Date = "2026-12-02".parse().unwrap();
        d.days.entry(day).or_default().note = "n".into();
        h.record(&d, EditKind::Note(day), t);
        assert!(h.undo(&mut d));
        assert_eq!(d.card(a).unwrap().title, "x");
    }

    #[test]
    fn new_edit_clears_redo_and_settings_are_kept() {
        let mut d = Data::default();
        let mut h = History::new(&d);
        let t = Instant::now();
        d.add_card(Loc::Pool, "a".into());
        h.record(&d, EditKind::Discrete, t);
        d.settings.num_days = 30; // not recorded: view setting
        assert!(h.undo(&mut d));
        assert_eq!(d.settings.num_days, 30);
        assert!(h.can_redo());
        d.add_card(Loc::Pool, "b".into());
        h.record(&d, EditKind::Discrete, t);
        assert!(!h.can_redo());
    }

    #[test]
    fn history_is_bounded() {
        let mut d = Data::default();
        let mut h = History::new(&d);
        let t = Instant::now();
        for i in 0..(MAX_STEPS + 20) {
            d.add_card(Loc::Pool, i.to_string());
            h.record(&d, EditKind::Discrete, t);
        }
        let mut n = 0;
        while h.undo(&mut d) {
            n += 1;
        }
        assert_eq!(n, MAX_STEPS);
        assert_eq!(d.pool.len(), 20);
    }
}
