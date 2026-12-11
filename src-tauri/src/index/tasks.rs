//! Tasks (`- [ ] Send report @due(2027-02-14)`) and other line-level facts
//! read straight from `notebook.md`, with their line numbers in the file so
//! the tasks view can tick one without opening the notebook.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// 0-based line in the file.
    pub line: usize,
    pub done: bool,
    /// The task text without the checkbox and the `@due(...)` chip.
    pub text: String,
    pub due: Option<String>,
    /// The nearest heading above the task.
    pub section: Option<String>,
}

/// `- [ ] text`, `* [x] text`, `1. [ ] text` → (done, rest). Indentation allowed.
pub fn task_of(line: &str) -> Option<(bool, &str)> {
    let t = line.trim_start();
    let rest = if let Some(r) = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("+ "))
    {
        r
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        t[digits..]
            .strip_prefix(". ")
            .or_else(|| t[digits..].strip_prefix(") "))?
    };
    let done = match rest.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    Some((done, rest[3..].trim()))
}

/// Split `@due(2027-02-14)` out of a task's text.
pub fn split_due(text: &str) -> (String, Option<String>) {
    if let Some(start) = text.find("@due(") {
        if let Some(len) = text[start..].find(')') {
            let due = text[start + 5..start + len].trim().to_string();
            let rest = format!("{}{}", &text[..start], &text[start + len + 1..]);
            return (
                rest.split_whitespace().collect::<Vec<_>>().join(" "),
                Some(due),
            );
        }
    }
    (text.to_string(), None)
}

/// Lines of `notebook.md` that are Markdown (not front matter, not code
/// fences), with their 0-based line numbers.
pub fn prose_lines(file: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    let mut in_front = false;
    for (n, line) in file.lines().enumerate() {
        let t = line.trim_start();
        if n == 0 && line.trim_end() == "---" {
            in_front = true;
            continue;
        }
        if in_front {
            if matches!(line.trim_end(), "---" | "...") {
                in_front = false;
            }
            continue;
        }
        if let Some(f) = &fence {
            if t.starts_with(f.as_str())
                && t.trim_start_matches(f.chars().next().unwrap_or('`'))
                    .trim()
                    .is_empty()
            {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            let ch = t.chars().next().unwrap_or('`');
            fence = Some(t.chars().take_while(|c| *c == ch).collect());
            continue;
        }
        out.push((n, line));
    }
    out
}

pub fn heading_of(line: &str) -> Option<(usize, String)> {
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    if level == 0 || level > 6 || !t[level..].starts_with(' ') {
        return None;
    }
    Some((
        level,
        t[level..].trim().trim_end_matches('#').trim().to_string(),
    ))
}

pub fn tasks(file: &str) -> Vec<Task> {
    let mut section = None;
    let mut out = Vec::new();
    for (n, line) in prose_lines(file) {
        if let Some((_, h)) = heading_of(line) {
            section = Some(h);
            continue;
        }
        if let Some((done, rest)) = task_of(line) {
            let (text, due) = split_due(rest);
            if text.is_empty() {
                continue; // a template's blank `- [ ]` placeholder
            }
            out.push(Task {
                line: n,
                done,
                text,
                due,
                section: section.clone(),
            });
        }
    }
    out
}

/// Tick or untick the task on `line`. `None` if that line isn't a task.
pub fn set_done(file: &str, line: usize, done: bool) -> Option<String> {
    let mut lines: Vec<String> = file.split('\n').map(String::from).collect();
    let target = lines.get(line)?.clone();
    task_of(&target)?;
    let (box_from, box_to) = if done { ("[ ]", "[x]") } else { ("[x]", "[ ]") };
    let mut changed = target.replacen(box_from, box_to, 1);
    if !done && changed == target {
        changed = target.replacen("[X]", "[ ]", 1);
    }
    lines[line] = changed;
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\ntitle: x\n---\n\n# Plan\n\n- [ ] Send report @due(2027-02-14)\n- [x] Book lab\n\n```python {#c-1}\n# - [ ] not a task\n```\n\n## Later\n  1. [ ] Read paper\n- [link] not a task\n";

    #[test]
    fn finds_tasks_outside_code_with_sections() {
        let t = tasks(DOC);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].line, 6);
        assert_eq!(t[0].text, "Send report");
        assert_eq!(t[0].due.as_deref(), Some("2027-02-14"));
        assert!(t[1].done);
        assert_eq!(t[2].section.as_deref(), Some("Later"));
        assert_eq!(t[2].text, "Read paper");
    }

    #[test]
    fn skips_blank_template_placeholders() {
        let t = tasks("## Done\n\n- [x] \n- [ ]\n- [ ] Real one\n");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].text, "Real one");
    }

    #[test]
    fn ticks_one_line_and_keeps_the_rest() {
        let out = set_done(DOC, 6, true).unwrap();
        assert!(out.contains("- [x] Send report @due(2027-02-14)"));
        assert_eq!(out.len(), DOC.len());
        let back = set_done(&out, 6, false).unwrap();
        assert_eq!(back, DOC);
        assert!(set_done(DOC, 4, true).is_none());
    }
}
