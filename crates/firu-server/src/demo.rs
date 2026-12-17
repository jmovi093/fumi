//! API de juguete en memoria para probar Firu sin internet.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::IntoResponse;
use axum::routing::{any, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const TOKEN: &str = "token-de-demostracion";

#[derive(Clone, Serialize)]
struct Product {
    id: u32,
    nombre: String,
    precio: f64,
    categoria: String,
}

#[derive(Deserialize)]
struct NewProduct {
    nombre: String,
    precio: f64,
    #[serde(default)]
    categoria: String,
}

type Db = Arc<Mutex<Vec<Product>>>;

fn seed() -> Vec<Product> {
    [
        ("Teclado mecanico", 45_000.0, "Perifericos"),
        ("Monitor 27 pulgadas", 180_000.0, "Pantallas"),
        ("Cafe de Tarrazu 500 g", 6_500.0, "Despensa"),
    ]
    .iter()
    .zip(1..)
    .map(|((nombre, precio, categoria), id)| Product {
        id,
        nombre: (*nombre).into(),
        precio: *precio,
        categoria: (*categoria).into(),
    })
    .collect()
}

fn error(status: StatusCode, message: &str) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "error": message })))
}

fn authorized(headers: &HeaderMap) -> Result<(), (StatusCode, Json<Value>)> {
    let expected = format!("Bearer {TOKEN}");
    if headers
        .get("authorization")
        .is_some_and(|v| v == expected.as_str())
    {
        Ok(())
    } else {
        Err(error(StatusCode::UNAUTHORIZED, "falta un token valido"))
    }
}

async fn login(Json(body): Json<Value>) -> impl IntoResponse {
    if body["usuario"] == "demo" && body["clave"] == "demo" {
        (
            StatusCode::OK,
            Json(json!({ "token": TOKEN, "usuario": { "nombre": "Demo" } })),
        )
    } else {
        error(StatusCode::UNAUTHORIZED, "usuario o clave incorrectos")
    }
}

async fn list(State(db): State<Db>) -> Json<Value> {
    let products = db.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!({ "total": products.len(), "productos": products }))
}

async fn one(State(db): State<Db>, Path(id): Path<u32>) -> impl IntoResponse {
    let db = db.lock().unwrap_or_else(|e| e.into_inner());
    match db.iter().find(|p| p.id == id) {
        Some(p) => (StatusCode::OK, Json(json!(p))),
        None => error(StatusCode::NOT_FOUND, "producto no encontrado"),
    }
}

async fn create(
    State(db): State<Db>,
    headers: HeaderMap,
    Json(new): Json<NewProduct>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    authorized(&headers)?;
    let mut db = db.lock().unwrap_or_else(|e| e.into_inner());
    // La demo no debe crecer sin limite.
    if db.len() >= 200 {
        db.drain(3..);
    }
    let product = Product {
        id: db.iter().map(|p| p.id).max().unwrap_or(0) + 1,
        nombre: new.nombre,
        precio: new.precio,
        categoria: new.categoria,
    };
    db.push(product.clone());
    Ok((StatusCode::CREATED, Json(product)))
}

async fn update(
    State(db): State<Db>,
    Path(id): Path<u32>,
    headers: HeaderMap,
    Json(new): Json<NewProduct>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    authorized(&headers)?;
    let mut db = db.lock().unwrap_or_else(|e| e.into_inner());
    let product = db
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "producto no encontrado"))?;
    product.nombre = new.nombre;
    product.precio = new.precio;
    product.categoria = new.categoria;
    Ok(Json(product.clone()))
}

async fn remove(
    State(db): State<Db>,
    Path(id): Path<u32>,
    headers: HeaderMap,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    authorized(&headers)?;
    let mut db = db.lock().unwrap_or_else(|e| e.into_inner());
    let before = db.len();
    db.retain(|p| p.id != id);
    if db.len() == before {
        return Err(error(StatusCode::NOT_FOUND, "producto no encontrado"));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn echo(method: Method, uri: Uri, headers: HeaderMap, body: String) -> Json<Value> {
    let headers: serde_json::Map<String, Value> = headers
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").into()))
        .collect();
    Json(json!({
        "method": method.as_str(),
        "path": uri.path(),
        "query": uri.query().unwrap_or(""),
        "headers": headers,
        "body": body,
    }))
}

#[derive(Deserialize)]
struct Delay {
    ms: Option<u64>,
}

async fn slow(Query(delay): Query<Delay>) -> Json<Value> {
    let ms = delay.ms.unwrap_or(1500).min(15_000);
    tokio::time::sleep(Duration::from_millis(ms)).await;
    Json(json!({ "esperado_ms": ms }))
}

async fn status(Path(code): Path<u16>) -> impl IntoResponse {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
    (status, Json(json!({ "status": status.as_u16() })))
}

pub fn router() -> Router {
    let db: Db = Arc::new(Mutex::new(seed()));
    Router::new()
        .route("/login", post(login))
        .route("/productos", get(list).post(create))
        .route("/productos/{id}", get(one).put(update).delete(remove))
        .route("/echo", any(echo))
        .route("/echo/{*resto}", any(echo))
        .route("/lento", get(slow))
        .route("/status/{code}", any(status))
        .with_state(db)
}
