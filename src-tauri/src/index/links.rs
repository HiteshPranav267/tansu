//! Resolving `[[links]]` to notebooks, and finding backlinks.

use serde::Serialize;

use super::notes::{name_of, NoteInfo};

/// Strip `.tansu` / `.md` and lowercase, for comparing paths.
fn bare(path: &str) -> String {
    let p = path
        .strip_suffix(crate::vault::NOTEBOOK_EXT)
        .or_else(|| path.strip_suffix(".md"))
        .unwrap_or(path);
    p.to_lowercase()
}

/// Which notebook does `target` (from a link inside `from`) point at?
/// Tries the full vault path, then a path ending in the target, then the
/// notebook name; a match in `from`'s own workspace wins a tie.
pub fn resolve<'a>(
    notes: impl Iterator<Item = &'a NoteInfo>,
    target: &str,
    from: &str,
) -> Option<String> {
    let want = target.trim().trim_start_matches('/').to_lowercase();
    if want.is_empty() {
        return None;
    }
    let ws = from.split('/').next().unwrap_or_default();
    let mut best: Option<(u8, &NoteInfo)> = None;
    for n in notes {
        let p = bare(&n.path);
        let rank = if p == want {
            3
        } else if p.ends_with(&format!("/{want}")) {
            2
        } else if name_of(&n.path).to_lowercase() == want || n.title.to_lowercase() == want {
            1
        } else {
            continue;
        };
        let same_ws = n.workspace == ws;
        let better = match best {
            None => true,
            Some((r, b)) => rank > r || (rank == r && same_ws && b.workspace != ws),
        };
        if better {
            best = Some((rank, n));
        }
    }
    best.map(|(_, n)| n.path.clone())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backlink {
    pub path: String,
    pub title: String,
    /// The line of text around the link, for context.
    pub context: String,
}

pub fn backlinks(notes: &[&NoteInfo], to: &str) -> Vec<Backlink> {
    let mut out = Vec::new();
    for n in notes {
        if n.path == to {
            continue;
        }
        for link in &n.links {
            if resolve(notes.iter().copied(), &link.target, &n.path).as_deref() == Some(to) {
                let context = n
                    .text
                    .lines()
                    .find(|l| l.contains(&format!("[[{}", link.target)))
                    .unwrap_or_default()
                    .trim()
                    .chars()
                    .take(200)
                    .collect();
                out.push(Backlink {
                    path: n.path.clone(),
                    title: n.title.clone(),
                    context,
                });
                break;
            }
        }
    }
    out.sort_by_key(|a| a.title.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(path: &str, title: &str) -> NoteInfo {
        NoteInfo {
            path: path.into(),
            name: name_of(path),
            title: title.into(),
            workspace: path.split('/').next().unwrap().into(),
            tags: vec![],
            headings: vec![],
            links: vec![],
            text: String::new(),
            code: String::new(),
            assets: vec![],
            tasks: vec![],
            date: None,
            kind: None,
            part: None,
            template: None,
            id: None,
            modified: None,
            cards: vec![],
            traps: vec![],
        }
    }

    #[test]
    fn resolves_by_path_suffix_name_and_workspace() {
        let notes = [
            note("MSc/DSP/Lecture 05.tansu", "Lecture 05: The Z-transform"),
            note("Internship/Week 03 Report.tansu", "Week 03 Report"),
            note("Personal/Week 03 Report.md", "Week 03 Report"),
        ];
        let r = |t: &str, from: &str| resolve(notes.iter(), t, from);
        assert_eq!(
            r("MSc/DSP/Lecture 05", "x").as_deref(),
            Some("MSc/DSP/Lecture 05.tansu")
        );
        assert_eq!(
            r("DSP/Lecture 05", "x").as_deref(),
            Some("MSc/DSP/Lecture 05.tansu")
        );
        assert_eq!(
            r("lecture 05", "x").as_deref(),
            Some("MSc/DSP/Lecture 05.tansu")
        );
        assert_eq!(
            r("Week 03 Report", "Personal/a.md").as_deref(),
            Some("Personal/Week 03 Report.md")
        );
        assert_eq!(
            r("Week 03 Report", "Internship/b.tansu").as_deref(),
            Some("Internship/Week 03 Report.tansu")
        );
        assert_eq!(r("Nope", "x"), None);
    }
}
