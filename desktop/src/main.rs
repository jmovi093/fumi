//! Envoltorio de escritorio: levanta el mismo servidor de `firu serve` en un
//! puerto libre de localhost y lo muestra en una ventana. No hay logica propia.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::{App, AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// Archivo que recuerda la ultima carpeta abierta.
fn memory(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("carpeta"))
}

/// Orden: argumento de la linea de comandos, ultima abierta, Documentos/Firu.
fn workspace(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Some(arg) = std::env::args_os().nth(1) {
        return Ok(PathBuf::from(arg));
    }
    let remembered = memory(app).and_then(|file| std::fs::read_to_string(file).ok());
    if let Some(dir) = remembered.map(PathBuf::from).filter(|dir| dir.is_dir()) {
        return Ok(dir);
    }
    let dir = app.path().document_dir()?.join("Firu");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn start_server(root: PathBuf) -> Result<String, Box<dyn std::error::Error>> {
    // Puerto 0: el sistema asigna uno libre. El token es nuevo en cada arranque.
    let listener = tauri::async_runtime::block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let address = listener.local_addr()?;
    let token = firu_server::random_token();
    let config = firu_server::Config {
        root,
        token: token.clone(),
        allowed_hosts: Vec::new(),
    };
    // `app` arranca el vigilante de archivos, que necesita el runtime activo.
    let router = tauri::async_runtime::block_on(async { firu_server::app(config, address) })?;
    tauri::async_runtime::spawn(firu_server::serve(listener, router));
    Ok(format!("http://{address}/#token={token}"))
}

fn choose_folder(app: &AppHandle) {
    let handle = app.clone();
    app.dialog().file().pick_folder(move |folder| {
        let Some(path) = folder.and_then(|f| f.into_path().ok()) else {
            return;
        };
        if let Some(file) = memory(&handle) {
            let saved = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&file, path.to_string_lossy().as_bytes()));
            if saved.is_ok() {
                handle.restart();
            }
        }
    });
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let url = start_server(workspace(&handle)?)?;

    let open = MenuItem::with_id(app, "open", "Abrir carpeta...", true, Some("CmdOrCtrl+O"))?;
    let file = Submenu::with_items(app, "Archivo", true, &[&open])?;
    app.set_menu(Menu::with_items(app, &[&file])?)?;
    app.on_menu_event(|app, event| {
        if event.id() == "open" {
            choose_folder(app);
        }
    });

    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse()?))
        .title("Firu")
        .inner_size(1280.0, 820.0)
        .min_inner_size(420.0, 480.0)
        .build()?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Firu");
}
