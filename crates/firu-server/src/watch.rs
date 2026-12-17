//! Avisa a la interfaz cuando cambian archivos de una coleccion.

use std::path::Path;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::broadcast::Sender;

use crate::state::Change;

pub fn watch(root: &Path, changes: Sender<Change>) -> notify::Result<RecommendedWatcher> {
    let base = root.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        for path in event.paths {
            let Ok(relative) = path.strip_prefix(&base) else {
                continue;
            };
            let name = relative.to_string_lossy().replace('\\', "/");
            let relevant = !name.split('/').any(|p| p == ".git" || p == "node_modules")
                && !name.ends_with(".firu-tmp");
            if relevant {
                // Sin interfaces conectadas no hay a quien avisar.
                let _ = changes.send(Change { path: name });
            }
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}
