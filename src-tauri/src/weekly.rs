//! Daily log → weekly report (SPEC "Work & reports").
//!
//! Each daily log of the week is read section by section:
//! ticked tasks and items under "Done" → Done; open tasks → In progress
//! (or Next week / Blockers when they sit under those headings); items under
//! "Blockers" / "Next" headings → those groups; `> [!result]` callouts → Results.
//! Something finished later in the week is no longer "in progress".

use crate::clock::Date;
use crate::index::tasks::{heading_of, prose_lines, split_due, task_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Done,
    Progress,
    Blockers,
    Next,
}

fn group_of(section: &str) -> Option<Group> {
    let s = section.to_lowercase();
    if s.contains("done") || s.contains("completed") || s.contains("finished") {
        Some(Group::Done)
    } else if s.contains("block") || s.contains("issue") || s.contains("stuck") {
        Some(Group::Blockers)
    } else if s.contains("next") || s.contains("tomorrow") || s.contains("plan") {
        Some(Group::Next)
    } else if s.contains("progress") || s.contains("doing") || s.contains("ongoing") {
        Some(Group::Progress)
    } else {
        None
    }
}

/// One daily log: its notebook name (for links), date and file text.
pub struct DayLog {
    pub name: String,
    pub date: Date,
    pub text: String,
}

#[derive(Default, Debug)]
pub struct Week {
    pub done: Vec<String>,
    pub progress: Vec<String>,
    pub blockers: Vec<String>,
    pub next: Vec<String>,
    pub results: Vec<String>,
}

fn bullet(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("+ "))
        .map(str::trim)
}

/// Compare items without case or a `@due(...)` tag.
fn key_of(item: &str) -> String {
    split_due(item).0.to_lowercase()
}

fn push_unique(list: &mut Vec<String>, item: String) {
    let key = key_of(&item);
    list.retain(|x| key_of(x) != key);
    list.push(item);
}

/// "None", "None today", "n/a": a day without blockers, not a blocker.
fn is_nothing(item: &str) -> bool {
    let t = item.trim().trim_end_matches('.').to_lowercase();
    t == "n/a"
        || t == "-"
        || t == "nil"
        || t == "none"
        || t.starts_with("none ")
        || t.starts_with("nothing")
}

/// A `[!result]` callout: its title line, then its body after a dash.
fn result_text(lines: &[String]) -> String {
    let title = lines.first().map(|s| s.trim()).unwrap_or_default();
    let body = lines[1.min(lines.len())..].join(" ").trim().to_string();
    match (title.is_empty(), body.is_empty()) {
        (false, false) => format!("{title} — {body}"),
        (false, true) => title.to_string(),
        _ => body,
    }
}

pub fn compile(days: &[DayLog]) -> Week {
    let mut w = Week::default();
    for day in days {
        let mut group: Option<Group> = None;
        let mut result: Option<Vec<String>> = None;
        for (_, line) in prose_lines(&day.text) {
            // A [!result] callout runs until the first line that isn't quoted.
            if let Some(r) = &mut result {
                if let Some(q) = line.trim_start().strip_prefix('>') {
                    r.push(q.trim().to_string());
                    continue;
                }
                let text = result_text(r);
                if !text.is_empty() {
                    w.results.push(text);
                }
                result = None;
            }
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("> [!result]") {
                result = Some(vec![rest.trim().to_string()]);
                continue;
            }
            if let Some((_, h)) = heading_of(line) {
                group = group_of(&h);
                continue;
            }
            if let Some((done, rest)) = task_of(line) {
                let (text, due) = split_due(rest);
                if text.is_empty() {
                    continue;
                }
                let item = match due {
                    Some(d) => format!("{text} @due({d})"),
                    None => text,
                };
                let target = match (done, group) {
                    (true, _) => &mut w.done,
                    (false, Some(Group::Blockers)) => &mut w.blockers,
                    (false, Some(Group::Next)) => &mut w.next,
                    _ => &mut w.progress,
                };
                push_unique(target, item);
                continue;
            }
            if let (Some(text), Some(g)) = (bullet(line), group) {
                if text.is_empty() {
                    continue;
                }
                let target = match g {
                    Group::Done => &mut w.done,
                    Group::Progress => &mut w.progress,
                    Group::Blockers => &mut w.blockers,
                    Group::Next => &mut w.next,
                };
                push_unique(target, text.to_string());
            }
        }
        if let Some(r) = result {
            let text = result_text(&r);
            if !text.is_empty() {
                w.results.push(text);
            }
        }
    }
    // Finished later in the week: no longer in progress or planned.
    let done: Vec<String> = w.done.iter().map(|d| key_of(d)).collect();
    w.progress.retain(|p| !done.contains(&key_of(p)));
    w.next.retain(|p| !done.contains(&key_of(p)));
    let next: Vec<String> = w.next.iter().map(|n| key_of(n)).collect();
    w.progress.retain(|p| !next.contains(&key_of(p)));
    w.blockers.retain(|b| !is_nothing(b));
    w
}

/// The report notebook's `notebook.md`.
pub fn render(title: &str, workspace: &str, monday: Date, days: &[DayLog], w: &Week) -> String {
    let (year, week) = monday.iso_week();
    let sunday = monday.plus(6);
    let list = |items: &[String], task: bool| -> String {
        if items.is_empty() {
            return "- Nothing logged.\n".into();
        }
        items
            .iter()
            .map(|i| {
                if task {
                    format!("- [ ] {i}\n")
                } else {
                    format!("- {i}\n")
                }
            })
            .collect()
    };
    let results = if w.results.is_empty() {
        "Nothing logged.\n".to_string()
    } else {
        w.results
            .iter()
            .map(|r| format!("> [!result]\n> {r}\n"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let sources: String = days
        .iter()
        .map(|d| format!("- [[{}]] · {}\n", d.name, &d.date.weekday_name()[..3]))
        .collect();
    format!(
        "---\ntitle: \"{title}\"\ntags: [weekly]\nworkspace: {workspace}\nweek: {year}-W{week:02}\n---\n\n\
# {title}\n\n{} – {} {year} · compiled from {} daily log{}\n\n\
## Done\n\n{}\n## In progress\n\n{}\n## Blockers\n\n{}\n## Next week\n\n{}\n## Results\n\n{}\n## Daily logs\n\n{}",
        monday.short(),
        sunday.short(),
        days.len(),
        if days.len() == 1 { "" } else { "s" },
        list(&w.done, false),
        list(&w.progress, false),
        list(&w.blockers, false),
        list(&w.next, true),
        results,
        sources,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(name: &str, date: &str, text: &str) -> DayLog {
        DayLog {
            name: name.into(),
            date: Date::parse(date).unwrap(),
            text: text.into(),
        }
    }

    #[test]
    fn groups_items_across_the_week() {
        let mon = day(
            "Mon",
            "2026-12-07",
            "# Mon\n\n## Done\n\n- Set up the UART testbench\n\n## In progress\n\n- [ ] Parity checker\n\n## Blockers\n\n- Waiting for FPGA board\n\n## Next\n\n- [ ] Timing report @due(2026-12-10)\n\n> [!result]\n> Baud error 0.16 % at 115200.\n",
        );
        let tue = day(
            "Tue",
            "2026-12-08",
            "# Tue\n\n## Done\n\n- [x] Parity checker\n- [x] \n\n```python {#c-1}\n- [ ] not a task\n```\n",
        );
        let w = compile(&[mon, tue]);
        assert_eq!(w.done, ["Set up the UART testbench", "Parity checker"]);
        assert!(w.progress.is_empty(), "{:?}", w.progress);
        assert_eq!(w.blockers, ["Waiting for FPGA board"]);
        assert_eq!(w.next, ["Timing report @due(2026-12-10)"]);
        assert_eq!(w.results, ["Baud error 0.16 % at 115200."]);
    }

    #[test]
    fn due_tags_none_blockers_and_result_titles() {
        let mon = day(
            "Mon",
            "2026-12-07",
            "## In progress\n- [ ] Register slave @due(2026-12-09)\n## Blockers\n- None today\n",
        );
        let wed = day(
            "Wed",
            "2026-12-09",
            "## Done\n- [x] Register slave\n\n> [!result] 12/12 tests pass\n> Byte strobes checked.\n",
        );
        let w = compile(&[mon, wed]);
        assert!(w.progress.is_empty(), "{:?}", w.progress);
        assert!(w.blockers.is_empty(), "{:?}", w.blockers);
        assert_eq!(w.results, ["12/12 tests pass — Byte strobes checked."]);
    }

    #[test]
    fn renders_a_report() {
        let d = [day("2026-12-07 Daily Log", "2026-12-07", "## Done\n- A\n")];
        let w = compile(&d);
        let text = render(
            "Week 50 Report",
            "Internship",
            Date::parse("2026-12-07").unwrap(),
            &d,
            &w,
        );
        assert!(text.starts_with("---\ntitle: \"Week 50 Report\""));
        assert!(text.contains("week: 2026-W50"));
        assert!(text.contains("7 Dec – 13 Dec 2026 · compiled from 1 daily log\n"));
        assert!(text.contains("## Done\n\n- A\n"));
        assert!(text.contains("## Blockers\n\n- Nothing logged.\n"));
        assert!(text.contains("- [[2026-12-07 Daily Log]] · Mon"));
    }
}
