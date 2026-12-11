//! Reading the useful fields out of YAML front matter.

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontInfo {
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub workspace: Option<String>,
    pub due: Option<String>,
    /// `date: 2026-12-11` (daily logs).
    pub date: Option<String>,
    /// `type: part` marks a component card.
    pub kind: Option<String>,
    /// `part: LM358`, the name `[[part:LM358]]` finds.
    pub part: Option<String>,
}

impl FrontInfo {
    /// `raw` is the whole block including the `---` lines. Bad YAML gives empty info.
    pub fn from_raw(raw: Option<&str>) -> Self {
        let Some(raw) = raw else {
            return Self::default();
        };
        let inner: String = raw
            .lines()
            .skip(1)
            .filter(|l| l.trim_end() != "---" && l.trim_end() != "...")
            .collect::<Vec<_>>()
            .join("\n");
        let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(&inner) else {
            return Self::default();
        };
        let text = |key: &str| -> Option<String> {
            match value.get(key)? {
                serde_yaml::Value::String(s) => Some(s.clone()),
                serde_yaml::Value::Number(n) => Some(n.to_string()),
                serde_yaml::Value::Bool(b) => Some(b.to_string()),
                _ => None,
            }
        };
        let tags = match value.get("tags") {
            Some(serde_yaml::Value::Sequence(items)) => items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
            Some(serde_yaml::Value::String(s)) => s
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect(),
            _ => Vec::new(),
        };
        Self {
            title: text("title"),
            tags,
            workspace: text("workspace"),
            due: text("due"),
            date: text("date"),
            kind: text("type"),
            part: text("part"),
        }
    }
}
