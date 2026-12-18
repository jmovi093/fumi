//! Envoltorio de escritorio: levanta el mismo servidor de `fumi serve` en un
//! puerto libre de localhost y lo muestra en una ventana. No hay logica propia.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::webview::DownloadEvent;
use tauri::{App, AppHandle, Manager, Webview, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// Archivo que recuerda la ultima carpeta abierta.
fn memory(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("carpeta"))
}

/// Orden: argumento de la linea de comandos, ultima abierta, Documentos/Fumi (o ~/Fumi).
fn workspace(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Some(arg) = std::env::args_os().nth(1) {
        return Ok(PathBuf::from(arg));
    }
    let remembered = memory(app).and_then(|file| std::fs::read_to_string(file).ok());
    if let Some(dir) = remembered.map(PathBuf::from).filter(|dir| dir.is_dir()) {
        return Ok(dir);
    }
    // En un Linux sin carpetas XDG configuradas no hay "Documentos": se usa el home.
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().home_dir())?;
    // Antes la carpeta se llamaba Firu: si existe y la nueva no, se sigue usando.
    let dir = [base.join("Fumi"), base.join("Firu")]
        .into_iter()
        .find(|d| d.is_dir())
        .unwrap_or_else(|| base.join("Fumi"));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn start_server(root: PathBuf) -> Result<String, Box<dyn std::error::Error>> {
    // Puerto 0: el sistema asigna uno libre. El token es nuevo en cada arranque.
    let listener = tauri::async_runtime::block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let address = listener.local_addr()?;
    let token = fumi_server::random_token();
    let config = fumi_server::Config {
        root,
        token: token.clone(),
        allowed_hosts: Vec::new(),
    };
    // `app` arranca el vigilante de archivos, que necesita el runtime activo.
    let router = tauri::async_runtime::block_on(async { fumi_server::app(config, address) })?;
    tauri::async_runtime::spawn(fumi_server::serve(listener, router));
    Ok(format!("http://{address}/#token={token}"))
}

/// Lo llama la interfaz (boton o Ctrl+O): ya no hay menu nativo.
#[tauri::command]
fn open_folder(app: AppHandle) {
    choose_folder(&app);
}

/// Abre la pagina de la release en el navegador. Solo acepta enlaces del
/// propio repo: la interfaz muestra texto de GitHub y no debe poder abrir
/// cualquier cosa.
#[tauri::command]
fn open_release(url: String) {
    if !url.starts_with("https://github.com/jmovi093/fumi/") {
        return;
    }
    let (program, args): (&str, &[&str]) = if cfg!(target_os = "windows") {
        ("explorer", &[])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let _ = std::process::Command::new(program).args(args).arg(url).spawn();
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

/// No pisa un archivo que ya existe: respuesta.json, respuesta (1).json...
fn free_name(dir: &Path, name: &Path) -> PathBuf {
    // WebKit propone "a (1).json" si ya hay un "a.json" donde el guardaria:
    // se quita ese sufijo para numerar segun la carpeta que de verdad se usa.
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let stem = stem
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(_, n)| n.parse::<u32>().is_ok())
        .map_or(&*stem, |(base, _)| base);
    let extension = name
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut candidate = dir.join(format!("{stem}{extension}"));
    let mut n = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}){extension}"));
        n += 1;
    }
    candidate
}

/// La ventana nativa no tiene gestor de descargas: sin esto, "Descargar" no hace nada.
fn downloads(app: AppHandle) -> impl Fn(Webview, DownloadEvent<'_>) -> bool + Send + Sync {
    // En Linux el evento final no trae la ruta: se recuerda la que se eligio.
    let chosen = Mutex::new(PathBuf::new());
    move |_, event| {
        match event {
            DownloadEvent::Requested { destination, .. } => {
                let dir = app.path().download_dir().or_else(|_| app.path().home_dir());
                if let Ok(dir) = dir {
                    let name = destination.file_name().unwrap_or("respuesta".as_ref());
                    *destination = free_name(&dir, Path::new(name));
                    if let Ok(mut chosen) = chosen.lock() {
                        chosen.clone_from(destination);
                    }
                }
            }
            DownloadEvent::Finished { success, .. } => {
                let path = chosen.lock().map(|p| p.clone()).unwrap_or_default();
                let message = if success {
                    format!("Guardado en {}", path.display())
                } else {
                    "No se pudo guardar el archivo.".into()
                };
                app.dialog().message(message).title("Descarga").show(|_| {});
            }
            _ => {}
        }
        true
    }
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let url = start_server(workspace(&handle)?)?;

    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse()?))
        .title("Fumi")
        // La interfaz dibuja su propia barra de titulo (ver ui/src/desktop.ts).
        .decorations(false)
        .initialization_script("window.__FUMI_DESKTOP__ = true;")
        .inner_size(1280.0, 820.0)
        .min_inner_size(420.0, 480.0)
        // En pantallas chicas la ventana no debe salirse ni tapar los botones de abajo.
        .center()
        .prevent_overflow()
        .on_download(downloads(handle))
        .build()?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![open_folder, open_release])
        .setup(setup)
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Fumi");
}
