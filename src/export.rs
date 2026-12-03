//! Export a date range as Markdown (e.g. for a weekly report).

use std::fmt::Write as _;

use jiff::civil::Date;

use crate::dates::month_day_weekday;
use crate::model::Data;

/// Markdown for every day in `from..=to` that has cards or a note.
pub fn markdown(data: &Data, from: Date, to: Date) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 日程 {from} ~ {to}\n");
    let (mut total, mut done) = (0, 0);

    for (date, day) in data.days.range(from..=to) {
        if day.is_empty() {
            continue;
        }
        let _ = writeln!(out, "## {}\n", month_day_weekday(*date));
        for card in &day.cards {
            total += 1;
            done += usize::from(card.done);
            let check = if card.done { 'x' } else { ' ' };
            let priority = card.priority.map(|p| format!("[P{p}] ")).unwrap_or_default();
            let _ = writeln!(out, "- [{check}] {priority}{}", card.display_title());
            for line in card.detail.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let _ = writeln!(out, "  - {line}");
            }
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
}
