//! Search, links, backlinks and tags, served from the vault index.

use crate::host::{AppHandle, State};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::index::links::Backlink;
use crate::index::notes::Heading;
use crate::index::search::Hit;
use crate::state::AppState;

/// Run `f` with the index, or fail politely if it is still being built.
fn with_index<T>(
    state: &AppState,
    f: impl FnOnce(&crate::index::VaultIndex) -> AppResult<T>,
) -> AppResult<T> {
    let guard = state.index.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_ref() {
        Some(idx) => f(idx),
        None => Err(AppError::Other(
            "the search index is still being built".into(),
        )),
    }
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn search(
    state: State<'_, AppState>,
    query: String,
    tag: Option<String>,
    limit: Option<usize>,
) -> AppResult<Vec<Hit>> {
    with_index(&state, |i| {
        i.search.search(&query, tag.as_deref(), limit.unwrap_or(30))
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub path: String,
    pub name: String,
    pub title: String,
    pub workspace: String,
    pub tags: Vec<String>,
    pub headings: Vec<Heading>,
    /// `date:` in the front matter (daily logs).
    pub date: Option<String>,
    /// Template it was made from (`daily-log`).
    pub template: Option<String>,
}

/// Titles and headings of every notebook, for the command palette.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_notes(state: State<'_, AppState>) -> AppResult<Vec<NoteSummary>> {
    with_index(&state, |i| {
        let mut v: Vec<NoteSummary> = i
            .notes
            .values()
            .map(|n| NoteSummary {
                path: n.path.clone(),
                name: n.name.clone(),
                title: n.title.clone(),
                workspace: n.workspace.clone(),
                tags: n.tags.clone(),
                headings: n.headings.clone(),
                date: n.date.clone(),
                template: n.template.clone(),
            })
            .collect();
        v.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(v)
    })
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn backlinks(state: State<'_, AppState>, path: String) -> AppResult<Vec<Backlink>> {
    with_index(&state, |i| Ok(i.backlinks(&path)))
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn resolve_link(
    state: State<'_, AppState>,
    target: String,
    from: String,
) -> AppResult<Option<String>> {
    with_index(&state, |i| Ok(i.resolve(&target, &from)))
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_tags(state: State<'_, AppState>) -> AppResult<Vec<(String, usize)>> {
    with_index(&state, |i| Ok(i.tags()))
}

#[derive(Serialize)]
pub struct LinkGraph {
    /// Vault paths.
    pub notes: Vec<String>,
    /// Pairs of positions in `notes`; each pair appears once.
    pub links: Vec<(usize, usize)>,
    /// `[[targets]]` that no notebook has, with the notebooks that use them.
    pub missing: Vec<(String, Vec<String>)>,
}

/// Every link between notebooks, for the graph view.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn link_graph(state: State<'_, AppState>) -> AppResult<LinkGraph> {
    with_index(&state, |i| Ok(i.graph()))
}

/// Throw the index away and build it again from the files.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn rebuild_index(app: AppHandle) {
    crate::services::start(&app);
}
