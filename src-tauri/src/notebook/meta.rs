//! `meta.json` inside a `.tansu` bundle. Unknown fields are kept untouched.

use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::clock::now_iso;
use crate::error::AppResult;
use crate::fsutil::write_atomic;

pub fn load(bundle: &Path) -> Option<Value> {
    let text = fs::read_to_string(bundle.join("meta.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Update `modified` (and `revision` when `bump`), creating the file if needed.
pub fn touch(bundle: &Path, title: Option<&str>, bump: bool) -> AppResult<Value> {
    let mut meta = match load(bundle) {
        Some(Value::Object(m)) => m,
        _ => fresh(bundle, title),
    };
    let now = now_iso();
    meta.insert("modified".into(), json!(now));
    if bump {
        let rev = meta.get("revision").and_then(Value::as_u64).unwrap_or(0);
        meta.insert("revision".into(), json!(rev + 1));
    }
    if let Some(t) = title {
        meta.insert("title".into(), json!(t));
    }
    let value = Value::Object(meta);
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    write_atomic(&bundle.join("meta.json"), text.as_bytes())?;
    Ok(value)
}

/// Set one top-level key (e.g. `params`), keeping everything else.
/// `null` removes the key.
pub fn set_key(bundle: &Path, key: &str, value: Value) -> AppResult<Value> {
    let mut meta = match load(bundle) {
        Some(Value::Object(m)) => m,
        _ => fresh(bundle, None),
    };
    if value.is_null() {
        meta.remove(key);
    } else {
        meta.insert(key.into(), value);
    }
    let value = Value::Object(meta);
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    write_atomic(&bundle.join("meta.json"), text.as_bytes())?;
    Ok(value)
}

/// Give the notebook an id if it has none.
pub fn ensure_id(bundle: &Path) -> AppResult<()> {
    let has_id = load(bundle).is_some_and(|m| m.get("id").is_some_and(Value::is_string));
    if !has_id {
        set_key(bundle, "id", json!(new_id()))?;
    }
    Ok(())
}

fn fresh(bundle: &Path, title: Option<&str>) -> Map<String, Value> {
    let name = bundle
        .file_name()
        .map(|n| n.to_string_lossy().trim_end_matches(".tansu").to_string())
        .unwrap_or_default();
    let now = now_iso();
    let mut m = Map::new();
    m.insert("id".into(), json!(new_id()));
    m.insert("title".into(), json!(title.unwrap_or(&name)));
    m.insert("created".into(), json!(now));
    m.insert("modified".into(), json!(now));
    m.insert("template".into(), Value::Null);
    m.insert("tags".into(), json!([]));
    m.insert("revision".into(), json!(0));
    m
}

/// A short random-looking id like `nb-3f9a1c07`.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // RandomState is seeded randomly per process: good enough for ids.
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    format!("nb-{:08x}", h.finish() as u32)
}
