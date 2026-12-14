//! Scanning the vault folder into a tree for the sidebar.
//!
//! Rules:
//! - top-level folders are workspaces (hidden ones such as `.tansu` are skipped)
//! - a folder ending in `.tansu` is a notebook, and we do not look inside it
//! - a plain `.md` file is also shown as a notebook
//! - everything else is ignored by the tree

use std::fs;
use std::path::Path;

use serde::Serialize;

use super::paths::to_rel;
use super::NOTEBOOK_EXT;
use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultTree {
    /// Absolute path of the vault, for display.
    pub root: String,
    /// Folder name of the vault, e.g. `sample-vault`.
    pub name: String,
    pub workspaces: Vec<Workspace>,
    /// Workspaces locked with a password right now (their folder is gone).
    pub locked: Vec<String>,
    /// Every workspace with a password, locked or not.
    pub protected: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub name: String,
    pub path: String,
    pub children: Vec<TreeNode>,
}

/// A row in the tree. `#[serde(tag = "kind")]` adds a `"kind": "folder" | "notebook"`
/// field to the JSON, so TypeScript can tell the two apart.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TreeNode {
    Folder {
        name: String,
        path: String,
        children: Vec<TreeNode>,
    },
    Notebook {
        name: String,
        path: String,
        format: NotebookFormat,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotebookFormat {
    Tansu,
    Markdown,
}

impl TreeNode {
    fn sort_key(&self) -> (u8, String) {
        match self {
            TreeNode::Folder { name, .. } => (0, name.to_lowercase()),
            TreeNode::Notebook { name, .. } => (1, name.to_lowercase()),
        }
    }
}

/// Build the whole tree for the vault at `root`.
pub fn scan_vault(root: &Path) -> AppResult<VaultTree> {
    if !root.is_dir() {
        return Err(AppError::NotAFolder(root.display().to_string()));
    }

    let mut workspaces = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden(&name) || !entry.file_type()?.is_dir() || name.ends_with(NOTEBOOK_EXT) {
            continue;
        }
        workspaces.push(Workspace {
            path: to_rel(root, &entry.path()),
            children: scan_folder(root, &entry.path())?,
            name,
        });
    }
    workspaces.sort_by_key(|w| w.name.to_lowercase());

    Ok(VaultTree {
        root: root.display().to_string(),
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "vault".into()),
        workspaces,
        locked: crate::locking::locked(root),
        protected: crate::locking::protected(root),
    })
}

fn scan_folder(root: &Path, dir: &Path) -> AppResult<Vec<TreeNode>> {
    let mut nodes = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden(&name) {
            continue;
        }
        let path = entry.path();
        let is_dir = entry.file_type()?.is_dir();

        if is_dir && name.ends_with(NOTEBOOK_EXT) {
            nodes.push(TreeNode::Notebook {
                name: name.trim_end_matches(NOTEBOOK_EXT).to_string(),
                path: to_rel(root, &path),
                format: NotebookFormat::Tansu,
            });
        } else if is_dir {
            nodes.push(TreeNode::Folder {
                children: scan_folder(root, &path)?,
                path: to_rel(root, &path),
                name,
            });
        } else if name.to_lowercase().ends_with(".md") {
            nodes.push(TreeNode::Notebook {
                name: name[..name.len() - 3].to_string(),
                path: to_rel(root, &path),
                format: NotebookFormat::Markdown,
            });
        }
    }
    nodes.sort_by_key(TreeNode::sort_key);
    Ok(nodes)
}

/// Every notebook path in the tree, flattened.
pub fn list_notebooks(tree: &VaultTree) -> Vec<String> {
    fn walk(nodes: &[TreeNode], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                TreeNode::Notebook { path, .. } => out.push(path.clone()),
                TreeNode::Folder { children, .. } => walk(children, out),
            }
        }
    }
    let mut out = Vec::new();
    for ws in &tree.workspaces {
        walk(&ws.children, &mut out);
    }
    out
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }

    #[test]
    fn builds_workspaces_folders_and_notebooks() {
        let v = scratch_dir("tree");
        touch(&v.join(".tansu/config.json"));
        touch(&v.join("MSc/DSP/Lecture 05.tansu/notebook.md"));
        touch(&v.join("MSc/DSP/Lecture 05.tansu/assets/fig.png"));
        touch(&v.join("MSc/Thesis.tansu/notebook.md"));
        touch(&v.join("Personal/Reading list.md"));
        touch(&v.join("Personal/photo.jpg"));
        fs::create_dir_all(v.join("Internship")).unwrap();

        let tree = scan_vault(&v).unwrap();
        let names: Vec<_> = tree.workspaces.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Internship", "MSc", "Personal"]);

        // MSc: folder first, then notebook; we never descend into a .tansu bundle.
        let msc = &tree.workspaces[1].children;
        match &msc[0] {
            TreeNode::Folder { name, children, .. } => {
                assert_eq!(name, "DSP");
                assert_eq!(children.len(), 1);
                match &children[0] {
                    TreeNode::Notebook { name, path, format } => {
                        assert_eq!(name, "Lecture 05");
                        assert_eq!(path, "MSc/DSP/Lecture 05.tansu");
                        assert_eq!(*format, NotebookFormat::Tansu);
                    }
                    other => panic!("expected notebook, got {other:?}"),
                }
            }
            other => panic!("expected folder, got {other:?}"),
        }

        // Personal: the .md shows up, the .jpg does not.
        let personal = &tree.workspaces[2].children;
        assert_eq!(personal.len(), 1);
        assert!(matches!(
            &personal[0],
            TreeNode::Notebook {
                format: NotebookFormat::Markdown,
                ..
            }
        ));

        fs::remove_dir_all(&v).unwrap();
    }

    #[test]
    fn missing_vault_is_an_error() {
        let v = scratch_dir("missing").join("nope");
        assert!(scan_vault(&v).is_err());
    }
}
