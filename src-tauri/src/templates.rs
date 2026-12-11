//! Notebook templates (SPEC "Work & reports"). Built-in ones ship with the
//! app; a vault can add its own as ordinary notebooks in
//! `<vault>/.tansu/templates/` or `<workspace>/.tansu/templates/`.
//! Placeholders: `{{title}}`, `{{date}}`, `{{week}}`, `{{year}}`,
//! `{{weekday}}`, `{{workspace}}`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clock::Date;
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::notebook::meta;
use crate::vault::NOTEBOOK_EXT;

struct Builtin {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    default_name: &'static str,
    text: &'static str,
}

const BUILTIN: &[Builtin] = &[
    Builtin {
        id: "weekly-report",
        name: "Weekly Report",
        description: "Done, in progress, blockers, next week, results.",
        default_name: "Week {{week}} Report",
        text: include_str!("../templates/weekly-report.md"),
    },
    Builtin {
        id: "daily-log",
        name: "Daily Log",
        description: "One day of work; compiled into the weekly report.",
        default_name: "{{date}} Daily Log",
        text: include_str!("../templates/daily-log.md"),
    },
    Builtin {
        id: "meeting-notes",
        name: "Meeting Notes",
        description: "Agenda, notes, decisions, action items.",
        default_name: "{{date}} Meeting",
        text: include_str!("../templates/meeting-notes.md"),
    },
    Builtin {
        id: "lab-report",
        name: "Lab Report",
        description: "Aim, apparatus, procedure, observations, results.",
        default_name: "Lab Report {{date}}",
        text: include_str!("../templates/lab-report.md"),
    },
    Builtin {
        id: "lecture-notes",
        name: "Lecture Notes",
        description: "Definitions, formulas and flashcards.",
        default_name: "Lecture {{date}}",
        text: include_str!("../templates/lecture-notes.md"),
    },
    Builtin {
        id: "paper-notes",
        name: "Paper Notes",
        description: "Summary, method, results, citation.",
        default_name: "Paper Notes",
        text: include_str!("../templates/paper-notes.md"),
    },
    Builtin {
        id: "experiment-log",
        name: "Experiment Log",
        description: "Hypothesis, setup, runs, analysis.",
        default_name: "Experiment {{date}}",
        text: include_str!("../templates/experiment-log.md"),
    },
    Builtin {
        id: "component-card",
        name: "Component Card",
        description: "A part: pinout, key specs, datasheet. Show with [[part:NAME]].",
        default_name: "Part Name",
        text: include_str!("../templates/component-card.md"),
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInfo {
    /// `weekly-report`, or `vault:Name` / `ws:Internship/Name` for user templates.
    pub id: String,
    pub name: String,
    pub description: String,
    /// "builtin", "vault" or the workspace name.
    pub origin: String,
    /// Suggested notebook name, placeholders filled in.
    pub default_name: String,
    /// The first few headings, drawn on the picker card.
    pub outline: Vec<String>,
}

/// Values for the placeholders.
pub struct Vars {
    pub title: String,
    pub today: Date,
    pub workspace: String,
}

pub fn fill(text: &str, v: &Vars) -> String {
    let (year, week) = v.today.iso_week();
    text.replace("{{title}}", &v.title)
        .replace("{{date}}", &v.today.iso())
        .replace("{{week}}", &format!("{week:02}"))
        .replace("{{year}}", &year.to_string())
        .replace("{{weekday}}", v.today.weekday_name())
        .replace("{{workspace}}", &v.workspace)
}

fn outline(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("## "))
        .take(5)
        .map(|h| h.trim().to_string())
        .collect()
}

/// User templates: notebooks inside a `.tansu/templates` folder.
fn user_dirs(root: &Path, workspace: Option<&str>) -> Vec<(String, PathBuf)> {
    let mut dirs = vec![("vault".to_string(), root.join(".tansu").join("templates"))];
    if let Some(ws) = workspace.filter(|w| !w.is_empty()) {
        dirs.push((
            ws.to_string(),
            root.join(ws).join(".tansu").join("templates"),
        ));
    }
    dirs
}

fn user_templates(root: &Path, workspace: Option<&str>) -> Vec<(TemplateInfo, PathBuf)> {
    let mut out = Vec::new();
    for (origin, dir) in user_dirs(root, workspace) {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        let mut found: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.to_string_lossy().ends_with(NOTEBOOK_EXT))
            .collect();
        found.sort();
        for p in found {
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .trim_end_matches(NOTEBOOK_EXT)
                .to_string();
            let text = fs::read_to_string(p.join("notebook.md")).unwrap_or_default();
            let id = if origin == "vault" {
                format!("vault:{name}")
            } else {
                format!("ws:{origin}/{name}")
            };
            out.push((
                TemplateInfo {
                    id,
                    name: name.clone(),
                    description: format!("From {origin}/.tansu/templates"),
                    origin: origin.clone(),
                    default_name: name,
                    outline: outline(&text),
                },
                p,
            ));
        }
    }
    out
}

/// Every template available in `workspace`, user ones first.
pub fn list(root: &Path, workspace: Option<&str>, today: Date) -> Vec<TemplateInfo> {
    let vars = Vars {
        title: String::new(),
        today,
        workspace: workspace.unwrap_or_default().to_string(),
    };
    let mut all: Vec<TemplateInfo> = user_templates(root, workspace)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    all.extend(BUILTIN.iter().map(|b| TemplateInfo {
        id: b.id.into(),
        name: b.name.into(),
        description: b.description.into(),
        origin: "builtin".into(),
        default_name: fill(b.default_name, &vars),
        outline: outline(b.text),
    }));
    all
}

/// Make `<dir>/<name>.tansu` from a template. `dir` must exist and be free.
pub fn create(root: &Path, dir: &Path, name: &str, id: &str, vars: &Vars) -> AppResult<PathBuf> {
    let bundle = dir.join(format!("{name}{NOTEBOOK_EXT}"));
    crate::commands::files::ensure_free(&bundle)?;
    let workspace = vars.workspace.as_str();
    let (text, source) = match BUILTIN.iter().find(|b| b.id == id) {
        Some(b) => (b.text.to_string(), None),
        None => {
            let (_, path) = user_templates(root, Some(workspace))
                .into_iter()
                .find(|(t, _)| t.id == id)
                .ok_or_else(|| AppError::Other(format!("no template {id}")))?;
            (fs::read_to_string(path.join("notebook.md"))?, Some(path))
        }
    };
    fs::create_dir_all(&bundle)?;
    // A user template's assets come along (logos, standard figures).
    if let Some(src) = source.map(|p| p.join("assets")).filter(|p| p.is_dir()) {
        let dst = bundle.join("assets");
        fs::create_dir_all(&dst)?;
        for e in fs::read_dir(src)?.flatten() {
            if e.path().is_file() {
                fs::copy(e.path(), dst.join(e.file_name()))?;
            }
        }
    }
    write_atomic(&bundle.join("notebook.md"), fill(&text, vars).as_bytes())?;
    meta::touch(&bundle, Some(name), false)?;
    meta::set_key(&bundle, "template", serde_json::json!(id))?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_and_lists_builtins() {
        let v = Vars {
            title: "Week 50 Report".into(),
            today: Date::parse("2026-12-11").unwrap(),
            workspace: "Internship".into(),
        };
        let t = fill(
            "{{title}} {{date}} W{{week}} {{year}} {{weekday}} {{workspace}}",
            &v,
        );
        assert_eq!(t, "Week 50 Report 2026-12-11 W50 2026 Friday Internship");
        let all = list(Path::new("does-not-exist"), Some("Internship"), v.today);
        let weekly = all.iter().find(|t| t.id == "weekly-report").unwrap();
        assert_eq!(weekly.default_name, "Week 50 Report");
        assert!(weekly.outline.contains(&"Blockers".to_string()));
        for b in BUILTIN {
            assert!(b.text.starts_with("---\n"), "{} has front matter", b.id);
        }
    }
}
