//! Work & reports: the tasks view, templates, daily log → weekly report,
//! citations, and component cards.

use std::fs;

use crate::host::State;
use serde::Serialize;

use super::notebook::{locate, snapshots_for};
use crate::bib::{self, Reference};
use crate::clock::Date;
use crate::error::{AppError, AppResult};
use crate::index::tasks;
use crate::index::VaultIndex;
use crate::state::AppState;
use crate::templates::{self, TemplateInfo, Vars};
use crate::vault::paths::{resolve_in_vault, to_rel};
use crate::weekly::{self, DayLog};

fn with_index<T>(state: &AppState, f: impl FnOnce(&VaultIndex) -> T) -> AppResult<T> {
    let guard = state.index.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .map(f)
        .ok_or_else(|| AppError::Other("the index is still being built".into()))
}

/// Re-read one notebook into the index right away (the watcher would too, a bit later).
fn refresh(state: &AppState, rel: &str) {
    if let Some(idx) = state
        .index
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
    {
        let _ = idx.refresh(rel);
    }
}

fn date(today: &str) -> AppResult<Date> {
    Date::parse(today).ok_or_else(|| AppError::Other(format!("bad date {today}")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub path: String,
    pub title: String,
    pub workspace: String,
    #[serde(flatten)]
    pub task: tasks::Task,
}

/// Every task in the vault.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_tasks(state: State<'_, AppState>) -> AppResult<Vec<TaskItem>> {
    with_index(&state, |i| {
        let mut v: Vec<TaskItem> = i
            .notes
            .values()
            .flat_map(|n| {
                n.tasks.iter().map(|t| TaskItem {
                    path: n.path.clone(),
                    title: n.title.clone(),
                    workspace: n.workspace.clone(),
                    task: t.clone(),
                })
            })
            .collect();
        v.sort_by(|a, b| a.path.cmp(&b.path).then(a.task.line.cmp(&b.task.line)));
        v
    })
}

/// Tick or untick a task in a notebook's file (a snapshot is kept first).
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn set_task_done(
    state: State<'_, AppState>,
    path: String,
    line: usize,
    done: bool,
) -> AppResult<()> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    let text = fs::read_to_string(&loc.content)?;
    let changed = tasks::set_done(&text, line, done)
        .ok_or_else(|| AppError::Other("that line is no longer a task; reload the list".into()))?;
    snapshots_for(&state, &loc, &path).maybe_take(&text, false)?;
    crate::fsutil::write_atomic(&loc.content, changed.as_bytes())?;
    if let Some(b) = &loc.bundle {
        crate::notebook::meta::touch(b, None, false)?;
    }
    refresh(&state, &path);
    Ok(())
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_templates(
    state: State<'_, AppState>,
    workspace: Option<String>,
    today: String,
) -> AppResult<Vec<TemplateInfo>> {
    let root = state.vault_root()?;
    Ok(templates::list(&root, workspace.as_deref(), date(&today)?))
}

/// New notebook `<folder>/<name>.tansu` from a template. Returns its path.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn create_from_template(
    state: State<'_, AppState>,
    folder: String,
    name: String,
    template: String,
    today: String,
) -> AppResult<String> {
    let root = state.vault_root()?;
    let name = super::files::check_name(&name)?;
    let dir = resolve_in_vault(&root, &folder)?;
    if folder.is_empty() || !dir.is_dir() {
        return Err(AppError::Other("pick a workspace or folder first".into()));
    }
    let vars = Vars {
        title: name.clone(),
        today: date(&today)?,
        workspace: folder.split('/').next().unwrap_or_default().to_string(),
    };
    let bundle = templates::create(&root, &dir, &name, &template, &vars)?;
    let rel = to_rel(&root, &bundle);
    refresh(&state, &rel);
    Ok(rel)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compiled {
    pub path: String,
    pub days: usize,
}

/// Compile the daily logs of `workspace` in the week containing `day` into a
/// new "Week NN Report" in `folder` (or the workspace root).
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn compile_week(
    state: State<'_, AppState>,
    workspace: String,
    day: String,
    folder: Option<String>,
) -> AppResult<Compiled> {
    let root = state.vault_root()?;
    let monday = date(&day)?.monday();
    let sunday = monday.plus(6);
    let mut logs: Vec<(Date, String, String)> = with_index(&state, |i| {
        i.notes
            .values()
            .filter(|n| n.workspace == workspace)
            .filter(|n| {
                n.template.as_deref() == Some("daily-log") || n.tags.iter().any(|t| t == "daily")
            })
            .filter_map(|n| {
                let d = Date::parse(n.date.as_deref()?)?;
                (monday <= d && d <= sunday).then(|| (d, n.path.clone(), n.name.clone()))
            })
            .collect()
    })?;
    if logs.is_empty() {
        return Err(AppError::Other(format!(
            "no daily logs in {workspace} for {} – {} (daily logs need `date:` in their front matter)",
            monday.short(),
            sunday.short()
        )));
    }
    logs.sort();
    let days: Vec<DayLog> = logs
        .into_iter()
        .filter_map(|(d, path, name)| {
            let loc = locate(&root, &path).ok()?;
            Some(DayLog {
                name,
                date: d,
                text: fs::read_to_string(loc.content).ok()?,
            })
        })
        .collect();
    let week = weekly::compile(&days);

    let folder = folder.filter(|f| f.split('/').next() == Some(workspace.as_str()));
    let dir = resolve_in_vault(&root, folder.as_deref().unwrap_or(&workspace))?;
    let (_, n) = monday.iso_week();
    let base = format!("Week {n:02} Report");
    let mut name = base.clone();
    let mut k = 2;
    while dir.join(format!("{name}.tansu")).exists() {
        name = format!("{base} ({k})");
        k += 1;
    }
    let bundle = dir.join(format!("{name}.tansu"));
    fs::create_dir_all(&bundle)?;
    let text = weekly::render(&name, &workspace, monday, &days, &week);
    crate::fsutil::write_atomic(&bundle.join("notebook.md"), text.as_bytes())?;
    crate::notebook::meta::touch(&bundle, Some(&name), false)?;
    crate::notebook::meta::set_key(&bundle, "template", serde_json::json!("weekly-report"))?;
    let rel = to_rel(&root, &bundle);
    refresh(&state, &rel);
    Ok(Compiled {
        path: rel,
        days: days.len(),
    })
}

/// `<vault>/references.bib`, for `[@key]` citations.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn get_references(state: State<'_, AppState>) -> AppResult<Vec<Reference>> {
    let root = state.vault_root()?;
    Ok(fs::read_to_string(root.join("references.bib"))
        .map(|t| bib::parse(&t))
        .unwrap_or_default())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartCard {
    pub path: String,
    pub title: String,
    /// First image in the notebook, relative to it (`assets/pinout.png`).
    pub image: Option<String>,
    /// First paragraph of prose.
    pub summary: Option<String>,
    /// Rows of the first Markdown table (header first), at most 8.
    pub specs: Vec<Vec<String>>,
    pub datasheet: Option<String>,
}

/// The component card for `[[part:NAME]]`: a notebook with `part: NAME`
/// in its front matter (or with that name and `type: part`).
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn part_card(state: State<'_, AppState>, name: String) -> AppResult<Option<PartCard>> {
    let root = state.vault_root()?;
    let want = name.trim().to_lowercase();
    let found = with_index(&state, |i| {
        let mut parts: Vec<_> = i
            .notes
            .values()
            .filter(|n| {
                n.part.as_deref().map(str::to_lowercase) == Some(want.clone())
                    || (n.kind.as_deref() == Some("part")
                        && (n.name.to_lowercase() == want || n.title.to_lowercase() == want))
            })
            .map(|n| (n.path.clone(), n.title.clone()))
            .collect();
        parts.sort();
        parts.into_iter().next()
    })?;
    let Some((path, title)) = found else {
        return Ok(None);
    };
    let text = fs::read_to_string(locate(&root, &path)?.content).unwrap_or_default();
    Ok(Some(part_of(path, title, &text)))
}

fn part_of(path: String, title: String, text: &str) -> PartCard {
    let mut card = PartCard {
        path,
        title,
        image: None,
        summary: None,
        specs: vec![],
        datasheet: None,
    };
    let mut in_table = false;
    for (_, line) in tasks::prose_lines(text) {
        let t = line.trim();
        if card.image.is_none() {
            if let Some(start) = t.find("![") {
                if let Some(open) = t[start..].find("](") {
                    let rest = &t[start + open + 2..];
                    card.image = rest
                        .split(')')
                        .next()
                        .map(|s| s.split_whitespace().next().unwrap_or(s).to_string());
                }
            }
        }
        if card.datasheet.is_none() {
            if let Some(s) = t.find("[[pdf:") {
                card.datasheet = t[s + 6..]
                    .split("]]")
                    .next()
                    .map(|p| p.split('#').next().unwrap_or(p).to_string());
            }
        }
        if t.starts_with('|') && (card.specs.is_empty() || in_table) {
            in_table = true;
            let cells: Vec<String> = t
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            let rule = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')));
            if !rule && card.specs.len() < 9 {
                card.specs.push(cells);
            }
            continue;
        }
        in_table = false;
        let plain = !t.is_empty()
            && !t.starts_with(['#', '!', '[', '|', '>', '-', '*'])
            && !t.starts_with("```");
        if card.summary.is_none() && plain {
            card.summary = Some(t.chars().take(200).collect());
        }
    }
    card
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_component_card() {
        let text = "---\ntype: part\npart: LM358\n---\n\n# LM358\n\nDual op-amp, single supply.\n\n![Pinout](assets/pinout.png \"8-DIP\")\n\n| Parameter | Value |\n|---|---|\n| Supply | 3–32 V |\n\n[[pdf:assets/lm358.pdf#page=2]]\n";
        let c = super::part_of("P/LM358.tansu".into(), "LM358".into(), text);
        assert_eq!(c.summary.as_deref(), Some("Dual op-amp, single supply."));
        assert_eq!(c.image.as_deref(), Some("assets/pinout.png"));
        assert_eq!(
            c.specs,
            vec![vec!["Parameter", "Value"], vec!["Supply", "3–32 V"]]
        );
        assert_eq!(c.datasheet.as_deref(), Some("assets/lm358.pdf"));
    }
}
