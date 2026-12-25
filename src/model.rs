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

/// Which weekend days count toward a multi-day task. Independent of column visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeekendWork {
    Off,
    Saturday,
    Both,
}

impl WeekendWork {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "周末休息",
            Self::Saturday => "周六工作",
            Self::Both => "周末工作",
        }
    }

    fn counts(self, date: Date) -> bool {
        use jiff::civil::Weekday;
        match date.weekday() {
            Weekday::Saturday => self != Self::Off,
            Weekday::Sunday => self == Self::Both,
            _ => true,
        }
    }
}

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
    /// How many days this card spans (`1` = single day, the default).
    #[serde(default = "default_span", skip_serializing_if = "is_single_day")]
    pub span: u16,
    /// None inherits the current global setting, including for old schedules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekend_work: Option<WeekendWork>,
}

pub const PRIORITIES: std::ops::RangeInclusive<u8> = 1..=5;
pub const MAX_SPAN: u16 = 62;

fn default_span() -> u16 {
    1
}

fn is_single_day(span: &u16) -> bool {
    *span <= 1
}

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

    pub fn span_days(&self) -> u16 {
        self.span.clamp(1, MAX_SPAN)
    }

    pub fn is_multi_day(&self) -> bool {
        self.span_days() > 1
    }

    /// Calendar bounds are fixed. Single-day appointments always count, even on weekends.
    pub fn counted_days(&self, start: Date, default: WeekendWork) -> u16 {
        let span = self.span_days();
        let policy = self.weekend_work.unwrap_or(default);
        if span == 1 || policy == WeekendWork::Both {
            return span;
        }
        (0..span)
            .filter(|&i| policy.counts(start.saturating_add(dates::days(i64::from(i)))))
            .count() as u16
    }

    pub fn duration_text(&self, start: Date, default: WeekendWork) -> String {
        let count = self.counted_days(start, default);
        if count == self.span_days() {
            format!("{count}天")
        } else {
            format!("计入{count}天 / 跨{}天", self.span_days())
        }
    }

    /// Last date covered by this card when it starts on `start`.
    pub fn end_date(&self, start: Date) -> Date {
        start.saturating_add(dates::days(i64::from(self.span_days() - 1)))
    }

    /// Does this card (starting on `start`) cover `day`?
    pub fn covers(&self, start: Date, day: Date) -> bool {
        day >= start && day <= self.end_date(start)
    }

    /// A card is overdue only after its *last* covered day has passed.
    pub fn is_overdue(&self, start: Date, today: Date) -> bool {
        !self.done && self.end_date(start) < today
    }

    /// Does any date covered by this card match `query_lower`?
    pub fn matches_date(&self, start: Date, query_lower: &str) -> bool {
        (0..i64::from(self.span_days()))
            .any(|offset| dates::search_text(start.saturating_add(dates::days(offset))).contains(query_lower))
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
}

/// View settings (saved, but not part of undo).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub num_days: i64,
    /// User-chosen first day of the date range; `None` follows this week's Monday.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Date>,
    pub show_weekends: bool,
    pub weekends_off: bool,
    pub pool_collapsed: bool,
    pub colors: ColorRules,
}

impl Settings {
    pub fn weekend_work(&self) -> WeekendWork {
        if self.weekends_off { WeekendWork::Off } else { WeekendWork::Both }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            num_days: 14,
            start: None,
            show_weekends: true,
            weekends_off: false,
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

/// A multi-day card laid out into a horizontal lane across `[vis_start, vis_end]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanEntry {
    pub id: u64,
    pub start: Date,
    pub end: Date,
    pub vis_start: Date,
    pub vis_end: Date,
    pub lane: usize,
}

impl Data {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Repair what a hand-edited file could get wrong: ids, priorities, spans.
    pub fn normalize(&mut self) {
        self.fix_next_id();
        let cards = self.pool.iter_mut().chain(self.days.values_mut().flat_map(|d| d.cards.iter_mut()));
        for card in cards {
            card.priority = card.priority.map(|p| p.clamp(*PRIORITIES.start(), *PRIORITIES.end()));
            card.span = card.span.clamp(1, MAX_SPAN);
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
            span: 1,
            weekend_work: None,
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

    /// Unfinished cards whose last covered day is before `today`.
    pub fn overdue_count(&self, today: Date) -> usize {
        self.days
            .range(..today)
            .flat_map(|(date, d)| d.cards.iter().filter(move |c| c.is_overdue(*date, today)))
            .count()
    }

    /// Move every overdue unfinished card (last covered day before `today`) to the
    /// end of today, oldest first. Multi-day cards still spanning into today or
    /// later are *not* overdue and stay where they are. Returns how many moved.
    pub fn roll_over_overdue(&mut self, today: Date) -> usize {
        let mut moved = Vec::new();
        for (date, day) in self.days.range_mut(..today) {
            let start = *date;
            let (keep, overdue): (Vec<Card>, Vec<Card>) = std::mem::take(&mut day.cards)
                .into_iter()
                .partition(|c| !c.is_overdue(start, today));
            day.cards = keep;
            moved.extend(overdue);
        }
        let n = moved.len();
        if n > 0 {
            self.list_mut(Loc::Day(today)).extend(moved);
        }
        n
    }

    /// Progress of all cards active on `date` (including multi-day cards starting
    /// earlier and covering `date`): `(done, total, has_overdue)`.
    pub fn day_progress(&self, date: Date, today: Date) -> (usize, usize, bool) {
        let (mut done, mut total, mut has_overdue) = (0, 0, false);
        let default = self.settings.weekend_work();
        for (&start, day) in self.days.range(..=date) {
            for card in &day.cards {
                if card.covers(start, date)
                    && (!card.is_multi_day() || card.weekend_work.unwrap_or(default).counts(date))
                {
                    total += 1;
                    done += usize::from(card.done);
                    has_overdue |= card.is_overdue(start, today);
                }
            }
        }
        (done, total, has_overdue)
    }

    /// Pack only the portions of multi-day cards that cover a displayed column.
    pub fn spanning_cards(&self, columns: &[Date]) -> Vec<SpanEntry> {
        let (Some(&first), Some(&last)) = (columns.first(), columns.last()) else {
            return Vec::new();
        };
        let mut raw: Vec<(Date, Date, u64)> = Vec::new();
        for (&start, day) in self.days.range(..=last) {
            for card in &day.cards {
                if card.is_multi_day() {
                    let end = card.end_date(start);
                    if end >= first {
                        raw.push((start, end, card.id));
                    }
                }
            }
        }
        // Earliest start first; ties broken by longest span, then id.
        raw.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));

        let mut lane_ends: Vec<Date> = Vec::new();
        let mut entries = Vec::with_capacity(raw.len());
        for (start, end, id) in raw {
            // Clip before packing: two cards overlapping only on a hidden weekend
            // can share a lane, and weekend-only cards take no space at all.
            let left = columns.partition_point(|&d| d < start);
            let right = columns.partition_point(|&d| d <= end);
            if left == right {
                continue;
            }
            let vis_start = columns[left];
            let vis_end = columns[right - 1];
            let lane = match lane_ends.iter().position(|&le| le < vis_start) {
                Some(i) => {
                    lane_ends[i] = vis_end;
                    i
                }
                None => {
                    lane_ends.push(vis_end);
                    lane_ends.len() - 1
                }
            };
            entries.push(SpanEntry {
                id,
                start,
                end,
                vis_start,
                vis_end,
                lane,
            });
        }
        entries
    }

    /// Everything matching the (lowercase) query: card titles and details, notes,
    /// and dates ("12月3日", "周三", "2026-12-03" … match everything on that day,
    /// including multi-day cards covering that day).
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
                if date_hit || card.matches(query_lower) || (card.is_multi_day() && card.matches_date(*date, query_lower)) {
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
            span: 1,
            weekend_work: None,
        })
        .unwrap();
        assert!(json.contains(r##""color":"#f0be14""##), "{json}");
        assert!(!json.contains("span"), "default single-day span omitted: {json}");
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
        assert!(d.settings.show_weekends);
        assert!(!d.settings.pool_collapsed);
        assert_eq!(d.settings.colors, ColorRules::default());
        assert_eq!(d.pool[0].color, GREEN);
        assert_eq!(d.pool[0].span_days(), 1);
        assert_eq!(d.new_id(), 8);
        assert_eq!(d.days[&date("2026-12-01")].note, "n");
    }

    #[test]
    fn multi_day_overdue_progress_lanes_and_search() {
        let mut d = Data::default();
        // Multi-day card spanning Dec 1..=Dec 3 (3 days), not done.
        let ongoing = d.add_card(Loc::Day(date("2026-12-01")), "冲刺开发".into());
        d.card_mut(ongoing).unwrap().span = 3;
        // Multi-day card spanning Nov 29..=Dec 1 (3 days), not done -> overdue on Dec 2.
        let past_span = d.add_card(Loc::Day(date("2026-11-29")), "前期调研".into());
        d.card_mut(past_span).unwrap().span = 3;
        // Overlapping multi-day card Dec 2..=Dec 4 -> must get a separate lane from `ongoing`.
        let overlap = d.add_card(Loc::Day(date("2026-12-02")), "联调".into());
        d.card_mut(overlap).unwrap().span = 3;
        // Single-day card on Dec 2 (done).
        let single = d.add_card(Loc::Day(date("2026-12-02")), "晨会".into());
        d.card_mut(single).unwrap().done = true;

        let today = date("2026-12-02");
        assert!(!d.card(ongoing).unwrap().is_overdue(date("2026-12-01"), today));
        assert!(d.card(past_span).unwrap().is_overdue(date("2026-11-29"), today));
        assert_eq!(d.overdue_count(today), 1, "only past_span is overdue on Dec 2");

        // Dec 1 has past_span (overdue) and ongoing (not overdue).
        assert_eq!(d.day_progress(date("2026-12-01"), today), (0, 2, true));
        // Dec 2 has ongoing, overlap, and single (done); none are overdue.
        assert_eq!(d.day_progress(date("2026-12-02"), today), (1, 3, false));

        // Lane packing across [Dec 1, Dec 3]: past_span (vis Dec 1..1) and overlap (vis Dec 2..3)
        // can share a lane; ongoing (vis Dec 1..3) needs its own lane.
        let lanes = d.spanning_cards(&[date("2026-12-01"), today, date("2026-12-03")]);
        assert_eq!(lanes.len(), 3);
        let lane_of = |id: u64| lanes.iter().find(|e| e.id == id).unwrap();
        assert_eq!(lane_of(past_span).vis_start, date("2026-12-01"));
        assert_eq!(lane_of(past_span).start, date("2026-11-29"));
        assert_eq!(lane_of(overlap).vis_end, date("2026-12-03"));
        assert_eq!(lane_of(overlap).end, date("2026-12-04"));
        assert_ne!(lane_of(ongoing).lane, lane_of(overlap).lane);
        assert_ne!(lane_of(past_span).lane, lane_of(ongoing).lane);

        // Searching an intermediate date ("12月2日") finds `ongoing` even though it starts on Dec 1.
        let hit_ids: Vec<u64> = d
            .search_all("12月2日")
            .into_iter()
            .filter_map(|h| match h {
                Hit::Card(_, c) => Some(c.id),
                _ => None,
            })
            .collect();
        assert!(hit_ids.contains(&ongoing), "{hit_ids:?}");
        assert!(hit_ids.contains(&overlap), "{hit_ids:?}");
        assert!(hit_ids.contains(&single), "{hit_ids:?}");

        // Roll over overdue: moves `past_span` to today (keeping span=3), leaves `ongoing` on Dec 1!
        assert_eq!(d.roll_over_overdue(today), 1);
        assert_eq!(d.locate(ongoing).unwrap().0, Loc::Day(date("2026-12-01")));
        assert_eq!(d.locate(past_span).unwrap().0, Loc::Day(today));
        assert_eq!(d.card(past_span).unwrap().span_days(), 3);

        // Hand-edited span = 0 or huge gets normalized into 1..=MAX_SPAN.
        d.card_mut(ongoing).unwrap().span = 0;
        d.card_mut(overlap).unwrap().span = 999;
        d.normalize();
        assert_eq!(d.card(ongoing).unwrap().span, 1);
        assert_eq!(d.card(overlap).unwrap().span, MAX_SPAN);
    }

    #[test]
    fn workday_counts_preserve_bounds_and_single_day_weekend_plans() {
        let mut d = Data::default();
        let fri = date("2026-12-25");
        let sat = date("2026-12-26");
        let sun = date("2026-12-27");
        let mon = date("2026-12-28");
        let id = d.add_card(Loc::Day(fri), "评审".into());
        d.card_mut(id).unwrap().span = 4;
        let single = d.add_card(Loc::Day(sat), "聚餐".into());
        d.card_mut(single).unwrap().done = true;
        assert_eq!(d.card(id).unwrap().counted_days(fri, d.settings.weekend_work()), 4);
        d.settings.weekends_off = true;
        for show in [true, false] {
            d.settings.show_weekends = show;
            for (policy, count, saturday, sunday) in [
                (None, 2, 1, 0),
                (Some(WeekendWork::Off), 2, 1, 0),
                (Some(WeekendWork::Saturday), 3, 2, 0),
                (Some(WeekendWork::Both), 4, 2, 1),
            ] {
                d.card_mut(id).unwrap().weekend_work = policy;
                let card = d.card(id).unwrap();
                assert_eq!(card.counted_days(fri, d.settings.weekend_work()), count);
                assert_eq!(card.end_date(fri), mon);
                assert!(!card.is_overdue(fri, mon));
                assert_eq!(d.day_progress(sat, fri), (1, saturday, false));
                assert_eq!(d.day_progress(sun, fri), (0, sunday, false));
                assert_eq!(d.day_progress(mon, fri), (0, 1, false));
            }
        }
        let card = d.card_mut(id).unwrap();
        card.weekend_work = None;
        card.span = 2;
        assert_eq!(card.counted_days(sat, WeekendWork::Off), 0);
        card.span = 14;
        assert_eq!(card.counted_days(fri, WeekendWork::Off), 10);
        assert_eq!(card.counted_days(fri, WeekendWork::Saturday), 12);
    }

    #[test]
    fn weekend_override_roundtrips_and_survives_moves_and_copies() {
        let mut d: Data = serde_json::from_str(r#"{"settings":{"show_weekends":false},"pool":[{"id":1,"title":"旧数据","span":4}]}"#).unwrap();
        d.normalize();
        assert!(!d.settings.weekends_off);
        assert_eq!(d.card(1).unwrap().weekend_work, None);
        d.settings.weekends_off = true;
        d.card_mut(1).unwrap().weekend_work = Some(WeekendWork::Saturday);
        let fri = date("2026-12-25");
        d.move_cards(&[1], Loc::Day(fri), 0);
        let id = d.copy_card(1, Loc::Day(fri), 1).unwrap();
        let saved: Data = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(saved, d);
        assert_eq!(saved.card(id).unwrap().weekend_work, Some(WeekendWork::Saturday));
        let report = crate::export::markdown(&saved, fri, date("2026-12-28"));
        assert_eq!(report.matches("计入3天 / 跨4天").count(), 2);
    }
}
