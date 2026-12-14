//! Importing and exporting Jupyter notebooks, through the OS file dialogs.

use std::fs;
use std::path::Path;

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::files::check_name;
use super::notebook::locate;
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::ipynb;
use crate::notebook;
use crate::state::AppState;
use crate::vault::paths::to_rel;
use crate::vault::{resolve_in_vault, NOTEBOOK_EXT};

/// Pick `.ipynb` files and copy them into `folder` as notebooks.
/// Returns the new vault paths (empty if cancelled).
#[tauri::command]
pub async fn import_ipynb(
    app: AppHandle,
    state: State<'_, AppState>,
    folder: String,
) -> AppResult<Vec<String>> {
    let root = state.vault_root()?;
    let dir = resolve_in_vault(&root, &folder)?;
    if folder.is_empty() || !dir.is_dir() {
        return Err(AppError::Other("pick a workspace or folder first".into()));
    }
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Import Jupyter notebooks")
        .add_filter("Jupyter notebook", &["ipynb"])
        .blocking_pick_files()
    else {
        return Ok(Vec::new());
    };
    let workspace = folder.split('/').next().unwrap_or_default();
    let mut made = Vec::new();
    for file in picked {
        let file = file
            .into_path()
            .map_err(|e| AppError::Other(e.to_string()))?;
        made.push(to_rel(&root, &import_one(&file, &dir, workspace)?));
    }
    Ok(made)
}

fn import_one(file: &Path, dir: &Path, workspace: &str) -> AppResult<std::path::PathBuf> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let name = check_name(&stem)?;
    // "Lab 1", "Lab 1 (2)", "Lab 1 (3)"…: never touch a notebook that exists.
    let (name, bundle) = (1..)
        .map(|n| match n {
            1 => name.clone(),
            n => format!("{name} ({n})"),
        })
        .map(|n| (n.clone(), dir.join(format!("{n}{NOTEBOOK_EXT}"))))
        .find(|(_, p)| !p.exists())
        .ok_or_else(|| AppError::Other("no free name".into()))?;
    let json = fs::read_to_string(file)
        .map_err(|e| AppError::Other(format!("{}: {e}", file.display())))?;
    fs::create_dir_all(&bundle)?;
    if let Err(e) = ipynb::import(&json, &bundle, &name, workspace) {
        // Only the half-made folder from this import.
        let _ = fs::remove_dir_all(&bundle);
        return Err(AppError::Other(format!("{stem}: {e}")));
    }
    Ok(bundle)
}

/// Save a notebook as `.ipynb` where the user picks. `None` if cancelled.
#[tauri::command]
pub async fn export_ipynb(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Option<String>> {
    let loc = locate(&state.vault_root()?, &path)?;
    let text = fs::read_to_string(&loc.content)?;
    let doc = match loc.bundle {
        Some(_) => notebook::parse_notebook(&text),
        None => notebook::parse_markdown_file(&text),
    };
    let nb = ipynb::export(&doc, &loc.base);
    let stem = Path::new(&path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Export as Jupyter notebook")
        .set_file_name(format!("{stem}.ipynb"))
        .add_filter("Jupyter notebook", &["ipynb"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let dest = picked
        .into_path()
        .map_err(|e| AppError::Other(e.to_string()))?;
    write_atomic(
        &dest,
        (serde_json::to_string_pretty(&nb)? + "\n").as_bytes(),
    )?;
    Ok(Some(dest.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    #[test]
    fn keeps_existing_notebooks_and_cleans_up_after_bad_files() {
        let d = scratch_dir("ipynb-cmd");
        let file = d.join("Lab.ipynb");
        fs::write(&file, r#"{"nbformat":4,"metadata":{},"cells":[]}"#).unwrap();
        let a = import_one(&file, &d, "MSc").unwrap();
        let b = import_one(&file, &d, "MSc").unwrap();
        assert!(a.ends_with("Lab.tansu") && b.ends_with("Lab (2).tansu"));

        let bad = d.join("Old.ipynb");
        fs::write(&bad, r#"{"nbformat":3,"worksheets":[]}"#).unwrap();
        assert!(import_one(&bad, &d, "MSc").is_err());
        assert!(!d.join("Old.tansu").exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
