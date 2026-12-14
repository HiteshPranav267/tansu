//! Is an engine's tool installed? Runs the manifest's `detect` command once
//! and remembers the answer until the user presses "Test" again.

use std::time::Duration;

use serde::Serialize;

use super::manifest::{split_args, Kind, Manifest};
use super::process::run_capture;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub found: bool,
    /// First line the tool printed, usually its version.
    pub version: Option<String>,
    pub error: Option<String>,
}

pub fn detect(m: &Manifest) -> Detection {
    // Phones can't start other programs; code runs on the computer.
    if cfg!(not(feature = "desktop")) && m.kind != Kind::Builtin {
        return Detection {
            found: false,
            version: None,
            error: Some("runs on the computer".into()),
        };
    }
    let Some(line) = m.detect.as_deref() else {
        return Detection {
            found: true,
            version: None,
            error: None,
        };
    };
    let args = split_args(line);
    if args.is_empty() {
        return Detection {
            found: false,
            version: None,
            error: Some("empty detect command".into()),
        };
    }
    match run_capture(&args, Duration::from_secs(15)) {
        Ok((ok, text)) => {
            let first = text.lines().map(str::trim).find(|l| !l.is_empty());
            Detection {
                found: ok,
                version: first.map(|l| l.chars().take(80).collect()),
                error: (!ok).then(|| text.lines().last().unwrap_or("failed").trim().to_string()),
            }
        }
        Err(e) => Detection {
            found: false,
            version: None,
            error: Some(e),
        },
    }
}
