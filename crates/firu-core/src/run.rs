//! Una ejecucion completa, en el mismo orden que Bruno:
//! pre-request, interpolar, HTTP, vars:post-response, post-response, assert, tests.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use firu_lang::model::{Common, Request, Settings};
use reqwest::cookie::Jar;
use serde::Serialize;
use serde_json::{Value, json};

use crate::collection::Collection;
use crate::error::Result;
use crate::http::{self, HttpOptions, Response};
use crate::prepare::{self, Body, Chain, Prepared};
use crate::script::{self, Check, Log, Outcome};
use crate::secrets;
use crate::vars::Vars;

/// Cambios que los scripts hicieron a un entorno. `None` = variable borrada.
pub type Overrides = BTreeMap<String, Option<Value>>;

/// Lo que persiste entre peticiones mientras Firu esta abierto.
#[derive(Default, Clone)]
pub struct Session {
    pub runtime: Vars,
    pub collection_vars: Vars,
    pub env_overrides: HashMap<String, Overrides>,
    pub cookies: Arc<Jar>,
    pub clients: http::Clients,
}

impl Session {
    /// Trae solo lo que cambio entre `before` y `after`.
    ///
    /// Permite ejecutar sobre una copia sin bloquear la sesion durante la red,
    /// y que dos peticiones simultaneas no se pisen las variables.
    pub fn merge(&mut self, before: &Session, after: Session) {
        fn apply(target: &mut Vars, before: &Vars, after: Vars) {
            for key in before.keys().filter(|k| !after.contains_key(*k)) {
                target.remove(key);
            }
            for (key, value) in after {
                if before.get(&key) != Some(&value) {
                    target.insert(key, value);
                }
            }
        }
        apply(&mut self.runtime, &before.runtime, after.runtime);
        apply(
            &mut self.collection_vars,
            &before.collection_vars,
            after.collection_vars,
        );
        for (env, changes) in after.env_overrides {
            let old = before.env_overrides.get(&env);
            let target = self.env_overrides.entry(env).or_default();
            for (key, value) in changes {
                if old.and_then(|o| o.get(&key)) != Some(&value) {
                    target.insert(key, value);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub environment: Option<String>,
    /// Variables pasadas a mano (`--env-var`), por encima del entorno.
    pub extra_env: Vars,
    /// Exponer las variables del sistema como `process.env`. La CLI si; el servidor no.
    pub system_env: bool,
    pub http: HttpOptions,
}

#[derive(Debug, Clone, Serialize)]
pub struct SentRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunResult {
    pub id: String,
    pub name: String,
    pub request: Option<SentRequest>,
    pub response: Option<Response>,
    pub error: Option<String>,
    pub script_errors: Vec<String>,
    pub tests: Vec<Check>,
    pub assertions: Vec<Check>,
    pub logs: Vec<Log>,
    /// Variables usadas que no existen.
    pub missing: Vec<String>,
    pub skipped: bool,
    /// Numero de iteracion (desde 1) cuando se ejecuta con datos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iteration: Option<usize>,
    #[serde(skip)]
    pub next_request: Option<Value>,
    #[serde(skip)]
    pub stop: bool,
}

impl RunResult {
    /// Un 404 no es un fallo si nada lo comprueba; igual que en Bruno.
    pub fn passed(&self) -> bool {
        self.error.is_none()
            && self.script_errors.is_empty()
            && self.tests.iter().chain(&self.assertions).all(|c| c.passed)
    }

    fn new(id: &str, name: &str) -> Self {
        RunResult {
            id: id.into(),
            name: name.into(),
            request: None,
            response: None,
            error: None,
            script_errors: Vec::new(),
            tests: Vec::new(),
            assertions: Vec::new(),
            logs: Vec::new(),
            missing: Vec::new(),
            skipped: false,
            iteration: None,
            next_request: None,
            stop: false,
        }
    }
}

/// Las variables de cada nivel durante una ejecucion.
struct Scopes {
    env: Vars,
    folder: Vars,
    request: Vars,
    process: BTreeMap<String, String>,
}

impl Scopes {
    /// Precedencia de Bruno: coleccion < entorno < carpeta < peticion < runtime.
    fn merged(&self, session: &Session, collection: &Vars) -> Vars {
        let mut all = collection.clone();
        for layer in [&self.env, &self.folder, &self.request, &session.runtime] {
            all.extend(layer.clone());
        }
        for (key, value) in &self.process {
            all.insert(format!("process.env.{key}"), value.clone().into());
        }
        all
    }
}

/// Entorno efectivo: archivo, secretos guardados, cambios de scripts y `--env-var`.
pub fn environment_vars(
    collection: &Collection,
    session: &Session,
    options: &RunOptions,
) -> Result<Vars> {
    let mut vars = Vars::new();
    if let Some(name) = &options.environment {
        let env = collection.environment(name)?;
        for var in env.vars.iter().filter(|v| v.enabled) {
            vars.insert(var.key.clone(), var.value.clone().into());
        }
        let stored = secrets::read(collection.root(), name);
        for secret in env.secrets.iter().filter(|v| v.enabled) {
            if let Some(value) = stored.get(&secret.key) {
                vars.insert(secret.key.clone(), value.clone().into());
            }
        }
    }
    let key = options.environment.clone().unwrap_or_default();
    for (name, value) in session.env_overrides.get(&key).into_iter().flatten() {
        match value {
            Some(value) => vars.insert(name.clone(), value.clone()),
            None => vars.remove(name),
        };
    }
    vars.extend(options.extra_env.clone());
    Ok(vars)
}

struct Phase<'a> {
    collection: &'a Collection,
    options: &'a RunOptions,
    request: &'a Request,
    auth_mode: String,
}

impl Phase<'_> {
    fn state(
        &self,
        scopes: &Scopes,
        session: &Session,
        collection_vars: &Vars,
        sent: &SentRequest,
        response: Option<&Response>,
    ) -> Value {
        let res = response.map(|r| {
            let headers: serde_json::Map<String, Value> = r
                .headers
                .iter()
                .map(|(k, v)| (k.to_lowercase(), v.clone().into()))
                .collect();
            json!({
                "status": r.status,
                "status_text": r.status_text,
                "headers": headers,
                "body": r.body_value(),
                "response_time": r.total_ms,
                "url": r.url,
                "size": r.size,
            })
        });
        json!({
            "env": scopes.env,
            "runtime": session.runtime,
            "collection": collection_vars,
            "folder": scopes.folder,
            "request": scopes.request,
            "process_env": scopes.process,
            "env_name": self.options.environment,
            "collection_name": self.collection.name(),
            "collection_path": self.collection.root(),
            "request_name": self.request.name,
            "auth_mode": self.auth_mode,
            "req": sent,
            "res": res,
        })
    }
}

/// Copia a la sesion lo que el script cambio y deja los resultados en `result`.
fn absorb(
    outcome: Outcome,
    scopes: &mut Scopes,
    session: &mut Session,
    collection_vars: &mut Vars,
    env_name: &str,
    result: &mut RunResult,
) -> script::ScriptRequest {
    let overrides = session.env_overrides.entry(env_name.into()).or_default();
    for (key, value) in &outcome.env {
        if scopes.env.get(key) != Some(value) {
            overrides.insert(key.clone(), Some(value.clone()));
        }
    }
    for key in scopes.env.keys() {
        if !outcome.env.contains_key(key) {
            overrides.insert(key.clone(), None);
        }
    }
    for (key, value) in &outcome.collection {
        if collection_vars.get(key) != Some(value) {
            session.collection_vars.insert(key.clone(), value.clone());
        }
    }
    scopes.env = outcome.env;
    *collection_vars = outcome.collection;
    session.runtime = outcome.runtime;
    result.tests.extend(outcome.tests);
    result.assertions.extend(outcome.assertions);
    result.logs.extend(outcome.logs);
    result.script_errors.extend(outcome.error);
    result.skipped |= outcome.skip;
    result.stop |= outcome.stop;
    if outcome.next_request.is_some() {
        result.next_request = outcome.next_request;
    }
    outcome.req
}

fn levels(collection: &Collection, id: &str) -> Result<Vec<Settings>> {
    Collection::ancestors(id)
        .iter()
        .map(|folder| collection.settings(folder))
        .collect()
}

fn body_preview(body: &Body) -> Option<String> {
    match body {
        Body::None => None,
        Body::Text(text) => Some(text.clone()),
        Body::Form(pairs) => Some(
            pairs
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        Body::Multipart(parts) => Some(
            parts
                .iter()
                .map(|p| match &p.value {
                    prepare::PartValue::Text(t) => format!("{}={t}", p.name),
                    prepare::PartValue::File(f) => format!("{}=@{}", p.name, f.display()),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    }
}

fn sent(prepared: &Prepared) -> SentRequest {
    SentRequest {
        method: prepared.method.clone(),
        url: prepared.url.clone(),
        headers: prepared.headers.clone(),
        body: body_preview(&prepared.body),
    }
}

/// Ejecuta una peticion. `draft` permite enviar cambios aun no guardados.
pub async fn run_request(
    collection: &Collection,
    id: &str,
    draft: Option<&Request>,
    session: &mut Session,
    options: &RunOptions,
) -> Result<RunResult> {
    let request = match draft {
        Some(request) => request.clone(),
        None => collection.request(id)?,
    };
    let levels = levels(collection, id)?;
    let chain = Chain {
        levels: &levels,
        request: &request,
    };
    let mut result = RunResult::new(id, &request.name);

    let mut process = collection.dotenv();
    if options.system_env {
        for (key, value) in std::env::vars() {
            process.entry(key).or_insert(value);
        }
    }
    let (file_collection, folder, request_vars) = chain.pre_vars();
    let mut scopes = Scopes {
        env: environment_vars(collection, session, options)?,
        folder,
        request: request_vars,
        process,
    };
    let mut collection_vars = file_collection;
    collection_vars.extend(session.collection_vars.clone());

    let phase = Phase {
        collection,
        options,
        request: &request,
        auth_mode: chain.auth().0.to_string(),
    };
    let env_name = options.environment.clone().unwrap_or_default();
    let mut draft = prepare::draft(&chain);

    let pre = chain.scripts(|c: &Common| &c.script_pre, false);
    if !pre.is_empty() {
        let text_body = match &draft.body {
            Body::Text(text) => Some(text.clone()),
            _ => None,
        };
        let current = SentRequest {
            method: draft.method.clone(),
            url: draft.url.clone(),
            headers: draft.headers.clone(),
            body: text_body.clone(),
        };
        let state = phase.state(&scopes, session, &collection_vars, &current, None);
        let code = format!("await __scripts('pre-request', {});", json!(pre));
        match script::execute(&state, &code) {
            Ok(outcome) => {
                let changed = absorb(
                    outcome,
                    &mut scopes,
                    session,
                    &mut collection_vars,
                    &env_name,
                    &mut result,
                );
                draft.method = changed.method;
                draft.url = changed.url;
                draft.headers = changed.headers;
                if text_body.is_some()
                    && let Some(body) = changed.body
                {
                    draft.body = Body::Text(body);
                }
            }
            Err(error) => result.script_errors.push(error),
        }
        // Si el pre-request falla no se envia: la peticion estaria incompleta.
        if !result.script_errors.is_empty() {
            result.error = Some("fallo el script pre-request".into());
            return Ok(result);
        }
        if result.skipped {
            return Ok(result);
        }
    }

    let vars = scopes.merged(session, &collection_vars);
    let prepared = match prepare::finish(&chain, draft, &vars, &mut result.missing) {
        Ok(prepared) => prepared,
        Err(error) => {
            result.error = Some(error);
            return Ok(result);
        }
    };
    result.request = Some(sent(&prepared));
    let response = match http::send(
        &prepared,
        options.http,
        &session.clients,
        session.cookies.clone(),
        collection.root(),
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            result.error = Some(error);
            return Ok(result);
        }
    };

    let inside_out = !collection.sequential_scripts();
    let post_vars = chain.post_vars();
    let post = chain.scripts(|c: &Common| &c.script_post, inside_out);
    let tests = chain.scripts(|c: &Common| &c.tests, inside_out);
    let assertions: Vec<(&str, &str)> = request
        .assertions
        .iter()
        .filter(|a| a.enabled)
        .map(|a| (a.key.as_str(), a.value.as_str()))
        .collect();

    if !(post_vars.is_empty() && post.is_empty() && tests.is_empty() && assertions.is_empty()) {
        let state = phase.state(
            &scopes,
            session,
            &collection_vars,
            &sent(&prepared),
            Some(&response),
        );
        let code = format!(
            "__postVars({});\nawait __scripts('post-response', {});\n__assert({});\nawait __scripts('tests', {});",
            json!(post_vars),
            json!(post),
            json!(assertions),
            json!(tests),
        );
        match script::execute(&state, &code) {
            Ok(outcome) => {
                absorb(
                    outcome,
                    &mut scopes,
                    session,
                    &mut collection_vars,
                    &env_name,
                    &mut result,
                );
            }
            Err(error) => result.script_errors.push(error),
        }
    }
    result.response = Some(response);
    Ok(result)
}

/// Ejecuta varias en orden, respetando `setNextRequest` y `stopExecution`.
pub async fn run_many(
    collection: &Collection,
    ids: &[(String, String)],
    session: &mut Session,
    options: &RunOptions,
    on_result: impl FnMut(&RunResult),
) -> Result<Vec<RunResult>> {
    run_batch(collection, ids, session, options, None, on_result).await
}

async fn run_batch(
    collection: &Collection,
    ids: &[(String, String)],
    session: &mut Session,
    options: &RunOptions,
    iteration: Option<usize>,
    mut on_result: impl FnMut(&RunResult),
) -> Result<Vec<RunResult>> {
    // Tope contra bucles de setNextRequest.
    const MAX_STEPS: usize = 1000;
    let mut results = Vec::new();
    let mut index = 0;
    while index < ids.len() && results.len() < MAX_STEPS {
        let mut result = run_request(collection, &ids[index].0, None, session, options).await?;
        result.iteration = iteration;
        on_result(&result);
        index += 1;
        match &result.next_request {
            Some(Value::String(name)) => match ids.iter().position(|(_, n)| n == name) {
                Some(target) => index = target,
                None => index = ids.len(),
            },
            Some(Value::Null) => index = ids.len(),
            _ => {}
        }
        if result.stop {
            index = ids.len();
        }
        results.push(result);
    }
    Ok(results)
}

/// Repite la ejecucion una vez por fila de datos. Las claves de la fila son variables
/// (por encima del entorno) y `iteracion` trae el numero, desde 1.
pub async fn run_iterations(
    collection: &Collection,
    ids: &[(String, String)],
    rows: &[Vars],
    session: &mut Session,
    options: &RunOptions,
    mut on_result: impl FnMut(&RunResult),
) -> Result<Vec<RunResult>> {
    let mut all = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let mut per_row = options.clone();
        per_row.extra_env.extend(row.clone());
        per_row.extra_env.insert("iteracion".into(), (i + 1).into());
        all.extend(
            run_batch(
                collection,
                ids,
                session,
                &per_row,
                Some(i + 1),
                &mut on_result,
            )
            .await?,
        );
    }
    Ok(all)
}

/// La peticion tal como se enviaria, sin enviarla ni correr scripts (para generar codigo).
pub fn prepare_only(
    collection: &Collection,
    id: &str,
    draft: Option<&Request>,
    session: &Session,
    options: &RunOptions,
) -> Result<(Prepared, Vec<String>)> {
    let request = match draft {
        Some(request) => request.clone(),
        None => collection.request(id)?,
    };
    let levels = levels(collection, id)?;
    let chain = Chain {
        levels: &levels,
        request: &request,
    };
    let mut process = collection.dotenv();
    if options.system_env {
        for (key, value) in std::env::vars() {
            process.entry(key).or_insert(value);
        }
    }
    let (file_collection, folder, request_vars) = chain.pre_vars();
    let scopes = Scopes {
        env: environment_vars(collection, session, options)?,
        folder,
        request: request_vars,
        process,
    };
    let mut collection_vars = file_collection;
    collection_vars.extend(session.collection_vars.clone());
    let vars = scopes.merged(session, &collection_vars);
    let mut missing = Vec::new();
    let prepared = prepare::finish(&chain, prepare::draft(&chain), &vars, &mut missing)
        .map_err(crate::Error::Invalid)?;
    Ok((prepared, missing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging_parallel_runs_keeps_both_changes() {
        let mut shared = Session::default();
        shared.runtime.insert("borrar".into(), 1.into());
        let before = shared.clone();
        let mut first = before.clone();
        first.runtime.insert("a".into(), 1.into());
        first.runtime.remove("borrar");
        let mut second = before.clone();
        second.runtime.insert("b".into(), 2.into());

        shared.merge(&before, first);
        shared.merge(&before, second);
        assert_eq!(
            Value::Object(shared.runtime),
            serde_json::json!({ "a": 1, "b": 2 })
        );
    }
}
