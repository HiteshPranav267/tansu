//! Reading the facts the app needs from one notebook: title, tags, headings,
//! links, and the plain text that goes into the search index.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::notebook::{self, meta, Cell, FrontInfo};
use crate::vault::NOTEBOOK_EXT;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub target: String,
    pub heading: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInfo {
    pub path: String,
    pub name: String,
    pub title: String,
    pub workspace: String,
    pub tags: Vec<String>,
    pub headings: Vec<Heading>,
    #[serde(skip)]
    pub links: Vec<Link>,
    #[serde(skip)]
    pub text: String,
    #[serde(skip)]
    pub code: String,
    #[serde(skip)]
    pub assets: Vec<String>,
    #[serde(skip)]
    pub tasks: Vec<super::tasks::Task>,
    /// Front matter `date:` (daily logs).
    pub date: Option<String>,
    /// Front matter `type:` (e.g. `part`).
    pub kind: Option<String>,
    /// Front matter `part:` (component cards).
    pub part: Option<String>,
    /// The template it was made from (meta.json).
    pub template: Option<String>,
    /// meta.json `id`: survives renames, so review history follows the notebook.
    #[serde(skip)]
    pub id: Option<String>,
    /// meta.json `modified`.
    #[serde(skip)]
    pub modified: Option<String>,
    #[serde(skip)]
    pub cards: Vec<super::cards::Card>,
    #[serde(skip)]
    pub traps: Vec<super::cards::Trap>,
}

/// Kinds of `[[kind:path]]` embeds, which are not links to notebooks.
pub const EMBED_KINDS: &[&str] = &[
    "pdf", "csv", "vcd", "log", "sparam", "scope", "logic", "kicad", "3d", "pcap", "report",
    "ltspice", "part",
];

/// Same rule as the frontend's `slugify`: lowercase, keep letters, digits,
/// spaces and hyphens, then spaces → hyphens.
pub fn slugify(text: &str) -> String {
    let kept: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '-')
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn name_of(rel: &str) -> String {
    let last = rel.rsplit('/').next().unwrap_or(rel);
    last.strip_suffix(NOTEBOOK_EXT)
        .or_else(|| last.strip_suffix(".md"))
        .unwrap_or(last)
        .to_string()
}

/// Read and summarise the notebook at vault-relative `rel`. `None` if it's gone.
pub fn read_note(root: &Path, rel: &str) -> Option<NoteInfo> {
    let full = root.join(rel);
    let is_bundle = rel.ends_with(NOTEBOOK_EXT);
    let (text, meta) = if is_bundle {
        if !full.is_dir() {
            return None;
        }
        (
            fs::read_to_string(full.join("notebook.md")).unwrap_or_default(),
            meta::load(&full),
        )
    } else {
        (fs::read_to_string(&full).ok()?, None)
    };
    let doc = if is_bundle {
        notebook::parse_notebook(&text)
    } else {
        notebook::parse_markdown_file(&text)
    };
    let front = FrontInfo::from_raw(doc.front_matter.as_deref());

    let mut prose = String::new();
    let mut code = String::new();
    for cell in &doc.cells {
        match cell {
            Cell::Text { source, .. } => {
                prose.push_str(source);
                prose.push('\n');
            }
            Cell::Code { source, lang, .. } => {
                code.push_str(lang);
                code.push('\n');
                code.push_str(source);
                code.push('\n');
            }
        }
    }

    let meta_str = |k: &str| {
        meta.as_ref()
            .and_then(|m| m.get(k))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    let mut tags = front.tags.clone();
    if tags.is_empty() {
        if let Some(arr) = meta
            .as_ref()
            .and_then(|m| m.get("tags"))
            .and_then(|v| v.as_array())
        {
            tags = arr
                .iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect();
        }
    }
    let name = name_of(rel);
    let assets = if is_bundle {
        list_assets(&full.join("assets"))
    } else {
        Vec::new()
    };

    Some(NoteInfo {
        path: rel.to_string(),
        title: front
            .title
            .or_else(|| meta_str("title"))
            .unwrap_or_else(|| name.clone()),
        workspace: rel.split('/').next().unwrap_or_default().to_string(),
        tags,
        headings: headings(&prose),
        links: links(&prose),
        tasks: super::tasks::tasks(&text),
        date: front.date.clone(),
        kind: front.kind.clone(),
        part: front.part.clone(),
        template: meta_str("template"),
        id: meta_str("id"),
        modified: meta_str("modified"),
        cards: super::cards::cards(&text),
        traps: super::cards::traps(&text),
        name,
        text: prose,
        code,
        assets,
    })
}

fn list_assets(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// ATX headings (`# Title`), skipping fenced code and `$$` maths.
pub fn headings(markdown: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let level = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && t[level..].starts_with([' ', '\t']) {
            let text = t[level..].trim().trim_end_matches('#').trim().to_string();
            if !text.is_empty() {
                out.push(Heading {
                    level: level as u8,
                    slug: slugify(&text),
                    text,
                });
            }
        }
    }
    out
}

/// `[[Target#Heading|Alias]]` links to notebooks (embeds like `[[pdf:…]]` excluded).
pub fn links(markdown: &str) -> Vec<Link> {
    let mut out = Vec::new();
    let mut rest = markdown;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else { break };
        let inner = &after[..end];
        rest = &after[end + 2..];
        if inner.contains('\n') || inner.trim().is_empty() {
            continue;
        }
        if let Some((kind, _)) = inner.split_once(':') {
            if EMBED_KINDS.contains(&kind.to_lowercase().as_str()) {
                continue;
            }
        }
        let reference = inner.split('|').next().unwrap_or(inner);
        let (target, heading) = match reference.split_once('#') {
            Some((t, h)) => (
                t.trim(),
                Some(h.trim().to_string()).filter(|h| !h.is_empty()),
            ),
            None => (reference.trim(), None),
        };
        if !target.is_empty() {
            out.push(Link {
                target: target.to_string(),
                heading,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_headings_outside_code() {
        let h = headings("# One\ntext\n```\n# not a heading\n```\n## Two words ##\n#nospace");
        let texts: Vec<_> = h.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts, ["One", "Two words"]);
        assert_eq!(h[1].slug, "two-words");
        assert_eq!(
            slugify("Poles, zeros and stability"),
            "poles-zeros-and-stability"
        );
        assert_eq!(slugify("Z-transform"), "z-transform");
    }

    #[test]
    fn finds_links_not_embeds() {
        let l = links(
            "see [[Week 02 Report]] and [[MSc/DSP/Lecture 05#Z-transform|lec]] \
                       [[pdf:assets/x.pdf#page=4]] [[ ]]",
        );
        assert_eq!(
            l,
            [
                Link {
                    target: "Week 02 Report".into(),
                    heading: None
                },
                Link {
                    target: "MSc/DSP/Lecture 05".into(),
                    heading: Some("Z-transform".into())
                },
            ]
        );
    }
}
