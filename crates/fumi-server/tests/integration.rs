//! La coleccion demo contra la API demo, y las barreras del servidor.

use std::net::SocketAddr;
use std::path::PathBuf;

use fumi_core::{Collection, RunOptions, Session, run_many, run_request};
use serde_json::{Value, json};
use tokio::net::TcpListener;

fn demo_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

async fn spawn(router: axum::Router) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

async fn demo_options() -> RunOptions {
    let address = spawn(fumi_server::demo::router()).await;
    let mut options = RunOptions {
        environment: Some("local".into()),
        ..RunOptions::default()
    };
    options
        .extra_env
        .insert("baseUrl".into(), format!("http://{address}").into());
    options
}

#[tokio::test]
async fn demo_collection_passes_end_to_end() {
    let collection = Collection::open(demo_dir()).unwrap();
    let options = demo_options().await;
    let tree = collection.tree().unwrap();
    let mut nodes = Vec::new();
    tree.iter().for_each(|n| n.requests(&mut nodes));
    let ids: Vec<_> = nodes
        .iter()
        .map(|n| (n.id.clone(), n.name.clone()))
        .collect();

    let results = run_many(&collection, &ids, &mut Session::default(), &options, |_| {})
        .await
        .unwrap();

    assert_eq!(results.len(), 8);
    for result in &results {
        assert!(result.passed(), "{result:?}");
        assert!(result.missing.is_empty(), "{:?}", result.missing);
    }
    let checks: usize = results
        .iter()
        .map(|r| r.tests.len() + r.assertions.len())
        .sum();
    assert_eq!(checks, 17);
}

#[tokio::test]
async fn failures_are_reported_not_thrown() {
    let dir = tempfile::tempdir().unwrap();
    let collection = Collection::create(dir.path().join("c"), "c").unwrap();
    let id = collection
        .create_request("", "rota", "http://127.0.0.1:1")
        .unwrap();
    let mut session = Session::default();
    let options = RunOptions::default();

    let result = run_request(&collection, &id, None, &mut session, &options)
        .await
        .unwrap();
    assert!(result.error.unwrap().contains("no se pudo conectar"));

    // Un bucle infinito en un script se corta; no cuelga a Fumi.
    let mut request = collection.request(&id).unwrap();
    request.common.script_pre = "while (true) {}".into();
    let result = run_request(&collection, &id, Some(&request), &mut session, &options)
        .await
        .unwrap();
    assert!(!result.passed());
    assert!(result.response.is_none());

    // Y el sandbox no tiene acceso al sistema.
    request.common.script_pre = "require('fs')".into();
    let result = run_request(&collection, &id, Some(&request), &mut session, &options)
        .await
        .unwrap();
    assert!(result.script_errors[0].contains("require"));
}

#[tokio::test]
async fn api_requires_token_and_confines_paths() {
    let root = tempfile::tempdir().unwrap();
    Collection::create(root.path().join("api"), "api").unwrap();
    let address: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let config = fumi_server::Config {
        root: root.path().into(),
        token: "0123456789abcdef".into(),
        allowed_hosts: vec![],
    };
    let base = format!(
        "http://{}/api",
        spawn(fumi_server::app(config, address).unwrap()).await
    );
    let http = reqwest::Client::new();
    let get = |path: &str| {
        http.get(format!("{base}{path}"))
            .header("authorization", "Bearer 0123456789abcdef")
    };

    assert_eq!(
        http.get(format!("{base}/workspace"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let rebinding = get("/workspace").header("host", "malicioso.example");
    assert_eq!(rebinding.send().await.unwrap().status(), 403);

    let workspace: Value = get("/workspace")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(workspace["collections"][0]["path"], "api");

    for path in [
        "/tree?c=..",
        "/tree?c=/etc",
        "/request?c=api&id=../../etc/passwd",
    ] {
        let status = get(path).send().await.unwrap().status();
        assert!(status.is_client_error(), "{path}: {status}");
    }

    let created = http
        .post(format!("{base}/items?c=api"))
        .bearer_auth("0123456789abcdef")
        .json(&json!({ "folder": false, "name": "nueva", "url": "http://x" }))
        .send()
        .await
        .unwrap();
    assert!(created.status().is_success());
    assert!(root.path().join("api/nueva.bru").is_file());
}
