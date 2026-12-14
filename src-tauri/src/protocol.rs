//! The `vault://` protocol: lets the webview show images and files from the
//! open vault (`http://vault.localhost/<path>` on Windows) without opening up
//! the whole disk. Every request is checked to stay inside the vault.

use std::fs;

use crate::error::AppResult;
use crate::state::AppState;
use crate::vault::resolve_in_vault;

/// A vault file and its type. `rel` is already percent-decoded.
pub fn read(state: &AppState, rel: &str) -> AppResult<(Vec<u8>, &'static str)> {
    let path = resolve_in_vault(&state.vault_root()?, rel)?;
    Ok((fs::read(path)?, mime_for(rel)))
}

#[cfg(feature = "desktop")]
pub fn handle<R: tauri::Runtime>(
    ctx: tauri::UriSchemeContext<'_, R>,
    req: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    use crate::error::AppError;
    use tauri::http::{header, Response, StatusCode};
    use tauri::Manager;

    let rel = crate::assets::percent_decode(req.uri().path().trim_start_matches('/'));
    let fail = |code| {
        let mut r = Response::new(Vec::new());
        *r.status_mut() = code;
        r
    };
    match read(&ctx.app_handle().state::<AppState>(), &rel) {
        Ok((bytes, mime)) => Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "no-cache")
            .body(bytes)
            .unwrap_or_else(|_| fail(StatusCode::INTERNAL_SERVER_ERROR)),
        Err(AppError::NoVault) => fail(StatusCode::SERVICE_UNAVAILABLE),
        Err(AppError::OutsideVault(_)) => fail(StatusCode::FORBIDDEN),
        Err(_) => fail(StatusCode::NOT_FOUND),
    }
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
