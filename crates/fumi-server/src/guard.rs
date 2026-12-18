//! Las dos barreras del servidor.

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::state::SharedState;

/// Un sitio malicioso puede apuntar su dominio a 127.0.0.1 (DNS rebinding);
/// en ese caso el navegador manda su dominio en `Host` y aqui se rechaza.
pub async fn host(State(state): State<SharedState>, request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    };
    if state.hosts.iter().any(|h| h.eq_ignore_ascii_case(name)) {
        next.run(request).await
    } else {
        (
            StatusCode::FORBIDDEN,
            "Host no permitido. Arranca fumi con --allow-host",
        )
            .into_response()
    }
}

/// `Authorization: Bearer` o `?token=` (EventSource no permite headers).
pub async fn token(State(state): State<SharedState>, request: Request, next: Next) -> Response {
    let bearer = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    let query = request.uri().path().ends_with("/events").then(|| {
        request
            .uri()
            .query()
            .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("token=")))
    });
    let given = bearer.or(query.flatten()).unwrap_or("");
    if same(given.as_bytes(), state.token.as_bytes()) {
        next.run(request).await
    } else {
        (StatusCode::UNAUTHORIZED, "token invalido").into_response()
    }
}

/// Comparacion en tiempo constante.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}
