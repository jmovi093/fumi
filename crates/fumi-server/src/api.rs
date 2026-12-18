//! Rutas `/api`. Cada una es una envoltura delgada sobre `fumi-core`.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::path::Path;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use fumi_core::collection::join_id;
use fumi_core::http::HttpOptions;
use fumi_core::run::{Overrides, environment_vars};
use fumi_core::{
    Collection, Node, RunOptions, RunResult, run_iterations, run_many, run_request, secrets,
};
use fumi_lang::model::{Environment, Request, Settings};
use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use crate::error::ApiError;
use crate::guard;
use crate::history;
use crate::state::SharedState;

/// Cuerpos mas grandes se recortan antes de mandarlos al navegador.
const MAX_VIEW: usize = 4 * 1024 * 1024;

type Reply<T> = Result<Json<T>, ApiError>;

/// `c`: coleccion (ruta dentro de la raiz). `id`: elemento dentro de ella.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Target {
    c: String,
    id: String,
}

pub fn router(state: SharedState) -> Router {
    Router::new()
        .route("/workspace", get(workspace))
        .route("/collections", post(create_collection))
        .route("/tree", get(tree))
        .route("/request", get(read_request).put(write_request))
        .route("/settings", get(read_settings).put(write_settings))
        .route(
            "/items",
            post(create_item).patch(rename_item).delete(delete_item),
        )
        .route("/items/duplicate", post(duplicate_item))
        .route("/env", get(read_env).put(write_env).delete(delete_env))
        .route("/vars", get(variables))
        .route("/session", axum::routing::delete(reset_session))
        .route("/run", post(run))
        .route("/run-folder", post(run_folder))
        .route("/events", get(events))
        .route("/update", get(update_check))
        .route("/codegen", post(codegen))
        .route("/codegen/languages", get(languages))
        .route("/data", get(data_files))
        .route(
            "/data/file",
            get(read_data).put(write_data).delete(delete_data),
        )
        .route("/history", get(history_list).delete(history_clear))
        .route("/history/entry", get(history_entry))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            guard::token,
        ))
        .with_state(state)
}

#[derive(Serialize)]
struct CollectionInfo {
    path: String,
    name: String,
}

/// Busca colecciones hasta tres niveles por debajo de la raiz.
fn discover(root: &Path, relative: &str, depth: u8, found: &mut Vec<CollectionInfo>) {
    let dir = root.join(relative);
    if let Ok(collection) = Collection::open(&dir) {
        found.push(CollectionInfo {
            path: relative.into(),
            name: collection.name().into(),
        });
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten().take(500) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let skip = name.starts_with('.') || name == "node_modules" || name == "target";
        if !skip && entry.file_type().is_ok_and(|t| t.is_dir()) {
            discover(root, &join_id(relative, &name), depth - 1, found);
        }
    }
}

async fn workspace(State(state): State<SharedState>) -> Json<Value> {
    let mut collections = Vec::new();
    discover(&state.root, "", 3, &mut collections);
    collections.sort_by_key(|c| c.name.to_lowercase());
    Json(json!({
        "root": state.root,
        "collections": collections,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

#[derive(Deserialize)]
struct NewCollection {
    name: String,
}

async fn create_collection(
    State(state): State<SharedState>,
    Json(body): Json<NewCollection>,
) -> Reply<CollectionInfo> {
    let folder = fumi_core::collection::valid_name(&body.name)?.to_string();
    let collection = Collection::create(state.folder(&folder)?, &folder)?;
    Ok(Json(CollectionInfo {
        path: folder,
        name: collection.name().into(),
    }))
}

#[derive(Serialize)]
struct Tree {
    name: String,
    tree: Vec<Node>,
    environments: Vec<String>,
}

async fn tree(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Tree> {
    let collection = state.collection(&t.c)?;
    Ok(Json(Tree {
        name: collection.name().into(),
        tree: collection.tree()?,
        environments: collection.environments()?,
    }))
}

async fn read_request(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Request> {
    Ok(Json(state.collection(&t.c)?.request(&t.id)?))
}

async fn write_request(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(request): Json<Request>,
) -> Reply<Request> {
    let collection = state.collection(&t.c)?;
    collection.save_request(&t.id, &request)?;
    Ok(Json(collection.request(&t.id)?))
}

async fn read_settings(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
) -> Reply<Settings> {
    Ok(Json(state.collection(&t.c)?.settings(&t.id)?))
}

async fn write_settings(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(settings): Json<Settings>,
) -> Reply<Settings> {
    let collection = state.collection(&t.c)?;
    collection.save_settings(&t.id, &settings)?;
    Ok(Json(collection.settings(&t.id)?))
}

#[derive(Deserialize)]
struct NewItem {
    folder: bool,
    #[serde(default)]
    parent: String,
    name: String,
    #[serde(default)]
    url: String,
}

async fn create_item(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(item): Json<NewItem>,
) -> Reply<Value> {
    let collection = state.collection(&t.c)?;
    let id = if item.folder {
        collection.create_folder(&item.parent, &item.name)?
    } else {
        collection.create_request(&item.parent, &item.name, &item.url)?
    };
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn rename_item(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(body): Json<Rename>,
) -> Reply<Value> {
    let id = state.collection(&t.c)?.rename(&t.id, &body.name)?;
    Ok(Json(json!({ "id": id })))
}

async fn duplicate_item(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Value> {
    let id = state.collection(&t.c)?.duplicate(&t.id)?;
    Ok(Json(json!({ "id": id })))
}

async fn delete_item(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Value> {
    state.collection(&t.c)?.delete(&t.id)?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct EnvName {
    #[serde(default)]
    c: String,
    name: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct EnvView {
    #[serde(flatten)]
    env: Environment,
    secret_values: BTreeMap<String, String>,
    /// Cambios de scripts que todavia no estan en el archivo.
    #[serde(skip_deserializing)]
    overrides: Overrides,
}

async fn read_env(State(state): State<SharedState>, Query(q): Query<EnvName>) -> Reply<EnvView> {
    let collection = state.collection(&q.c)?;
    let env = collection.environment(&q.name)?;
    let session = state.session(&collection).await;
    let overrides = session
        .lock()
        .await
        .env_overrides
        .get(&q.name)
        .cloned()
        .unwrap_or_default();
    Ok(Json(EnvView {
        env,
        secret_values: secrets::read(collection.root(), &q.name),
        overrides,
    }))
}

async fn write_env(
    State(state): State<SharedState>,
    Query(q): Query<EnvName>,
    Json(view): Json<EnvView>,
) -> Reply<Value> {
    let collection = state.collection(&q.c)?;
    collection.save_environment(&q.name, &view.env)?;
    secrets::write(collection.root(), &q.name, view.secret_values)?;
    // Lo guardado a mano gana sobre lo que hayan dejado los scripts.
    let session = state.session(&collection).await;
    session.lock().await.env_overrides.remove(&q.name);
    Ok(Json(json!({})))
}

async fn delete_env(State(state): State<SharedState>, Query(q): Query<EnvName>) -> Reply<Value> {
    state.collection(&q.c)?.delete_environment(&q.name)?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct VarsQuery {
    #[serde(default)]
    c: String,
    #[serde(default)]
    id: String,
    env: Option<String>,
}

/// Variables visibles desde una peticion, para resaltarlas en el editor.
async fn variables(State(state): State<SharedState>, Query(q): Query<VarsQuery>) -> Reply<Value> {
    let collection = state.collection(&q.c)?;
    let session = state.session(&collection).await;
    let session = session.lock().await;
    let options = RunOptions {
        environment: q.env.filter(|e| !e.is_empty()),
        ..RunOptions::default()
    };
    let mut vars = serde_json::Map::new();
    let mut add = |source: &str, name: String, value: Value| {
        vars.insert(name, json!({ "value": value, "source": source }));
    };
    let mut folders = Collection::ancestors(&q.id);
    if q.id.is_empty() {
        folders.truncate(1);
    }
    let levels = folders
        .iter()
        .map(|f| collection.settings(f))
        .collect::<Result<Vec<_>, _>>()?;

    for (name, value) in collection.dotenv() {
        add(".env", format!("process.env.{name}"), value.into());
    }
    let pre = |add: &mut dyn FnMut(&str, String, Value),
               source: &str,
               common: &fumi_lang::model::Common| {
        for var in common.vars_pre.iter().filter(|v| v.enabled) {
            add(source, var.key.clone(), var.value.clone().into());
        }
    };
    if let Some(level) = levels.first() {
        pre(&mut add, "coleccion", &level.common);
    }
    for (name, value) in &session.collection_vars {
        add("coleccion", name.clone(), value.clone());
    }
    for (name, value) in environment_vars(&collection, &session, &options)? {
        add("entorno", name, value);
    }
    for level in levels.iter().skip(1) {
        pre(&mut add, "carpeta", &level.common);
    }
    if !q.id.is_empty() && collection.resolve(&q.id)?.is_file() {
        pre(&mut add, "peticion", &collection.request(&q.id)?.common);
    }
    for (name, value) in &session.runtime {
        add("runtime", name.clone(), value.clone());
    }
    Ok(Json(Value::Object(vars)))
}

async fn reset_session(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Value> {
    let collection = state.collection(&t.c)?;
    *state.session(&collection).await.lock().await = Default::default();
    Ok(Json(json!({})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RunBody {
    environment: Option<String>,
    /// Cambios sin guardar del editor.
    draft: Option<Request>,
    insecure: bool,
    timeout_ms: Option<u64>,
    /// Archivo de `datos/` para repetir la ejecucion por cada fila.
    data_file: Option<String>,
    lang: Option<String>,
}

impl RunBody {
    fn options(&self) -> RunOptions {
        RunOptions {
            environment: self.environment.clone().filter(|e| !e.is_empty()),
            http: HttpOptions {
                insecure: self.insecure,
                timeout: self
                    .timeout_ms
                    .map_or(HttpOptions::default().timeout, Duration::from_millis),
                ..HttpOptions::default()
            },
            ..RunOptions::default()
        }
    }
}

#[derive(Serialize)]
struct RunView {
    #[serde(flatten)]
    result: RunResult,
    passed: bool,
    body: Option<String>,
    body_base64: bool,
    truncated: bool,
}

fn view(result: RunResult) -> RunView {
    let mut body = None;
    let mut body_base64 = false;
    let mut truncated = false;
    if let Some(response) = &result.response {
        let bytes = &response.body;
        truncated = bytes.len() > MAX_VIEW;
        let shown = &bytes[..bytes.len().min(MAX_VIEW)];
        body = Some(match std::str::from_utf8(shown) {
            Ok(text) => text.to_string(),
            // El recorte pudo partir un caracter a la mitad.
            Err(e) if truncated && e.valid_up_to() + 4 > shown.len() => {
                String::from_utf8_lossy(&shown[..e.valid_up_to()]).into_owned()
            }
            Err(_) => {
                body_base64 = true;
                base64::engine::general_purpose::STANDARD.encode(shown)
            }
        });
    }
    RunView {
        passed: result.passed(),
        result,
        body,
        body_base64,
        truncated,
    }
}

async fn run(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(body): Json<RunBody>,
) -> Reply<RunView> {
    let collection = state.collection(&t.c)?;
    collection.resolve(&t.id)?;
    let shared = state.session(&collection).await;
    let before = shared.lock().await.clone();
    let mut session = before.clone();
    let result = run_request(
        &collection,
        &t.id,
        body.draft.as_ref(),
        &mut session,
        &body.options(),
    )
    .await?;
    shared.lock().await.merge(&before, session);
    let shown = view(result);
    remember(&collection, &t.id, body.environment.as_deref(), &shown);
    Ok(Json(shown))
}

/// Guarda la respuesta en el historial. Es secundario: nunca falla la peticion.
fn remember(collection: &Collection, id: &str, environment: Option<&str>, shown: &RunView) {
    if let Ok(value) = serde_json::to_value(shown) {
        history::record(collection.root(), id, environment.unwrap_or(""), &value);
    }
}

async fn run_folder(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(body): Json<RunBody>,
) -> Reply<Vec<RunView>> {
    let collection = state.collection(&t.c)?;
    let ids = requests_under(&collection, &t.id)?;
    let shared = state.session(&collection).await;
    let before = shared.lock().await.clone();
    let mut session = before.clone();
    let options = body.options();
    let results = match body.data_file.as_deref().filter(|d| !d.is_empty()) {
        Some(data) => {
            let rows = collection.read_data(data)?;
            if rows.is_empty() {
                return Err(ApiError::bad("el archivo de datos no tiene filas"));
            }
            run_iterations(&collection, &ids, &rows, &mut session, &options, |_| {}).await?
        }
        None => run_many(&collection, &ids, &mut session, &options, |_| {}).await?,
    };
    shared.lock().await.merge(&before, session);
    let shown: Vec<RunView> = results.into_iter().map(view).collect();
    for item in &shown {
        remember(
            &collection,
            &item.result.id,
            body.environment.as_deref(),
            item,
        );
    }
    Ok(Json(shown))
}

/// (id, nombre) de las peticiones debajo de una carpeta.
fn requests_under(
    collection: &Collection,
    folder: &str,
) -> Result<Vec<(String, String)>, ApiError> {
    let tree = collection.tree()?;
    let mut nodes = Vec::new();
    tree.iter().for_each(|n| n.requests(&mut nodes));
    let prefix = format!("{folder}/");
    Ok(nodes
        .into_iter()
        .filter(|n| folder.is_empty() || n.id.starts_with(&prefix))
        .map(|n| (n.id.clone(), n.name.clone()))
        .collect())
}

async fn events(
    State(state): State<SharedState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(state.changes.subscribe()).map(|change| {
        // Si la interfaz se atraso, se le pide que recargue todo.
        let event = match change {
            Ok(change) => Event::default().json_data(change),
            Err(_) => Event::default().json_data(json!({ "path": "" })),
        };
        Ok(event.unwrap_or_default())
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn languages() -> Json<Value> {
    Json(json!(
        fumi_core::codegen::LANGUAGES
            .iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect::<Vec<_>>()
    ))
}

async fn codegen(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
    Json(body): Json<RunBody>,
) -> Reply<Value> {
    let collection = state.collection(&t.c)?;
    let shared = state.session(&collection).await;
    let session = shared.lock().await.clone();
    let (prepared, missing) = fumi_core::prepare_only(
        &collection,
        &t.id,
        body.draft.as_ref(),
        &session,
        &body.options(),
    )?;
    let language = body.lang.as_deref().unwrap_or("curl");
    let code = fumi_core::codegen::generate(language, &prepared).map_err(ApiError::bad)?;
    Ok(Json(json!({ "code": code, "missing": missing })))
}

async fn data_files(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
) -> Reply<Vec<String>> {
    Ok(Json(state.collection(&t.c)?.data_files()?))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct DataTarget {
    c: String,
    name: String,
}

async fn read_data(
    State(state): State<SharedState>,
    Query(t): Query<DataTarget>,
) -> Reply<Vec<fumi_core::vars::Vars>> {
    Ok(Json(state.collection(&t.c)?.read_data(&t.name)?))
}

async fn write_data(
    State(state): State<SharedState>,
    Query(t): Query<DataTarget>,
    Json(rows): Json<Vec<fumi_core::vars::Vars>>,
) -> Reply<Value> {
    state.collection(&t.c)?.save_data(&t.name, &rows)?;
    Ok(Json(json!({})))
}

async fn delete_data(
    State(state): State<SharedState>,
    Query(t): Query<DataTarget>,
) -> Reply<Value> {
    state.collection(&t.c)?.delete_data(&t.name)?;
    Ok(Json(json!({})))
}

async fn history_list(
    State(state): State<SharedState>,
    Query(t): Query<Target>,
) -> Reply<Vec<history::Meta>> {
    let collection = state.collection(&t.c)?;
    collection.resolve(&t.id)?;
    Ok(Json(history::list(collection.root(), &t.id)))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EntryTarget {
    c: String,
    id: String,
    at: u64,
}

async fn history_entry(
    State(state): State<SharedState>,
    Query(t): Query<EntryTarget>,
) -> Reply<history::Entry> {
    let collection = state.collection(&t.c)?;
    history::get(collection.root(), &t.id, t.at)
        .map(Json)
        .ok_or_else(|| {
            ApiError(
                axum::http::StatusCode::NOT_FOUND,
                "esa respuesta ya no esta en el historial".into(),
            )
        })
}

async fn history_clear(State(state): State<SharedState>, Query(t): Query<Target>) -> Reply<Value> {
    let collection = state.collection(&t.c)?;
    history::clear(collection.root(), &t.id);
    Ok(Json(json!({})))
}

/// Version nueva disponible. Se cachea 6 horas para no golpear a GitHub y
/// si falla la consulta se devuelve el error en vez de afirmar "al dia".
async fn update_check() -> Json<Value> {
    use std::sync::Mutex;
    use std::time::Instant;
    static CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
    const TTL: Duration = Duration::from_secs(6 * 3600);

    if let Some((at, value)) = CACHE.lock().ok().and_then(|c| c.clone())
        && at.elapsed() < TTL
    {
        return Json(value);
    }
    let current = env!("CARGO_PKG_VERSION");
    let value = match fumi_core::update::check(current).await {
        Ok(Some(info)) => json!(info),
        Ok(None) => json!({ "current": current, "available": false }),
        // El error no se cachea: el siguiente intento vuelve a consultar.
        Err(error) => {
            return Json(json!({ "current": current, "available": false, "error": error }));
        }
    };
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), value.clone()));
    }
    Json(value)
}
