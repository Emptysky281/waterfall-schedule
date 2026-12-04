//! Data model: cards, days, settings, and the operations on them. No UI code here.

use std::collections::BTreeMap;
use std::fmt;

use jiff::civil::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::dates;

// ----- colors -----------------------------------------------------------------

/// A card color. Saved as `"#rrggbb"`; older files stored an index into [`PRESETS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b])
    }

    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().strip_prefix('#')?;
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        Some(Self([byte(0)?, byte(2)?, byte(4)?]))
    }
}

pub const BLUE: Rgb = Rgb::new(66, 133, 244);
pub const GREEN: Rgb = Rgb::new(52, 168, 83);
pub const ORANGE: Rgb = Rgb::new(251, 140, 0);
pub const RED: Rgb = Rgb::new(234, 67, 53);
pub const PURPLE: Rgb = Rgb::new(142, 68, 173);
pub const TEAL: Rgb = Rgb::new(0, 172, 193);
pub const PINK: Rgb = Rgb::new(233, 30, 99);
pub const GRAY: Rgb = Rgb::new(120, 130, 140);
pub const YELLOW: Rgb = Rgb::new(240, 190, 20);
pub const BROWN: Rgb = Rgb::new(141, 102, 72);

/// Quick-pick colors. The first 8 are in the order older files used as indices.
pub const PRESETS: [(&str, Rgb); 10] = [
    ("蓝", BLUE),
    ("绿", GREEN),
    ("橙", ORANGE),
    ("红", RED),
    ("紫", PURPLE),
    ("青", TEAL),
    ("粉", PINK),
    ("灰", GRAY),
    ("黄", YELLOW),
    ("棕", BROWN),
];

impl Default for Rgb {
    fn default() -> Self {
        GRAY
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Rgb;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(r##"a color like "#4285f4", or a palette index"##)
            }
            fn visit_u64<E: serde::de::Error>(self, i: u64) -> Result<Rgb, E> {
                Ok(PRESETS[(i % 8) as usize].1)
            }
            fn visit_i64<E: serde::de::Error>(self, i: i64) -> Result<Rgb, E> {
                self.visit_u64(i.unsigned_abs())
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Rgb, E> {
                Rgb::parse(s).ok_or_else(|| E::custom(format!("invalid color {s:?}")))
            }
        }
        d.deserialize_any(V)
    }
}

/// Which color a newly created card gets, by where it is created.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorRules {
    pub today: Rgb,
    pub tomorrow: Rgb,
    /// The day after tomorrow and later.
    pub later: Rgb,
    /// Dates before today.
    pub past: Rgb,
    /// The card pool.
    pub pool: Rgb,
}

impl Default for ColorRules {
    fn default() -> Self {
        Self {
            today: YELLOW,
            tomorrow: BROWN,
            later: BLUE,
            past: GRAY,
            pool: PURPLE,
        }
    }
}

impl ColorRules {
    pub fn for_loc(&self, loc: Loc, today: Date) -> Rgb {
        match loc {
            Loc::Pool => self.pool,
            Loc::Day(d) if d < today => self.past,
            Loc::Day(d) if d == today => self.today,
            Loc::Day(d) if d == today.saturating_add(dates::days(1)) => self.tomorrow,
            Loc::Day(_) => self.later,
        }
    }
}

// ----- cards, days, data ---------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub color: Rgb,
    #[serde(default)]
    pub done: bool,
    /// 1 (highest) ..= 5 (lowest); `None` = no priority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
}

pub const PRIORITIES: std::ops::RangeInclusive<u8> = 1..=5;

impl Card {
    /// Case-insensitive match on title or detail. `query_lower` must already be lowercase.
    pub fn matches(&self, query_lower: &str) -> bool {
        query_lower.is_empty()
            || self.title.to_lowercase().contains(query_lower)
            || self.detail.to_lowercase().contains(query_lower)
    }

    pub fn display_title(&self) -> &str {
        let t = self.title.trim();
        if t.is_empty() { "（无标题）" } else { t }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Custom color of the whole date column; `None` = the normal look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
}

impl Day {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.note.is_empty() && self.color.is_none()
    }

    pub fn done_count(&self) -> usize {
        self.cards.iter().filter(|c| c.done).count()
    }
}

/// View settings (saved, but not part of undo).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub num_days: i64,
    pub pool_collapsed: bool,
    pub colors: ColorRules,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            num_days: 14,
            pool_collapsed: false,
            colors: ColorRules::default(),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub settings: Settings,
    /// Unassigned cards (the card pool at the bottom).
    #[serde(default)]
    pub pool: Vec<Card>,
    /// Cards and notes per date. Key serializes as "YYYY-MM-DD".
    #[serde(default)]
    pub days: BTreeMap<Date, Day>,
}

/// Where a card lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loc {
    Pool,
    Day(Date),
}

/// A global search result.
#[derive(Clone, Copy, Debug)]
pub enum Hit<'a> {
    Card(Loc, &'a Card),
    Note(Date, &'a str),
}

impl Data {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Repair what a hand-edited file could get wrong: ids and priorities.
    pub fn normalize(&mut self) {
        self.fix_next_id();
        let cards = self.pool.iter_mut().chain(self.days.values_mut().flat_map(|d| d.cards.iter_mut()));
        for card in cards {
            card.priority = card.priority.map(|p| p.clamp(*PRIORITIES.start(), *PRIORITIES.end()));
        }
    }

    /// Make sure `next_id` is above every id in the file (in case it was hand-edited).
    pub fn fix_next_id(&mut self) {
        let max = self
            .pool
            .iter()
            .chain(self.days.values().flat_map(|d| d.cards.iter()))
            .map(|c| c.id)
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(max);
    }

    pub fn list(&self, loc: Loc) -> &[Card] {
        match loc {
            Loc::Pool => &self.pool,
            Loc::Day(d) => self.days.get(&d).map(|day| day.cards.as_slice()).unwrap_or(&[]),
        }
    }

    pub fn list_mut(&mut self, loc: Loc) -> &mut Vec<Card> {
        match loc {
            Loc::Pool => &mut self.pool,
            Loc::Day(d) => &mut self.days.entry(d).or_default().cards,
        }
    }

    pub fn locate(&self, id: u64) -> Option<(Loc, usize)> {
        if let Some(i) = self.pool.iter().position(|c| c.id == id) {
            return Some((Loc::Pool, i));
        }
        self.days.iter().find_map(|(d, day)| {
            day.cards
                .iter()
                .position(|c| c.id == id)
                .map(|i| (Loc::Day(*d), i))
        })
    }

    pub fn card(&self, id: u64) -> Option<&Card> {
        let (loc, i) = self.locate(id)?;
        self.list(loc).get(i)
    }

    pub fn card_mut(&mut self, id: u64) -> Option<&mut Card> {
        let (loc, i) = self.locate(id)?;
        self.list_mut(loc).get_mut(i)
    }

    /// New card with the color the rules give for `loc`.
    pub fn new_card(&mut self, loc: Loc, title: String, today: Date) -> u64 {
        let color = self.settings.colors.for_loc(loc, today);
        self.add_card_with_color(loc, title, color)
    }

    /// New card with the default (gray) color (tests; the app uses [`Self::new_card`]).
    #[cfg(test)]
    pub fn add_card(&mut self, loc: Loc, title: String) -> u64 {
        self.add_card_with_color(loc, title, Rgb::default())
    }

    pub fn add_card_with_color(&mut self, loc: Loc, title: String, color: Rgb) -> u64 {
        let id = self.new_id();
        self.list_mut(loc).push(Card {
            id,
            title,
            detail: String::new(),
            color,
            done: false,
            priority: None,
        });
        id
    }

    /// Move a card so that it ends up before the element currently at `index`
    /// in the target list (`index >= len` means append). Returns true if anything changed.
    /// (The app moves cards with [`Self::move_cards`]; this single-card form is for tests.)
    #[cfg(test)]
    /// The card keeps its color.
    pub fn move_card(&mut self, id: u64, to: Loc, mut index: usize) -> bool {
        let Some((from, i)) = self.locate(id) else {
            return false;
        };
        if from == to {
            let len = self.list(to).len();
            if index == i || index == i + 1 || (index >= len && i + 1 == len) {
                return false;
            }
        }
        let card = self.list_mut(from).remove(i);
        if from == to && i < index {
            index -= 1;
        }
        let list = self.list_mut(to);
        let index = index.min(list.len());
        list.insert(index, card);
        true
    }

    /// Insert a copy of a card at `index` in `to` (Ctrl+drag). The copy is a new,
    /// not-yet-done occurrence with the same color. Returns the new card's id.
    pub fn copy_card(&mut self, id: u64, to: Loc, index: usize) -> Option<u64> {
        let mut copy = self.card(id)?.clone();
        copy.id = self.new_id();
        copy.done = false;
        let new_id = copy.id;
        let list = self.list_mut(to);
        let index = index.min(list.len());
        list.insert(index, copy);
        Some(new_id)
    }

    /// Exact copy placed right after the original.
    pub fn duplicate(&mut self, id: u64) -> Option<u64> {
        let (loc, i) = self.locate(id)?;
        let mut copy = self.list(loc)[i].clone();
        copy.id = self.new_id();
        let new_id = copy.id;
        self.list_mut(loc).insert(i + 1, copy);
        Some(new_id)
    }

    /// Card ids sorted by where they are shown: card pool first, then by date,
    /// each in list order. Unknown ids are dropped.
    pub fn in_display_order(&self, ids: &[u64]) -> Vec<u64> {
        let mut found: Vec<(u8, Date, usize, u64)> = ids
            .iter()
            .filter_map(|&id| {
                let (loc, i) = self.locate(id)?;
                Some(match loc {
                    Loc::Pool => (0, Date::default(), i, id),
                    Loc::Day(d) => (1, d, i, id),
                })
            })
            .collect();
        found.sort();
        found.dedup();
        found.into_iter().map(|(.., id)| id).collect()
    }

    /// Move several cards together so they end up, in display order, before the
    /// element currently at `index` in `to` (`index >= len` appends). Returns
    /// true if anything changed. Cards keep their colors.
    pub fn move_cards(&mut self, ids: &[u64], to: Loc, index: usize) -> bool {
        let ids = self.in_display_order(ids);
        if ids.is_empty() {
            return false;
        }
        let before = self.clone();
        // Cards taken out of `to` in front of `index` shift the insertion point.
        let target_before = self.list(to)[..index.min(self.list(to).len())]
            .iter()
            .filter(|c| ids.contains(&c.id))
            .count();
        let cards: Vec<Card> = ids.iter().filter_map(|&id| self.delete(id)).collect();
        let list = self.list_mut(to);
        let at = (index - target_before.min(index)).min(list.len());
        list.splice(at..at, cards);
        *self != before
    }

    /// Copy several cards (fresh, not-done occurrences) into `to` at `index`,
    /// in display order. Returns the new ids.
    pub fn copy_cards(&mut self, ids: &[u64], to: Loc, index: usize) -> Vec<u64> {
        let mut new_ids = Vec::new();
        for (k, id) in self.in_display_order(ids).into_iter().enumerate() {
            if let Some(new_id) = self.copy_card(id, to, index.saturating_add(k)) {
                new_ids.push(new_id);
            }
        }
        new_ids
    }

    /// An exact copy of each card, right after its original. Returns the new ids.
    pub fn duplicate_cards(&mut self, ids: &[u64]) -> Vec<u64> {
        self.in_display_order(ids)
            .into_iter()
            .filter_map(|id| self.duplicate(id))
            .collect()
    }

    /// Delete several cards. Returns how many were deleted.
    pub fn delete_cards(&mut self, ids: &[u64]) -> usize {
        ids.iter().filter(|&&id| self.delete(id).is_some()).count()
    }

    pub fn delete(&mut self, id: u64) -> Option<Card> {
        let (loc, i) = self.locate(id)?;
        Some(self.list_mut(loc).remove(i))
    }

    /// Drop dates that have neither cards nor notes, so the file stays small.
    pub fn prune(&mut self) {
        self.days.retain(|_, d| !d.is_empty());
    }

    /// Unfinished cards on dates before `today`.
    pub fn overdue_count(&self, today: Date) -> usize {
        self.days
            .range(..today)
            .map(|(_, d)| d.cards.len() - d.done_count())
            .sum()
    }

    /// Move every unfinished card dated before `today` to the end of today,
    /// oldest first. Done cards stay where they are. Returns how many moved.
    pub fn roll_over_overdue(&mut self, today: Date) -> usize {
        let mut moved = Vec::new();
        for (_, day) in self.days.range_mut(..today) {
            let (done, open): (Vec<Card>, Vec<Card>) =
                std::mem::take(&mut day.cards).into_iter().partition(|c| c.done);
            day.cards = done;
            moved.extend(open);
        }
        let n = moved.len();
        if n > 0 {
            self.list_mut(Loc::Day(today)).extend(moved);
        }
        n
    }

    /// Everything matching the (lowercase) query: card titles and details, notes,
    /// and dates ("12月3日", "周三", "2026-12-03" … match everything on that day).
    /// Pool cards first, then by date (cards, then the note).
    pub fn search_all(&self, query_lower: &str) -> Vec<Hit<'_>> {
        if query_lower.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<Hit<'_>> = self
            .pool
            .iter()
            .filter(|c| c.matches(query_lower))
            .map(|c| Hit::Card(Loc::Pool, c))
            .collect();
        for (date, day) in &self.days {
            let date_hit = dates::search_text(*date).contains(query_lower);
            for card in &day.cards {
                if date_hit || card.matches(query_lower) {
                    hits.push(Hit::Card(Loc::Day(*date), card));
                }
            }
            if !day.note.is_empty() && (date_hit || day.note.to_lowercase().contains(query_lower)) {
                hits.push(Hit::Note(*date, &day.note));
            }
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> Date {
        s.parse().unwrap()
    }

    fn ids(list: &[Card]) -> Vec<u64> {
        list.iter().map(|c| c.id).collect()
    }

    fn sample() -> Data {
        let mut d = Data::default();
        for t in ["a", "b", "c"] {
            d.add_card(Loc::Pool, t.into());
        }
        d
    }

    #[test]
    fn move_pool_to_day_and_back() {
        let mut d = sample();
        d.card_mut(2).unwrap().color = BROWN;
        let day = Loc::Day(date("2026-12-02"));
        assert!(d.move_card(2, day, 0));
        assert_eq!(ids(&d.pool), vec![1, 3]);
        assert_eq!(d.locate(2), Some((day, 0)));
        assert_eq!(d.card(2).unwrap().color, BROWN, "moving keeps the color");
        assert!(d.move_card(2, Loc::Pool, usize::MAX));
        assert_eq!(ids(&d.pool), vec![1, 3, 2]);
    }

    #[test]
    fn reorder_within_list() {
        let mut d = sample();
        assert!(d.move_card(1, Loc::Pool, 3));
        assert_eq!(ids(&d.pool), vec![2, 3, 1]);
        assert!(d.move_card(1, Loc::Pool, 0));
        assert_eq!(ids(&d.pool), vec![1, 2, 3]);
        // Dropping just before or just after itself is a no-op.
        assert!(!d.move_card(2, Loc::Pool, 1));
        assert!(!d.move_card(2, Loc::Pool, 2));
        assert!(!d.move_card(3, Loc::Pool, usize::MAX));
        assert_eq!(ids(&d.pool), vec![1, 2, 3]);
        assert!(d.move_card(2, Loc::Pool, 3));
        assert_eq!(ids(&d.pool), vec![1, 3, 2]);
    }

    #[test]
    fn move_between_days() {
        let mut d = sample();
        let a = Loc::Day(date("2026-12-01"));
        let b = Loc::Day(date("2026-12-05"));
        d.move_card(1, a, 0);
        d.move_card(2, a, 9);
        d.move_card(3, b, 0);
        assert!(d.move_card(1, b, 0));
        assert_eq!(ids(d.list(a)), vec![2]);
        assert_eq!(ids(d.list(b)), vec![1, 3]);
    }

    #[test]
    fn duplicate_and_delete() {
        let mut d = sample();
        d.card_mut(2).unwrap().done = true;
        let new_id = d.duplicate(2).unwrap();
        assert_eq!(new_id, 4);
        assert_eq!(ids(&d.pool), vec![1, 2, 4, 3]);
        assert_eq!(d.card(4).unwrap().title, "b");
        assert!(d.card(4).unwrap().done, "duplicate is an exact copy");
        assert_eq!(d.delete(2).unwrap().title, "b");
        assert_eq!(ids(&d.pool), vec![1, 4, 3]);
        assert!(d.delete(2).is_none());
    }

    #[test]
    fn copy_card_is_a_fresh_occurrence() {
        let mut d = sample();
        d.card_mut(1).unwrap().done = true;
        d.card_mut(1).unwrap().color = TEAL;
        let day = Loc::Day(date("2026-12-03"));
        let new_id = d.copy_card(1, day, 0).unwrap();
        assert_eq!(ids(&d.pool), vec![1, 2, 3], "original stays");
        let copy = d.card(new_id).unwrap();
        assert_eq!(copy.title, "a");
        assert_eq!(copy.color, TEAL);
        assert!(!copy.done);
        assert_eq!(d.locate(new_id), Some((day, 0)));
    }

    #[test]
    fn color_rules_for_new_cards() {
        let mut d = Data::default();
        let today = date("2026-12-02");
        let color_of = |d: &mut Data, loc| {
            let id = d.new_card(loc, String::new(), today);
            d.card(id).unwrap().color
        };
        assert_eq!(color_of(&mut d, Loc::Day(today)), YELLOW);
        assert_eq!(color_of(&mut d, Loc::Day(date("2026-12-03"))), BROWN);
        assert_eq!(color_of(&mut d, Loc::Day(date("2026-12-04"))), BLUE);
        assert_eq!(color_of(&mut d, Loc::Day(date("2027-03-01"))), BLUE);
        assert_eq!(color_of(&mut d, Loc::Day(date("2026-11-30"))), GRAY);
        assert_eq!(color_of(&mut d, Loc::Pool), PURPLE);

        d.settings.colors.tomorrow = Rgb::new(1, 2, 3);
        assert_eq!(color_of(&mut d, Loc::Day(date("2026-12-03"))), Rgb::new(1, 2, 3));
    }

    #[test]
    fn colors_save_as_hex_and_old_indices_still_load() {
        assert_eq!(Rgb::new(66, 133, 244).hex(), "#4285f4");
        assert_eq!(Rgb::parse("#4285F4"), Some(BLUE));
        assert_eq!(Rgb::parse("4285f4"), None);
        assert_eq!(Rgb::parse("#12345"), None);
        assert_eq!(Rgb::parse("#gg0000"), None);

        let old = r#"{"id":1,"title":"x","color":3}"#;
        assert_eq!(serde_json::from_str::<Card>(old).unwrap().color, RED);
        let new = r##"{"id":1,"title":"x","color":"#8d6648"}"##;
        assert_eq!(serde_json::from_str::<Card>(new).unwrap().color, BROWN);
        let none = r#"{"id":1,"title":"x"}"#;
        assert_eq!(serde_json::from_str::<Card>(none).unwrap().color, GRAY);
        assert!(serde_json::from_str::<Card>(r#"{"id":1,"title":"x","color":"red"}"#).is_err());

        let json = serde_json::to_string(&Card {
            id: 1,
            title: "x".into(),
            detail: String::new(),
            color: YELLOW,
            done: false,
            priority: None,
        })
        .unwrap();
        assert!(json.contains(r##""color":"#f0be14""##), "{json}");
    }

    #[test]
    fn group_moves_keep_display_order() {
        let mut d = sample(); // pool: 1 2 3
        let mon = Loc::Day(date("2026-11-30"));
        let tue = Loc::Day(date("2026-12-01"));
        let x = d.add_card(mon, "x".into()); // 4
        let y = d.add_card(tue, "y".into()); // 5
        // Selected in a random order: moved in display order (pool, then by date).
        assert!(d.move_cards(&[y, 3, 1], tue, 0));
        assert_eq!(ids(d.list(tue)), vec![1, 3, y]);
        assert_eq!(ids(&d.pool), vec![2]);
        assert_eq!(ids(d.list(mon)), vec![x]);

        // Within the same list: the index counts positions before the move.
        // tue = [1, 3, y, z]; move 1 and 3 in front of z (index 3).
        let z = d.add_card(tue, "z".into());
        assert!(d.move_cards(&[1, 3], tue, 3));
        assert_eq!(ids(d.list(tue)), vec![y, 1, 3, z]);
        // Dropping them where they already are changes nothing.
        assert!(!d.move_cards(&[1, 3], tue, 1));
        assert!(!d.move_cards(&[], tue, 0));
    }

    #[test]
    fn group_copy_duplicate_and_delete() {
        let mut d = sample();
        let day = Loc::Day(date("2026-12-03"));
        d.card_mut(3).unwrap().done = true;
        let copies = d.copy_cards(&[3, 1], day, 0);
        assert_eq!(copies, vec![4, 5]);
        assert_eq!(ids(d.list(day)), vec![4, 5]);
        assert_eq!((d.card(4).unwrap().title.as_str(), d.card(5).unwrap().title.as_str()), ("a", "c"));
        assert!(!d.card(5).unwrap().done, "copies start not done");
        assert_eq!(ids(&d.pool), vec![1, 2, 3], "originals stay");

        let dups = d.duplicate_cards(&[3, 1]);
        assert_eq!(dups, vec![6, 7]);
        assert_eq!(ids(&d.pool), vec![1, 6, 2, 3, 7], "each copy right after its original");

        assert_eq!(d.delete_cards(&[6, 7, 99]), 2);
        assert_eq!(ids(&d.pool), vec![1, 2, 3]);
    }

    #[test]
    fn priority_survives_moves_copies_and_saving() {
        let mut d = sample();
        let day = Loc::Day(date("2026-12-03"));
        d.card_mut(1).unwrap().priority = Some(2);
        d.move_card(1, day, 0);
        assert_eq!(d.card(1).unwrap().priority, Some(2));
        d.move_card(1, Loc::Pool, usize::MAX); // back to the card pool
        assert_eq!(d.card(1).unwrap().priority, Some(2));
        let copy = d.copy_card(1, day, 0).unwrap();
        assert_eq!(d.card(copy).unwrap().priority, Some(2));
        let dup = d.duplicate(1).unwrap();
        assert_eq!(d.card(dup).unwrap().priority, Some(2));

        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains(r#""priority":2"#));
        assert_eq!(json.matches("priority").count(), 3, "unset priorities are not written");
        let back: Data = serde_json::from_str(&json).unwrap();
        assert_eq!(back.card(1).unwrap().priority, Some(2));
        assert_eq!(back.card(2).unwrap().priority, None);
    }

    #[test]
    fn hand_edited_priorities_are_clamped() {
        let json = r#"{"pool":[{"id":1,"title":"a","priority":0},{"id":2,"title":"b","priority":9},
                                {"id":3,"title":"c","priority":4}]}"#;
        let mut d: Data = serde_json::from_str(json).unwrap();
        d.normalize();
        let p: Vec<_> = d.pool.iter().map(|c| c.priority).collect();
        assert_eq!(p, [Some(1), Some(5), Some(4)]);
        assert_eq!(d.next_id, 3);
    }

    #[test]
    fn roll_over_moves_only_unfinished_past_cards() {
        let mut d = sample();
        let today = date("2026-12-02");
        d.move_card(1, Loc::Day(date("2026-11-28")), 0);
        d.move_card(2, Loc::Day(date("2026-12-01")), 0);
        d.move_card(3, Loc::Day(date("2026-12-01")), 9);
        d.card_mut(3).unwrap().done = true;
        let t = d.add_card(Loc::Day(today), "today".into());
        let f = d.add_card(Loc::Day(date("2026-12-09")), "future".into());

        assert_eq!(d.overdue_count(today), 2);
        assert_eq!(d.roll_over_overdue(today), 2);
        assert_eq!(ids(d.list(Loc::Day(today))), vec![t, 1, 2], "oldest first, after today's");
        assert_eq!(ids(d.list(Loc::Day(date("2026-12-01")))), vec![3], "done card stays");
        assert_eq!(ids(d.list(Loc::Day(date("2026-12-09")))), vec![f]);
        assert_eq!(d.overdue_count(today), 0);
        assert_eq!(d.roll_over_overdue(today), 0);
    }

    #[test]
    fn search_covers_cards_notes_and_dates() {
        let mut d = sample();
        d.card_mut(3).unwrap().detail = "Alpha 会议".into();
        let dec1 = date("2026-12-01");
        let dec3 = date("2026-12-03");
        d.add_card(Loc::Day(dec1), "ALPHA plan".into()); // 4
        d.add_card(Loc::Day(dec3), "健身".into()); // 5
        d.days.get_mut(&dec3).unwrap().note = "带 alpha 资料".into();
        d.days.entry(date("2026-12-04")).or_default().note = "交周报".into();

        let ids_of = |hits: Vec<Hit<'_>>| -> Vec<String> {
            hits.iter()
                .map(|h| match h {
                    Hit::Card(_, c) => format!("card{}", c.id),
                    Hit::Note(d, _) => format!("note{d}"),
                })
                .collect()
        };
        // Title / detail / note text, case-insensitive; pool first, then by date.
        assert_eq!(
            ids_of(d.search_all("alpha")),
            ["card3", "card4", "note2026-12-03"]
        );
        assert_eq!(ids_of(d.search_all("周报")), ["note2026-12-04"]);
        // Dates match everything on that day.
        assert_eq!(ids_of(d.search_all("12月3日")), ["card5", "note2026-12-03"]);
        assert_eq!(ids_of(d.search_all("2026-12-01")), ["card4"]);
        assert_eq!(ids_of(d.search_all("周四")), ["card5", "note2026-12-03"]);
        assert!(d.search_all("zzz").is_empty());
        assert!(d.search_all("").is_empty());
    }

    #[test]
    fn json_roundtrip_and_prune() {
        let mut d = sample();
        let day = date("2026-12-02");
        d.move_card(1, Loc::Day(day), 0);
        d.days.entry(date("2026-12-03")).or_default().note = "开会".into();
        d.days.entry(date("2026-12-04")).or_default(); // empty -> pruned
        d.days.entry(date("2026-12-05")).or_default().color = Some(PINK); // color only: kept
        d.settings.pool_collapsed = true;
        d.settings.colors.later = TEAL;
        d.prune();
        let json = serde_json::to_string_pretty(&d).unwrap();
        assert!(json.contains("\"2026-12-02\""));
        assert!(!json.contains("2026-12-04"));
        assert!(json.contains("\"2026-12-05\""));
        assert!(json.contains("#e91e63"));

        let mut back: Data = serde_json::from_str(&json).unwrap();
        back.fix_next_id();
        assert_eq!(back, d);
        assert_eq!(back.new_id(), 4);
    }

    #[test]
    fn old_files_without_new_fields_still_load() {
        let json = r#"{"settings":{"num_days":21},"pool":[{"id":7,"title":"x","color":1}],
                       "days":{"2026-12-01":{"note":"n"}}}"#;
        let mut d: Data = serde_json::from_str(json).unwrap();
        d.fix_next_id();
        assert_eq!(d.settings.num_days, 21);
        assert!(!d.settings.pool_collapsed);
        assert_eq!(d.settings.colors, ColorRules::default());
        assert_eq!(d.pool[0].color, GREEN);
        assert_eq!(d.new_id(), 8);
        assert_eq!(d.days[&date("2026-12-01")].note, "n");
    }
}
