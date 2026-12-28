//! Declarative custom JSON metric widgets configured via `[[widgets]]` in `config.toml`.
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum number of custom widgets loaded from `config.toml`.
pub const MAX: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetCfg {
    pub name: String,
    /// Local JSON file path.
    pub file: String,
    /// Remote HTTPS JSON URL (HTTP URLs are ignored).
    pub url: String,
    /// Dotted path into the JSON document, e.g. `USDBRL.bid` or `items.0.value`.
    pub path: String,
    pub prefix: String,
    pub suffix: String,
    /// Optional HTTPS link opened when the widget row is clicked.
    pub link: String,
}

impl WidgetCfg {
    pub fn source_is_remote(&self) -> bool {
        !self.url.is_empty()
    }
    pub fn valid(&self) -> bool {
        if self.name.trim().is_empty() {
            return false;
        }
        if !self.url.is_empty() {
            return self.url.starts_with("https://");
        }
        !self.file.trim().is_empty()
    }
}

/// Walks a dotted path into `json` and formats the value as a short display string.
pub fn extract(json: &str, path: &str) -> Option<String> {
    let mut cur: Value = serde_json::from_str(json).ok()?;
    for seg in path.split('.').map(str::trim).filter(|s| !s.is_empty()) {
        cur = match cur {
            Value::Object(mut m) => m.remove(seg)?,
            Value::Array(mut a) => {
                let i: usize = seg.parse().ok()?;
                if i < a.len() {
                    a.swap_remove(i)
                } else {
                    return None;
                }
            }
            _ => return None,
        };
    }
    let out = match cur {
        Value::String(s) => s,
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else if let Some(f) = n.as_f64() {
                let r = (f * 100.0).round() / 100.0;
                if r.fract().abs() < 1e-9 {
                    format!("{r:.0}")
                } else {
                    format!("{r:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
                }
            } else {
                n.to_string()
            }
        }
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_dotted_paths() {
        let j = r#"{"USDBRL":{"bid":"5.42"},"items":[{"val":42.5},{"ok":true}]}"#;
        assert_eq!(extract(j, "USDBRL.bid").as_deref(), Some("5.42"));
        assert_eq!(extract(j, "items.0.val").as_deref(), Some("42.5"));
        assert_eq!(extract(j, "items.1.ok").as_deref(), Some("true"));
        assert_eq!(extract(j, "missing.path"), None);
    }

    #[test]
    fn enforces_https_for_remote_sources() {
        let http = WidgetCfg { name: "Bad".into(), url: "http://example.com/a.json".into(), ..Default::default() };
        assert!(!http.valid());
        let https = WidgetCfg { name: "Good".into(), url: "https://example.com/a.json".into(), ..Default::default() };
        assert!(https.valid());
    }
}
