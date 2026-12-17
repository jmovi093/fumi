use firu_lang::{BruFile, Entry, model::Environment, model::Request};
use pretty_assertions::assert_eq;

const SAMPLE: &str = r#"meta {
  name: Crear
  type: http
  seq: 2
}

post {
  url: {{baseUrl}}/productos/:id
  body: json
  auth: inherit
}

params:path {
  id: 7
}

body:json {
  {
    "nombre": "Laptop",

    "tags": { "a": 1 }
  }
}

bloque:futuro {
  algo que no conocemos: {
}

assert {
  res.status: eq 201
  res.body.tags["a"]: isNumber
}

script:post-response {
  if (res.status === 201) {
    bru.setVar("id", res.body.id);
  }
}
"#;

#[test]
fn unchanged_model_keeps_every_byte() {
    let mut file = BruFile::parse(SAMPLE);
    assert_eq!(file.to_string(), SAMPLE);
    let request = Request::from_bru(&file);
    request.apply_to(&mut file);
    assert_eq!(file.to_string(), SAMPLE);
}

#[test]
fn reads_typed_fields() {
    let request = Request::from_bru(&BruFile::parse(SAMPLE));
    assert_eq!(request.method, "post");
    assert_eq!(request.seq, Some(2));
    assert_eq!(request.common.auth_mode, "inherit");
    assert_eq!(request.path_params, vec![Entry::new("id", "7")]);
    assert!(request.body.json.starts_with("{\n  \"nombre\""));
    assert_eq!(request.assertions[1].key, "res.body.tags[\"a\"]");
    assert!(request.common.script_post.contains("bru.setVar"));
}

#[test]
fn editing_one_field_only_touches_its_block() {
    let mut file = BruFile::parse(SAMPLE);
    let mut request = Request::from_bru(&file);
    request.method = "put".into();
    request.common.headers.push(Entry::new("x-test", "1"));
    request.apply_to(&mut file);
    let out = file.to_string();

    let expected = SAMPLE
        .replace("post {\n  url", "put {\n  url")
        .replace("  id: 7\n}\n", "  id: 7\n}\n\nheaders {\n  x-test: 1\n}\n");
    assert_eq!(out, expected);
}

#[test]
fn removing_a_field_removes_its_block_cleanly() {
    let mut file = BruFile::parse(SAMPLE);
    let mut request = Request::from_bru(&file);
    request.path_params.clear();
    request.apply_to(&mut file);
    assert_eq!(
        file.to_string(),
        SAMPLE.replace("params:path {\n  id: 7\n}\n\n", "")
    );
}

#[test]
fn builds_a_new_request_from_nothing() {
    let request = Request {
        name: "Nueva".into(),
        kind: "http".into(),
        seq: Some(1),
        method: "get".into(),
        url: "https://ejemplo.dev".into(),
        ..Request::default()
    };
    let mut file = BruFile::default();
    request.apply_to(&mut file);
    assert_eq!(
        file.to_string(),
        "meta {\n  name: Nueva\n  type: http\n  seq: 1\n}\n\nget {\n  url: https://ejemplo.dev\n  body: none\n  auth: none\n}\n"
    );
}

#[test]
fn crlf_files_survive() {
    let crlf = SAMPLE.replace('\n', "\r\n");
    let mut file = BruFile::parse(&crlf);
    let request = Request::from_bru(&file);
    assert_eq!(request.url, "{{baseUrl}}/productos/:id");
    assert!(!request.body.json.contains('\r'));
    request.apply_to(&mut file);
    assert_eq!(file.to_string(), crlf);
}

#[test]
fn environment_with_secrets() {
    let src = "vars {\n  baseUrl: http://localhost:3000\n  ~viejo: x\n}\nvars:secret [\n  token,\n  ~otro\n]\n";
    let mut file = BruFile::parse(src);
    let mut env = Environment::from_bru(&file);
    assert_eq!(env.vars.len(), 2);
    assert_eq!(env.secrets[0].key, "token");
    assert!(!env.secrets[1].enabled);
    env.apply_to(&mut file);
    assert_eq!(file.to_string(), src);

    env.vars[0].value = "https://prod".into();
    env.apply_to(&mut file);
    assert!(file.to_string().contains("baseUrl: https://prod"));
    assert!(file.to_string().contains("~otro"));
}
