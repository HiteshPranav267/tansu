//! Export (SPEC 5 "Work & reports"): the frontend turns notebooks into a
//! Typst or HTML document; this module puts it in a job folder under the app
//! data dir with the files it needs, compiles it (Typst → PDF, pandoc →
//! DOCX, or inlines images for one-file HTML) and saves the result where the
//! user picks.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::notebook::locate;
use crate::engines::process::run_capture;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// The Typst template with both styles (Blueprint and Clean Print).
const STYLE: &str = include_str!("../../export/tansu.typ");

#[derive(Deserialize)]
pub struct ExportText {
    pub path: String,
    pub text: String,
}

#[derive(Deserialize)]
pub struct ExportAsset {
    pub notebook: String,
    pub rel: String,
    /// Where it goes in the job folder (`n0/assets/x.png`).
    #[serde(rename = "as")]
    pub dest: String,
}

#[derive(Deserialize)]
pub struct ExportJob {
    pub format: String,
    pub files: Vec<ExportText>,
    pub assets: Vec<ExportAsset>,
    #[serde(default)]
    pub bib: bool,
}

#[derive(Serialize)]
pub struct ExportTools {
    pub typst: Option<String>,
    pub pandoc: Option<String>,
}

fn version_of(tool: &str) -> Option<String> {
    let (ok, text) = run_capture(
        &[tool.to_string(), "--version".to_string()],
        Duration::from_secs(10),
    )
    .ok()?;
    ok.then(|| text.lines().next().unwrap_or(tool).trim().to_string())
}

/// Which export tools are installed (Typst for PDF, pandoc for DOCX).
#[tauri::command]
pub async fn export_tools() -> AppResult<ExportTools> {
    tauri::async_runtime::spawn_blocking(|| ExportTools {
        typst: version_of("typst"),
        pandoc: version_of("pandoc"),
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))
}

/// A relative path that stays inside the folder it is joined to.
fn safe_rel(p: &str) -> AppResult<PathBuf> {
    let path = Path::new(p);
    let ok = !p.is_empty() && path.components().all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(path.to_path_buf())
    } else {
        Err(AppError::Other(format!("bad export path: {p}")))
    }
}

fn jobs_dir(data: &Path) -> PathBuf {
    data.join("export")
}

fn job_dir(data: &Path, id: &str) -> AppResult<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Other("bad export id".into()));
    }
    Ok(jobs_dir(data).join(id))
}

fn output_of(dir: &Path) -> AppResult<PathBuf> {
    ["pdf", "html", "docx"]
        .iter()
        .map(|ext| dir.join(format!("out.{ext}")))
        .find(|p| p.is_file())
        .ok_or_else(|| AppError::Other("the export is gone; build it again".into()))
}

/// Build an export; returns its id. Slow work (Typst, pandoc) runs off the
/// main thread.
#[tauri::command]
pub async fn export_build(state: State<'_, AppState>, job: ExportJob) -> AppResult<String> {
    let root = state.vault_root()?;
    let data = state.data_dir();
    tauri::async_runtime::spawn_blocking(move || build(&root, &data, job))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

fn build(root: &Path, data: &Path, job: ExportJob) -> AppResult<String> {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
        .to_string();
    // Only the newest export is kept: these folders are our own scratch space.
    if let Ok(rd) = fs::read_dir(jobs_dir(data)) {
        for e in rd.flatten() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    let dir = job_dir(data, &id)?;
    fs::create_dir_all(&dir)?;

    for f in &job.files {
        let dest = dir.join(safe_rel(&f.path)?);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(dest, &f.text)?;
    }
    let mut copied: Vec<(String, PathBuf)> = Vec::new();
    for a in &job.assets {
        let loc = locate(root, &a.notebook)?;
        let src = loc.base.join(safe_rel(&a.rel)?);
        let dest = dir.join(safe_rel(&a.dest)?);
        if !src.is_file() {
            continue; // a missing image is left out rather than failing the export
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dest)?;
        copied.push((a.dest.clone(), dest));
    }
    let bib = root.join("references.bib");
    if job.bib && bib.is_file() {
        fs::copy(&bib, dir.join("refs.bib"))?;
    }

    match job.format.as_str() {
        "pdf" => {
            fs::write(dir.join("tansu.typ"), STYLE)?;
            let args = [
                "typst".to_string(),
                "compile".to_string(),
                "--root".to_string(),
                dir.display().to_string(),
                dir.join("main.typ").display().to_string(),
                dir.join("out.pdf").display().to_string(),
            ];
            run_tool(&args, &dir, "Typst", "winget install Typst.Typst")?;
        }
        "docx" => {
            let args = [
                "pandoc".to_string(),
                dir.join("index.html").display().to_string(),
                "-f".to_string(),
                "html".to_string(),
                "-t".to_string(),
                "docx".to_string(),
                format!("--resource-path={}", dir.display()),
                "-o".to_string(),
                dir.join("out.docx").display().to_string(),
            ];
            run_tool(
                &args,
                &dir,
                "pandoc",
                "winget install JohnMacFarlane.Pandoc",
            )?;
        }
        "html" => {
            let mut html = fs::read_to_string(dir.join("index.html"))?;
            for (name, path) in &copied {
                let needle = format!("src=\"{name}\"");
                if html.contains(&needle) {
                    let uri = data_uri(path)?;
                    html = html.replace(&needle, &format!("src=\"{uri}\""));
                }
            }
            fs::write(dir.join("out.html"), html)?;
        }
        other => return Err(AppError::Other(format!("unknown export format {other}"))),
    }
    Ok(id)
}

fn run_tool(args: &[String], dir: &Path, name: &str, hint: &str) -> AppResult<()> {
    match run_capture(args, Duration::from_secs(180)) {
        Ok((true, _)) => Ok(()),
        Ok((false, text)) => {
            // Paths in the job folder mean nothing to the user; shorten them.
            let shown = text.replace(&dir.display().to_string(), "");
            Err(AppError::Other(format!("{name} failed:\n{}", shown.trim())))
        }
        Err(e)
            if e.contains("program not found")
                || e.contains("cannot find")
                || e.contains("os error 2") =>
        {
            Err(AppError::Other(format!(
                "{name} not found — install it ({hint}) and add it to PATH."
            )))
        }
        Err(e) => Err(AppError::Other(format!("{name}: {e}"))),
    }
}

fn mime_of(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

fn data_uri(path: &Path) -> AppResult<String> {
    let bytes = fs::read(path)?;
    Ok(format!("data:{};base64,{}", mime_of(path), base64(&bytes)))
}

/// Standard base64 (RFC 4648) with padding.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].iter().enumerate() {
            if i <= chunk.len() {
                out.push(T[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The built file, as raw bytes (for the PDF preview).
#[tauri::command]
pub fn export_bytes(state: State<'_, AppState>, id: String) -> AppResult<tauri::ipc::Response> {
    let dir = job_dir(&state.data_dir(), &id)?;
    Ok(tauri::ipc::Response::new(fs::read(output_of(&dir)?)?))
}

/// Ask where to save, then copy the built file there. `None` if cancelled.
#[tauri::command]
pub async fn export_save(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<Option<String>> {
    let out = output_of(&job_dir(&state.data_dir(), &id)?)?;
    let ext = out
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("pdf")
        .to_string();
    let base: String = name
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Export")
        .set_file_name(format!("{}.{ext}", base.trim()))
        .add_filter(ext.to_uppercase(), &[ext.as_str()])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let dest = picked
        .into_path()
        .map_err(|e| AppError::Other(e.to_string()))?;
    crate::fsutil::write_atomic(&dest, &fs::read(&out)?)?;
    Ok(Some(dest.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn export_paths_stay_inside() {
        assert!(safe_rel("n0/assets/a.png").is_ok());
        assert!(safe_rel("../x").is_err());
        assert!(safe_rel("/etc/x").is_err());
        assert!(safe_rel("C:/x").is_err());
        assert!(job_dir(Path::new("d"), "12a").is_err());
    }
}
