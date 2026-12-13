//! Flashcards and traps in a notebook's text.
//!
//!   Q: What causes metastability? :: A: A setup/hold violation on a flop.
//!   > [!trap] Sign of the phase #signs
//!   > arg(1 - j) is -45°, not +45°.
//!
//! A card is a paragraph that starts with `Q:` and has `:: A:` in it (it may
//! span lines). Cards are keyed by a hash of their question, so editing the
//! answer keeps the review history; editing the question starts afresh.

use serde::Serialize;

use super::tasks::{heading_of, prose_lines};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// Stable within the notebook: a hash of the normalised question.
    pub key: String,
    /// 0-based line where the card starts.
    pub line: usize,
    pub question: String,
    pub answer: String,
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trap {
    pub line: usize,
    pub title: String,
    pub text: String,
    /// `#tags` written in the trap; the first one is its type in the mistake log.
    pub tags: Vec<String>,
    pub section: Option<String>,
}

/// 64-bit FNV-1a, as hex. Unlike Rust's default hasher it never changes
/// between versions, so stored keys stay valid.
pub fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn normalise(q: &str) -> String {
    q.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `Q: … :: A: …` → (question, answer).
pub fn card_of(paragraph: &str) -> Option<(String, String)> {
    let rest = paragraph.trim_start().strip_prefix("Q:")?;
    let split = rest.find("::")?;
    let answer = rest[split + 2..].trim_start().strip_prefix("A:")?;
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (q, a) = (squash(&rest[..split]), squash(answer));
    (!q.is_empty() && !a.is_empty()).then_some((q, a))
}

pub fn cards(file: &str) -> Vec<Card> {
    let mut out = Vec::new();
    let mut section = None;
    let mut para: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut flush = |para: &mut Vec<&str>, start: usize, section: &Option<String>| {
        if let Some((question, answer)) = card_of(&para.join("\n")) {
            out.push(Card {
                key: fnv(&normalise(&question)),
                line: start,
                question,
                answer,
                section: section.clone(),
            });
        }
        para.clear();
    };
    let mut last = None;
    for (n, line) in prose_lines(file) {
        // A gap in line numbers means a code block was skipped: a paragraph break.
        let broken = last.is_some_and(|l: usize| n != l + 1);
        last = Some(n);
        if broken || line.trim().is_empty() {
            flush(&mut para, start, &section);
            if line.trim().is_empty() {
                continue;
            }
        }
        if let Some((_, h)) = heading_of(line) {
            flush(&mut para, start, &section);
            section = Some(h);
            continue;
        }
        if para.is_empty() {
            start = n;
        }
        para.push(line);
    }
    flush(&mut para, start, &section);
    out
}

fn tags_in(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(t) = word.strip_prefix('#') {
            let t: String = t
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if t.chars().next().is_some_and(char::is_alphabetic) && !tags.contains(&t) {
                tags.push(t.to_lowercase());
            }
        }
    }
    tags
}

pub fn traps(file: &str) -> Vec<Trap> {
    let mut out = Vec::new();
    let mut section = None;
    let mut open: Option<Trap> = None;
    for (n, line) in prose_lines(file) {
        let t = line.trim_start();
        if let Some(trap) = &mut open {
            if let Some(q) = t.strip_prefix('>') {
                let q = q.trim();
                if !q.is_empty() {
                    if !trap.text.is_empty() {
                        trap.text.push(' ');
                    }
                    trap.text.push_str(q);
                }
                continue;
            }
            out.push(open.take().unwrap_or_else(|| unreachable!()));
        }
        if let Some((_, h)) = heading_of(line) {
            section = Some(h);
            continue;
        }
        const MARK: &str = "> [!trap]";
        if t.get(..MARK.len())
            .is_some_and(|m| m.eq_ignore_ascii_case(MARK))
        {
            let title = t[MARK.len()..].trim().to_string();
            open = Some(Trap {
                line: n,
                title,
                text: String::new(),
                tags: Vec::new(),
                section: section.clone(),
            });
        }
    }
    out.extend(open);
    for t in &mut out {
        t.tags = tags_in(&format!("{} {}", t.title, t.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\ntitle: X\n---\n\n# Timing\n\nQ: What causes metastability? :: A: A setup or\nhold violation.\n\nQ: no answer here\n\n```python {#c-1}\nQ: in code :: A: ignored\n```\n\n## Phasors\n\n> [!trap] Sign of the angle #signs\n> arg(1 - j) is -45°,\n> not +45°.\n\nQ: f_c of RC? :: A: $1/(2\\pi RC)$\n";

    #[test]
    fn finds_cards_outside_code() {
        let c = cards(DOC);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].question, "What causes metastability?");
        assert_eq!(c[0].answer, "A setup or hold violation.");
        assert_eq!(c[0].line, 6);
        assert_eq!(c[0].section.as_deref(), Some("Timing"));
        assert_eq!(c[1].answer, "$1/(2\\pi RC)$");
        assert_eq!(c[1].section.as_deref(), Some("Phasors"));
    }

    #[test]
    fn card_keys_ignore_spacing_and_case() {
        let a = cards("Q: What  is  CDC? :: A: x\n");
        let b = cards("Q: what is cdc?\n:: A: something else\n");
        assert_eq!(a[0].key, b[0].key);
        assert_eq!(fnv("a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn finds_traps_with_tags() {
        let t = traps(DOC);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].title, "Sign of the angle #signs");
        assert_eq!(t[0].text, "arg(1 - j) is -45°, not +45°.");
        assert_eq!(t[0].tags, ["signs"]);
        assert_eq!(t[0].section.as_deref(), Some("Phasors"));
    }
}
