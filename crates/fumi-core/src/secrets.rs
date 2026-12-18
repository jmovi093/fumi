//! Valores de las variables secretas. Viven fuera de la coleccion, en
//! `~/.config/fumi/secrets/`, para que nunca terminen en un commit.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{IoContext, Result};

type ByEnvironment = BTreeMap<String, BTreeMap<String, String>>;

pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FUMI_CONFIG_DIR") {
        return dir.into();
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .unwrap_or_default();
    let config = PathBuf::from(home).join(".config");
    let dir = config.join("fumi");
    // El programa se llamaba Firu: se traen sus secretos, token e historial una sola vez.
    let legacy = config.join("firu");
    if !dir.exists() && legacy.is_dir() {
        let _ = fs::rename(&legacy, &dir);
    }
    dir
}

/// Nombre de archivo estable por coleccion (FNV-1a sobre su ruta).
fn file_for(collection: &Path) -> PathBuf {
    let hash = collection
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    config_dir()
        .join("secrets")
        .join(format!("{hash:016x}.json"))
}

fn load(collection: &Path) -> ByEnvironment {
    fs::read_to_string(file_for(collection))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn read(collection: &Path, environment: &str) -> BTreeMap<String, String> {
    load(collection).remove(environment).unwrap_or_default()
}

pub fn write(collection: &Path, environment: &str, values: BTreeMap<String, String>) -> Result<()> {
    let mut all = load(collection);
    all.insert(environment.into(), values);
    let path = file_for(collection);
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).at(dir)?;
    let text = serde_json::to_string_pretty(&all).unwrap_or_default();
    crate::collection::write_atomic(&path, &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).at(&path)?;
    }
    Ok(())
}
