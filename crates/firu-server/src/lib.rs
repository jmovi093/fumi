//! Servidor local: la API que usa la interfaz, y la interfaz misma.

mod api;
pub mod demo;
mod error;
mod guard;
mod state;
mod ui;
mod watch;

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Router;
use tokio::net::TcpListener;

pub use state::AppState;

pub struct Config {
    /// Carpeta que se puede ver y editar. Nada fuera de ella es accesible.
    pub root: PathBuf,
    pub token: String,
    /// Nombres extra aceptados en el header `Host` (por ejemplo el de Tailscale).
    pub allowed_hosts: Vec<String>,
}

pub fn app(config: Config, address: SocketAddr) -> std::io::Result<Router> {
    let state = AppState::new(config, address)?;
    Ok(Router::new()
        .nest("/api", api::router(state.clone()))
        .fallback(ui::serve)
        .layer(axum::middleware::from_fn_with_state(state, guard::host)))
}

pub async fn serve(listener: TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}

/// Token estable entre reinicios, para que el enlace guardado siga sirviendo.
pub fn load_or_create_token() -> std::io::Result<String> {
    let dir = firu_core::secrets::config_dir();
    let path = dir.join("token");
    if let Ok(token) = std::fs::read_to_string(&path) {
        let token = token.trim();
        if token.len() >= 16 {
            return Ok(token.to_string());
        }
    }
    let token = random_token();
    std::fs::create_dir_all(&dir)?;
    std::fs::write(&path, &token)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(token)
}

/// `RandomState` se siembra con aleatoriedad del sistema operativo.
pub fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    (0..2)
        .map(|i| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u32(i);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}
