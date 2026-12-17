//! Contenido de los bloques diccionario: `clave: valor`.

use serde::{Deserialize, Serialize};

use crate::block::{indent, outdent};

fn enabled_default() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    #[serde(default)]
    pub value: String,
    /// Las claves con `~` delante estan deshabilitadas.
    #[serde(default = "enabled_default")]
    pub enabled: bool,
    /// Lineas `@algo(...)` que preceden al par, tal cual.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<String>,
}

impl Entry {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Entry {
            key: key.into(),
            value: value.into(),
            enabled: true,
            annotations: Vec::new(),
        }
    }
}

/// `loose_keys`: el bloque `assert` usa expresiones como clave y no las entrecomilla.
pub fn parse_entries(inner: &str, loose_keys: bool) -> Vec<Entry> {
    let mut lines = inner.split('\n').peekable();
    let mut entries = Vec::new();
    let mut annotations: Vec<String> = Vec::new();

    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_annotation(trimmed) {
            let mut annotation = trimmed.to_string();
            // `@description(''' ... ''')` puede ocupar varias lineas.
            if trimmed.matches("'''").count() == 1 {
                for more in lines.by_ref() {
                    annotation.push('\n');
                    annotation.push_str(more);
                    if more.contains("'''") {
                        break;
                    }
                }
            }
            annotations.push(annotation);
            continue;
        }

        let (enabled, rest) = match trimmed.strip_prefix('~') {
            Some(rest) => (false, rest),
            None => (true, trimmed),
        };
        let (key, after) = split_key(rest, loose_keys);
        let mut value = after.trim().to_string();

        if value == "'''" {
            let mut body = Vec::new();
            let mut suffix = "";
            for more in lines.by_ref() {
                if let Some(rest) = more.trim_start().strip_prefix("'''") {
                    suffix = rest.trim();
                    break;
                }
                body.push(more);
            }
            value = outdent(&body.join("\n"), 4);
            if !suffix.is_empty() {
                value.push(' ');
                value.push_str(suffix);
            }
        }

        entries.push(Entry {
            key,
            value,
            enabled,
            annotations: std::mem::take(&mut annotations),
        });
    }
    entries
}

fn is_annotation(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('@') else {
        return false;
    };
    let name_end = rest.find(['(', ' ', ':']).unwrap_or(rest.len());
    // `@algo: valor` seria un par cuya clave empieza con @.
    name_end > 0 && !rest[name_end..].starts_with(':')
}

fn split_key(rest: &str, loose_keys: bool) -> (String, &str) {
    if !loose_keys && let Some(quoted) = rest.strip_prefix('"') {
        let mut key = String::new();
        let mut chars = quoted.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' if chars.peek().is_some_and(|(_, n)| *n == '"') => {
                    key.push('"');
                    chars.next();
                }
                '"' => {
                    let after = &quoted[i + 1..];
                    let value = after.split_once(':').map_or("", |(_, v)| v);
                    return (key, value);
                }
                other => key.push(other),
            }
        }
    }
    match rest.split_once(':') {
        Some((key, value)) => (key.trim().to_string(), value),
        None => (rest.trim().to_string(), ""),
    }
}

fn write_key(key: &str, loose_keys: bool) -> String {
    if !loose_keys && key.contains([':', '"', '{', '}', ' ']) {
        format!("\"{}\"", key.replace('"', "\\\""))
    } else {
        key.to_string()
    }
}

pub fn write_entries(entries: &[Entry], loose_keys: bool) -> String {
    let mut out = Vec::new();
    for entry in entries {
        for annotation in &entry.annotations {
            out.push(format!("  {annotation}"));
        }
        let tilde = if entry.enabled { "" } else { "~" };
        let key = write_key(&entry.key, loose_keys);
        let value = entry.value.replace("\r\n", "\n");
        if value.contains('\n') {
            // El sufijo @contentType va fuera de las comillas triples.
            let (body, suffix) = match value.rfind(" @contentType(") {
                Some(pos) if value.ends_with(')') => (&value[..pos], &value[pos..]),
                _ => (value.as_str(), ""),
            };
            out.push(format!(
                "  {tilde}{key}: '''\n{}\n  '''{suffix}",
                indent(body, 4)
            ));
        } else {
            out.push(format!("  {tilde}{key}: {value}"));
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_quoted_and_multiline() {
        let inner =
            "  ~x-debug: 1\n  \"clave con: dos puntos\": v\n  nota: '''\n    uno\n      dos\n  '''";
        let entries = parse_entries(inner, false);
        assert_eq!(entries[0].key, "x-debug");
        assert!(!entries[0].enabled);
        assert_eq!(entries[1].key, "clave con: dos puntos");
        assert_eq!(entries[1].value, "v");
        assert_eq!(entries[2].value, "uno\n  dos");
        assert_eq!(
            parse_entries(&write_entries(&entries, false), false),
            entries
        );
    }

    #[test]
    fn annotations_stay_with_their_pair() {
        let inner = "  @description('token de prueba')\n  @number\n  intentos: 3\n  b: 2";
        let entries = parse_entries(inner, false);
        assert_eq!(entries[0].annotations.len(), 2);
        assert!(entries[1].annotations.is_empty());
    }
}
