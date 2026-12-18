//! La interfaz compilada va dentro del binario.

use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "../../ui/dist"]
#[allow_missing = true]
struct Assets;

const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
                   connect-src 'self'; frame-src blob:; frame-ancestors 'none'; base-uri 'none'";

pub async fn serve(uri: Uri) -> Response {
    let requested = uri.path().trim_start_matches('/');
    let path = if requested.is_empty() {
        "index.html"
    } else {
        requested
    };
    let (path, file) = match Assets::get(path) {
        Some(file) => (path, Some(file)),
        None => ("index.html", Assets::get("index.html")),
    };
    let Some(file) = file else {
        return (
            StatusCode::NOT_FOUND,
            "La interfaz no esta compilada: cd ui && npm install && npm run build",
        )
            .into_response();
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    // Los archivos con hash en el nombre no cambian nunca.
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [
            (header::CONTENT_TYPE, mime.as_ref()),
            (header::CACHE_CONTROL, cache),
            (header::CONTENT_SECURITY_POLICY, CSP),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        file.data,
    )
        .into_response()
}
