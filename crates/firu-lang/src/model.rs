//! Vistas tipadas de un archivo `.bru`.
//!
//! `from_bru` lee; `apply_to` escribe de vuelta **solo los campos que cambiaron**,
//! asi un guardado desde la interfaz no altera el resto del archivo.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Block, BruFile, Entry};

const VERBS: [&str; 9] = [
    "get", "post", "put", "patch", "delete", "options", "head", "connect", "trace",
];

/// Lo que comparten una peticion, una carpeta y una coleccion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Common {
    pub headers: Vec<Entry>,
    /// `none`, `inherit`, `basic`, `bearer`, `apikey`...
    pub auth_mode: String,
    /// Parametros por modo de auth. Bruno conserva varios a la vez.
    pub auth: BTreeMap<String, Vec<Entry>>,
    pub vars_pre: Vec<Entry>,
    pub vars_post: Vec<Entry>,
    pub script_pre: String,
    pub script_post: String,
    pub tests: String,
    pub docs: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub json: String,
    pub text: String,
    pub xml: String,
    pub graphql: String,
    pub graphql_vars: String,
    pub form_urlencoded: Vec<Entry>,
    pub multipart: Vec<Entry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    pub name: String,
    /// `http` o `graphql`.
    pub kind: String,
    pub seq: Option<u32>,
    pub method: String,
    pub url: String,
    /// Cual de los cuerpos se envia: `none`, `json`, `text`, `xml`,
    /// `formUrlEncoded`, `multipartForm`, `graphql`.
    pub body_mode: String,
    pub query: Vec<Entry>,
    pub path_params: Vec<Entry>,
    pub body: Body,
    pub assertions: Vec<Entry>,
    #[serde(flatten)]
    pub common: Common,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    pub seq: Option<u32>,
    #[serde(flatten)]
    pub common: Common,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    pub vars: Vec<Entry>,
    /// Solo nombres: los valores secretos nunca se guardan en el `.bru`.
    pub secrets: Vec<Entry>,
}

fn dict(file: &BruFile, name: &str) -> Vec<Entry> {
    file.get(name).map(Block::entries).unwrap_or_default()
}

fn text(file: &BruFile, name: &str) -> String {
    file.get(name).map(Block::text).unwrap_or_default()
}

fn lookup(entries: &[Entry], key: &str) -> Option<String> {
    entries
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.value.clone())
}

fn method_block(file: &BruFile) -> Option<&Block> {
    file.blocks
        .iter()
        .find(|b| VERBS.contains(&b.name.as_str()) || b.name == "http")
}

/// Posicion canonica de un bloque, la misma que usa Bruno al escribir.
fn rank(name: &str) -> u8 {
    match name {
        "meta" => 0,
        "http" => 1,
        n if VERBS.contains(&n) => 1,
        "params:query" => 2,
        "params:path" => 3,
        "headers" => 4,
        "auth" => 5,
        n if n.starts_with("auth:") => 6,
        n if n == "body" || n.starts_with("body:") => 7,
        "vars:pre-request" => 8,
        "vars:post-response" => 9,
        "assert" => 10,
        "script:pre-request" => 11,
        "script:post-response" => 12,
        "tests" => 13,
        "docs" => 15,
        _ => 14,
    }
}

/// Como `BruFile::set`, pero un bloque nuevo queda en su sitio habitual.
fn put(file: &mut BruFile, block: Block) {
    if file.get(&block.name).is_some() {
        return file.set(block);
    }
    let after = rank(&block.name);
    let Some(pos) = file
        .blocks
        .iter()
        .position(|b| !b.name.is_empty() && rank(&b.name) > after)
    else {
        return file.set(block);
    };
    let blank = Block {
        name: String::new(),
        source: String::new(),
    };
    file.blocks.splice(pos..pos, [block, blank]);
}

fn put_dict(file: &mut BruFile, name: &str, old: &[Entry], new: &[Entry]) {
    if old == new {
        return;
    }
    if new.is_empty() {
        file.remove(name);
    } else {
        put(file, Block::new_dict(name, new));
    }
}

fn put_text(file: &mut BruFile, name: &str, old: &str, new: &str) {
    if old == new {
        return;
    }
    if new.is_empty() {
        file.remove(name);
    } else {
        put(file, Block::new_text(name, new));
    }
}

/// Cambia o agrega claves dentro de un bloque sin perder las que no conocemos.
fn upsert(entries: &mut Vec<Entry>, key: &str, value: Option<&str>) {
    let pos = entries.iter().position(|e| e.key == key);
    match (pos, value) {
        (Some(i), Some(v)) => entries[i].value = v.to_string(),
        (Some(i), None) => {
            entries.remove(i);
        }
        (None, Some(v)) => entries.push(Entry::new(key, v)),
        (None, None) => {}
    }
}

impl Common {
    fn read(file: &BruFile, auth_mode: Option<String>) -> Self {
        let auth = file
            .blocks
            .iter()
            .filter_map(|b| {
                let mode = b.name.strip_prefix("auth:")?;
                Some((mode.to_string(), b.entries()))
            })
            .collect();
        Common {
            headers: dict(file, "headers"),
            auth_mode: auth_mode.unwrap_or_else(|| "none".into()),
            auth,
            vars_pre: dict(file, "vars:pre-request"),
            vars_post: dict(file, "vars:post-response"),
            script_pre: text(file, "script:pre-request"),
            script_post: text(file, "script:post-response"),
            tests: text(file, "tests"),
            docs: text(file, "docs"),
        }
    }

    /// Todo menos `auth_mode`, que vive en un bloque distinto segun el tipo de archivo.
    fn write(&self, old: &Common, file: &mut BruFile) {
        put_dict(file, "headers", &old.headers, &self.headers);
        for mode in old.auth.keys() {
            if !self.auth.contains_key(mode) {
                file.remove(&format!("auth:{mode}"));
            }
        }
        for (mode, params) in &self.auth {
            if old.auth.get(mode) != Some(params) {
                put(file, Block::new_dict(&format!("auth:{mode}"), params));
            }
        }
        put_dict(file, "vars:pre-request", &old.vars_pre, &self.vars_pre);
        put_dict(file, "vars:post-response", &old.vars_post, &self.vars_post);
        put_text(
            file,
            "script:pre-request",
            &old.script_pre,
            &self.script_pre,
        );
        put_text(
            file,
            "script:post-response",
            &old.script_post,
            &self.script_post,
        );
        put_text(file, "tests", &old.tests, &self.tests);
        put_text(file, "docs", &old.docs, &self.docs);
    }
}

fn read_meta(file: &BruFile) -> (Vec<Entry>, String, Option<u32>) {
    let meta = dict(file, "meta");
    let name = lookup(&meta, "name").unwrap_or_default();
    let seq = lookup(&meta, "seq").and_then(|s| s.parse().ok());
    (meta, name, seq)
}

impl Request {
    pub fn from_bru(file: &BruFile) -> Self {
        let (meta, name, seq) = read_meta(file);
        let block = method_block(file);
        let http = block.map(Block::entries).unwrap_or_default();
        let method = match block.map(|b| b.name.as_str()) {
            Some("http") => lookup(&http, "method").unwrap_or_default(),
            Some(verb) => verb.to_string(),
            None => String::new(),
        };
        Request {
            name,
            kind: lookup(&meta, "type").unwrap_or_else(|| "http".into()),
            seq,
            method,
            url: lookup(&http, "url").unwrap_or_default(),
            body_mode: lookup(&http, "body").unwrap_or_else(|| "none".into()),
            query: dict(file, "params:query"),
            path_params: dict(file, "params:path"),
            body: Body {
                // `body { }` sin sufijo es la forma antigua de body:json.
                json: match file.get("body:json") {
                    Some(block) => block.text(),
                    None => text(file, "body"),
                },
                text: text(file, "body:text"),
                xml: text(file, "body:xml"),
                graphql: text(file, "body:graphql"),
                graphql_vars: text(file, "body:graphql:vars"),
                form_urlencoded: dict(file, "body:form-urlencoded"),
                multipart: dict(file, "body:multipart-form"),
            },
            assertions: dict(file, "assert"),
            common: Common::read(file, lookup(&http, "auth")),
        }
    }

    pub fn apply_to(&self, file: &mut BruFile) {
        let old = Request::from_bru(file);

        if (&self.name, &self.kind, self.seq) != (&old.name, &old.kind, old.seq) {
            let mut meta = dict(file, "meta");
            upsert(&mut meta, "name", Some(&self.name));
            upsert(&mut meta, "type", Some(non_empty(&self.kind, "http")));
            upsert(&mut meta, "seq", self.seq.map(|s| s.to_string()).as_deref());
            put(file, Block::new_dict("meta", &meta));
        }

        let http_changed = (
            &self.method,
            &self.url,
            &self.body_mode,
            &self.common.auth_mode,
        ) != (&old.method, &old.url, &old.body_mode, &old.common.auth_mode);
        if http_changed || method_block(file).is_none() {
            self.write_method_block(file);
        }

        put_dict(file, "params:query", &old.query, &self.query);
        put_dict(file, "params:path", &old.path_params, &self.path_params);
        let (new, old_body) = (&self.body, &old.body);
        if old_body.json != new.json {
            file.remove("body");
        }
        put_text(file, "body:json", &old_body.json, &new.json);
        put_text(file, "body:text", &old_body.text, &new.text);
        put_text(file, "body:xml", &old_body.xml, &new.xml);
        put_text(file, "body:graphql", &old_body.graphql, &new.graphql);
        put_text(
            file,
            "body:graphql:vars",
            &old_body.graphql_vars,
            &new.graphql_vars,
        );
        put_dict(
            file,
            "body:form-urlencoded",
            &old_body.form_urlencoded,
            &new.form_urlencoded,
        );
        put_dict(
            file,
            "body:multipart-form",
            &old_body.multipart,
            &new.multipart,
        );
        put_dict(file, "assert", &old.assertions, &self.assertions);
        self.common.write(&old.common, file);
    }

    fn write_method_block(&self, file: &mut BruFile) {
        let method = non_empty(&self.method, "get").to_string();
        let standard = VERBS.contains(&method.as_str());
        let name = if standard { method.as_str() } else { "http" };
        let previous = method_block(file).map(|b| (b.name.clone(), b.entries()));
        let mut entries = previous.as_ref().map(|p| p.1.clone()).unwrap_or_default();

        upsert(
            &mut entries,
            "method",
            (!standard).then_some(method.as_str()),
        );
        upsert(&mut entries, "url", Some(&self.url));
        upsert(
            &mut entries,
            "body",
            Some(non_empty(&self.body_mode, "none")),
        );
        upsert(
            &mut entries,
            "auth",
            Some(non_empty(&self.common.auth_mode, "none")),
        );

        let block = Block::new_dict(name, &entries);
        match previous {
            // Cambiar de GET a POST renombra el bloque sin moverlo.
            Some((old_name, _)) => {
                if let Some(slot) = file.blocks.iter_mut().find(|b| b.name == old_name) {
                    *slot = block;
                }
            }
            None => put(file, block),
        }
    }
}

fn non_empty<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
}

impl Settings {
    pub fn from_bru(file: &BruFile) -> Self {
        let (_, name, seq) = read_meta(file);
        let mode = lookup(&dict(file, "auth"), "mode");
        Settings {
            name,
            seq,
            common: Common::read(file, mode),
        }
    }

    pub fn apply_to(&self, file: &mut BruFile) {
        let old = Settings::from_bru(file);
        if (&self.name, self.seq) != (&old.name, old.seq) {
            let mut meta = dict(file, "meta");
            upsert(
                &mut meta,
                "name",
                (!self.name.is_empty()).then_some(self.name.as_str()),
            );
            upsert(&mut meta, "seq", self.seq.map(|s| s.to_string()).as_deref());
            put_dict(file, "meta", &[], &meta);
        }
        if self.common.auth_mode != old.common.auth_mode {
            let mode = non_empty(&self.common.auth_mode, "none");
            put(file, Block::new_dict("auth", &[Entry::new("mode", mode)]));
        }
        self.common.write(&old.common, file);
    }
}

impl Environment {
    pub fn from_bru(file: &BruFile) -> Self {
        let secrets = file
            .get("vars:secret")
            .map(Block::items)
            .unwrap_or_default()
            .into_iter()
            .map(|item| {
                let mut entry = match item.strip_prefix('~') {
                    Some(name) => Entry::new(name, ""),
                    None => Entry::new(item.as_str(), ""),
                };
                entry.enabled = !item.starts_with('~');
                entry
            })
            .collect();
        Environment {
            vars: dict(file, "vars"),
            secrets,
        }
    }

    pub fn apply_to(&self, file: &mut BruFile) {
        let old = Environment::from_bru(file);
        put_dict(file, "vars", &old.vars, &self.vars);
        let names = |entries: &[Entry]| -> Vec<String> {
            entries
                .iter()
                .map(|e| format!("{}{}", if e.enabled { "" } else { "~" }, e.key))
                .collect()
        };
        let new = names(&self.secrets);
        if names(&old.secrets) != new {
            if new.is_empty() {
                file.remove("vars:secret");
            } else {
                file.set(Block::new_list("vars:secret", &new));
            }
        }
    }
}
