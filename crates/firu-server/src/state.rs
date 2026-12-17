use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use firu_core::{Collection, Session};
use serde::Serialize;
use tokio::sync::{Mutex, broadcast};

use crate::Config;
use crate::error::ApiError;
use crate::watch;

#[derive(Clone, Serialize)]
pub struct Change {
    /// Ruta relativa a la raiz, con `/`.
    pub path: String,
}

pub struct Inner {
    pub root: PathBuf,
    pub token: String,
    pub hosts: Vec<String>,
    sessions: Mutex<HashMap<PathBuf, Arc<Mutex<Session>>>>,
    pub changes: broadcast::Sender<Change>,
    /// Vive mientras viva el servidor; al soltarse deja de vigilar.
    _watcher: Option<notify::RecommendedWatcher>,
}

pub type AppState = SharedState;

#[derive(Clone)]
pub struct SharedState(Arc<Inner>);

impl std::ops::Deref for SharedState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl SharedState {
    pub fn new(config: Config, address: SocketAddr) -> std::io::Result<Self> {
        let root = dunce::canonicalize(&config.root)?;
        let mut hosts = vec!["localhost".into(), "127.0.0.1".into(), "[::1]".into()];
        if !address.ip().is_unspecified() {
            hosts.push(address.ip().to_string());
        }
        hosts.extend(config.allowed_hosts);
        let (changes, _) = broadcast::channel(64);
        // Si el sistema no permite vigilar, la UI sigue sirviendo con recarga manual.
        let watcher = watch::watch(&root, changes.clone())
            .map_err(|e| eprintln!("aviso: no se vigilan cambios en disco: {e}"))
            .ok();
        Ok(SharedState(Arc::new(Inner {
            root,
            token: config.token,
            hosts,
            sessions: Mutex::default(),
            changes,
            _watcher: watcher,
        })))
    }

    /// `relative` identifica una coleccion dentro de la raiz (`""` es la raiz).
    pub fn folder(&self, relative: &str) -> Result<PathBuf, ApiError> {
        let plain = Path::new(relative)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !plain {
            return Err(ApiError::bad("ruta de coleccion no permitida"));
        }
        Ok(self.root.join(relative))
    }

    pub fn collection(&self, relative: &str) -> Result<Collection, ApiError> {
        let collection = Collection::open(self.folder(relative)?)?;
        if !collection.root().starts_with(&self.root) {
            return Err(ApiError::bad(
                "la coleccion esta fuera de la carpeta abierta",
            ));
        }
        Ok(collection)
    }

    pub async fn session(&self, collection: &Collection) -> Arc<Mutex<Session>> {
        self.sessions
            .lock()
            .await
            .entry(collection.root().to_path_buf())
            .or_default()
            .clone()
    }
}
