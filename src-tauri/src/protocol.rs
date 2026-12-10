//! The `vault://` protocol: lets the webview show images and files from the
//! open vault (`http://vault.localhost/<path>` on Windows) without opening up
//! the whole disk. Every request is checked to stay inside the vault.

use std::fs;

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext};

use crate::assets::percent_decode;
use crate::state::AppState;
use crate::vault::resolve_in_vault;

pub fn handle<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    req: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let state = ctx.app_handle().state::<AppState>();
    let Ok(root) = state.vault_root() else {
        return status(StatusCode::SERVICE_UNAVAILABLE);
    };
    let rel = percent_decode(req.uri().path().trim_start_matches('/'));
    let Ok(path) = resolve_in_vault(&root, &rel) else {
        return status(StatusCode::FORBIDDEN);
    };
    match fs::read(&path) {
        Ok(bytes) => Response::builder()
            .header(header::CONTENT_TYPE, mime_for(&rel))
            .header(header::CACHE_CONTROL, "no-cache")
            .body(bytes)
            .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR)),
        Err(_) => status(StatusCode::NOT_FOUND),
    }
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    let mut r = Response::new(Vec::new());
    *r.status_mut() = code;
    r
}

pub fn mime_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "pdf" => "application/pdf",
        "csv" => "text/csv; charset=utf-8",
        "json" => "application/json",
        "txt" | "md" | "vcd" | "log" | "v" | "sv" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
