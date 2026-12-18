//! Aviso de version nueva: consulta la ultima release publica de GitHub.
//!
//! Solo avisa; no descarga ni instala nada. El repo es publico, asi que no
//! hace falta token.

use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const REPO: &str = "jmovi093/fumi";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    /// Pagina de la release (notas y descargas).
    pub url: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// `"v1.2.3-beta"` -> `[1, 2, 3]`. Lo que no es numero cuenta como 0.
fn parse(version: &str) -> Vec<u64> {
    let core = version.trim().trim_start_matches('v');
    let core = core.split(['-', '+']).next().unwrap_or("");
    core.split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// `true` si `latest` es estrictamente mayor que `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse(latest), parse(current));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// Consulta GitHub. `Ok(None)` si el repo todavia no tiene releases.
pub async fn check(current: &str) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("fumi/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("GitHub respondio {}", response.status()));
    }
    let text = response.text().await.map_err(|e| e.to_string())?;
    let release: Release = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let latest = release.tag_name.trim_start_matches('v').to_string();
    let notes: String = release
        .body
        .unwrap_or_default()
        .chars()
        .take(2000)
        .collect();
    Ok(Some(UpdateInfo {
        available: is_newer(&latest, current),
        current: current.into(),
        latest,
        url: release.html_url,
        notes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.1.1", "0.1"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("0.10.0-beta", "0.10.0"));
    }
}
