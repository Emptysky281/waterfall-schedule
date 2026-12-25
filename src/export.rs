//! Export a date range as Markdown (e.g. for a weekly report).

use std::fmt::Write as _;

use jiff::civil::Date;

use crate::dates::{month_day, month_day_weekday};
use crate::model::{Card, Data, WeekendWork};

fn write_card(out: &mut String, card: &Card, start: Date, default: WeekendWork) {
    let check = if card.done { 'x' } else { ' ' };
    let priority = card.priority.map(|p| format!("[P{p}] ")).unwrap_or_default();
    let span = if card.is_multi_day() {
        format!(
            "（{}–{}，{}）",
            month_day(start),
            month_day(card.end_date(start)),
            card.duration_text(start, default)
        )
    } else {
        String::new()
    };
    let _ = writeln!(out, "- [{check}] {priority}{}{span}", card.display_title());
    for line in card.detail.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let _ = writeln!(out, "  - {line}");
    }
}

/// Markdown for every day in `from..=to` that has cards or a note.
pub fn markdown(data: &Data, from: Date, to: Date) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 日程 {from} ~ {to}\n");
    let (mut total, mut done) = (0, 0);

    // Multi-day cards that started before `from` and still reach into `from..=to`.
    let carried: Vec<(Date, &Card)> = data
        .days
        .range(..from)
        .flat_map(|(&start, day)| {
            day.cards
                .iter()
                .filter(move |c| c.is_multi_day() && c.end_date(start) >= from)
                .map(move |c| (start, c))
        })
        .collect();
    if !carried.is_empty() {
        out.push_str("## 延续自之前\n\n");
        for (start, card) in carried {
            total += 1;
            done += usize::from(card.done);
            write_card(&mut out, card, start, data.settings.weekend_work());
        }
        out.push('\n');
    }

    for (date, day) in data.days.range(from..=to) {
        if day.is_empty() {
            continue;
        }
        let _ = writeln!(out, "## {}\n", month_day_weekday(*date));
        for card in &day.cards {
            total += 1;
            done += usize::from(card.done);
            write_card(&mut out, card, *date, data.settings.weekend_work());
        }
        let note = day.note.trim();
        if !note.is_empty() {
            if !day.cards.is_empty() {
                out.push('\n');
            }
            for (i, line) in note.lines().enumerate() {
                let prefix = if i == 0 { "备注：" } else { "" };
                let _ = writeln!(out, "> {prefix}{line}");
            }
        }
        out.push('\n');
    }

    if total == 0 && !out.contains("## ") {
        out.push_str("（这段时间没有安排）\n");
    } else {
        let _ = writeln!(out, "共 {total} 张卡片，已完成 {done} 张。");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Loc;

    fn date(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn week_report() {
        let mut d = Data::default();
        let a = d.add_card(Loc::Day(date("2026-12-01")), "周会".into());
        d.card_mut(a).unwrap().done = true;
        d.card_mut(a).unwrap().detail = "10:00 三楼\n\n带电脑".into();
        let review = d.add_card(Loc::Day(date("2026-12-01")), "评审".into());
        d.card_mut(review).unwrap().priority = Some(1);
        d.days.entry(date("2026-12-03")).or_default().note = "交周报\n下午快递".into();
        d.days.entry(date("2026-12-04")).or_default(); // empty: skipped
        d.add_card(Loc::Day(date("2026-12-08")), "下周的".into()); // outside range
        d.add_card(Loc::Pool, "未分配".into()); // not in the report

        let md = markdown(&d, date("2026-11-30"), date("2026-12-06"));
        let expected = "\
# 日程 2026-11-30 ~ 2026-12-06

## 12月1日 周二

- [x] 周会
  - 10:00 三楼
  - 带电脑
- [ ] [P1] 评审

## 12月3日 周四

> 备注：交周报
> 下午快递

共 2 张卡片，已完成 1 张。
";
        assert_eq!(md, expected);
    }

    #[test]
    fn empty_range() {
        let md = markdown(&Data::default(), date("2026-11-30"), date("2026-12-06"));
        assert!(md.ends_with("（这段时间没有安排）\n"));
    }

    #[test]
    fn multi_day_cards_in_export() {
        let mut d = Data::default();
        let carried = d.add_card(Loc::Day(date("2026-11-28")), "跨周任务".into());
        d.card_mut(carried).unwrap().span = 4; // 11-28..12-01, reaches into 11-30..12-06
        let in_week = d.add_card(Loc::Day(date("2026-12-02")), "功能开发".into());
        d.card_mut(in_week).unwrap().span = 3; // 12-02..12-04

        let md = markdown(&d, date("2026-11-30"), date("2026-12-06"));
        assert!(md.contains("## 延续自之前"), "{md}");
        assert!(md.contains("跨周任务（11月28日–12月1日，4天）"), "{md}");
        assert!(md.contains("功能开发（12月2日–12月4日，3天）"), "{md}");
        assert!(md.contains("共 2 张卡片，已完成 0 张。"), "{md}");
    }
}
