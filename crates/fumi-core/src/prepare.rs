//! De lo que dice el `.bru` a lo que se va a enviar: herencia, auth e interpolacion.

use std::path::PathBuf;

use base64::Engine;
use fumi_lang::Entry;
use fumi_lang::model::{Common, Request, Settings};

use crate::vars::{Vars, interpolate};

/// Los niveles que aplican a una peticion, de la coleccion hacia adentro.
pub struct Chain<'a> {
    pub levels: &'a [Settings],
    pub request: &'a Request,
}

impl Chain<'_> {
    fn commons(&self) -> impl Iterator<Item = &Common> {
        self.levels
            .iter()
            .map(|s| &s.common)
            .chain(std::iter::once(&self.request.common))
    }

    /// Gana el nivel mas cercano a la peticion; los nombres no distinguen mayusculas.
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut merged: Vec<(String, String)> = Vec::new();
        for common in self.commons() {
            for header in common.headers.iter().filter(|h| h.enabled) {
                set_header(&mut merged, &header.key, &header.value);
            }
        }
        merged
    }

    /// `inherit` sube hasta el primer nivel que defina una auth propia.
    pub fn auth(&self) -> (&str, &[Entry]) {
        let mut owner = &self.request.common;
        if owner.auth_mode == "inherit" {
            owner = self
                .levels
                .iter()
                .rev()
                .map(|s| &s.common)
                .find(|c| !matches!(c.auth_mode.as_str(), "" | "none" | "inherit"))
                .unwrap_or(owner);
        }
        let params = owner
            .auth
            .get(&owner.auth_mode)
            .map_or(&[][..], Vec::as_slice);
        (&owner.auth_mode, params)
    }

    /// Variables `vars:pre-request` por nivel: (coleccion, carpetas, peticion).
    pub fn pre_vars(&self) -> (Vars, Vars, Vars) {
        let collect = |into: &mut Vars, common: &Common| {
            for var in common.vars_pre.iter().filter(|v| v.enabled) {
                into.insert(var.key.clone(), var.value.clone().into());
            }
        };
        let (mut collection, mut folder, mut request) = (Vars::new(), Vars::new(), Vars::new());
        for (i, level) in self.levels.iter().enumerate() {
            collect(
                if i == 0 { &mut collection } else { &mut folder },
                &level.common,
            );
        }
        collect(&mut request, &self.request.common);
        (collection, folder, request)
    }

    pub fn post_vars(&self) -> Vec<(String, String)> {
        let mut merged: Vec<(String, String)> = Vec::new();
        for common in self.commons() {
            for var in common.vars_post.iter().filter(|v| v.enabled) {
                match merged.iter_mut().find(|(k, _)| *k == var.key) {
                    Some(slot) => slot.1.clone_from(&var.value),
                    None => merged.push((var.key.clone(), var.value.clone())),
                }
            }
        }
        merged
    }

    /// Scripts en orden de ejecucion. `inside_out` invierte (flujo sandwich).
    pub fn scripts(&self, pick: fn(&Common) -> &str, inside_out: bool) -> Vec<String> {
        let mut scripts: Vec<String> = self
            .commons()
            .map(|c| pick(c).to_string())
            .filter(|s| !s.trim().is_empty())
            .collect();
        if inside_out {
            scripts.reverse();
        }
        scripts
    }
}

pub fn get_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

pub fn set_header(headers: &mut Vec<(String, String)>, name: &str, value: &str) {
    match headers
        .iter_mut()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
    {
        Some(slot) => *slot = (name.into(), value.into()),
        None => headers.push((name.into(), value.into())),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    None,
    Text(String),
    Form(Vec<(String, String)>),
    Multipart(Vec<Part>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub value: PartValue,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartValue {
    Text(String),
    File(PathBuf),
}

/// El cuerpo elegido, todavia con sus `{{variables}}`.
pub fn raw_body(request: &Request) -> Body {
    let body = &request.body;
    let pairs = |entries: &[Entry]| -> Vec<(String, String)> {
        entries
            .iter()
            .filter(|e| e.enabled)
            .map(|e| (e.key.clone(), e.value.clone()))
            .collect()
    };
    match request.body_mode.as_str() {
        "json" => Body::Text(body.json.clone()),
        "text" => Body::Text(body.text.clone()),
        "xml" => Body::Text(body.xml.clone()),
        "graphql" => Body::Text(body.graphql.clone()),
        "formUrlEncoded" | "form-urlencoded" => Body::Form(pairs(&body.form_urlencoded)),
        "multipartForm" | "multipart-form" => Body::Multipart(
            pairs(&body.multipart)
                .into_iter()
                .map(|(name, value)| parse_part(name, &value))
                .collect(),
        ),
        _ => Body::None,
    }
}

fn parse_part(name: String, raw: &str) -> Part {
    let mut value = raw;
    let mut content_type = None;
    if let Some(pos) = value.rfind("@contentType(")
        && value.ends_with(')')
    {
        content_type = Some(value[pos + 13..value.len() - 1].trim().to_string());
        value = value[..pos].trim_end();
    }
    let value = match value
        .strip_prefix("@file(")
        .and_then(|v| v.strip_suffix(')'))
    {
        Some(path) => PartValue::File(path.into()),
        None => PartValue::Text(value.to_string()),
    };
    Part {
        name,
        value,
        content_type,
    }
}

fn default_content_type(body_mode: &str) -> Option<&'static str> {
    Some(match body_mode {
        "json" | "graphql" => "application/json",
        "text" => "text/plain",
        "xml" => "application/xml",
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

pub struct Draft {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

/// Lo que ven los scripts `pre-request`: heredado pero sin interpolar.
pub fn draft(chain: &Chain) -> Draft {
    let mut headers = chain.headers();
    if get_header(&headers, "content-type").is_none()
        && let Some(content_type) = default_content_type(&chain.request.body_mode)
    {
        headers.push(("content-type".into(), content_type.into()));
    }
    Draft {
        method: chain.request.method.to_uppercase(),
        url: chain.request.url.clone(),
        headers,
        body: raw_body(chain.request),
    }
}

/// Aplica variables y auth sobre el borrador ya modificado por los scripts.
pub fn finish(
    chain: &Chain,
    draft: Draft,
    vars: &Vars,
    missing: &mut Vec<String>,
) -> Result<Prepared, String> {
    let request = chain.request;
    let fill = |text: &str, missing: &mut Vec<String>| interpolate(text, vars, false, missing);

    let mut headers: Vec<(String, String)> = Vec::new();
    for (name, value) in &draft.headers {
        headers.push((fill(name, missing), fill(value, missing)));
    }
    let is_json = get_header(&headers, "content-type").is_some_and(|c| c.contains("json"));

    let mut url = fill(draft.url.trim(), missing);
    let path_params: Vec<(String, String)> = request
        .path_params
        .iter()
        .filter(|p| p.enabled)
        .map(|p| (p.key.clone(), fill(&p.value, missing)))
        .collect();

    let body = match draft.body {
        Body::None => Body::None,
        Body::Text(text) if request.body_mode == "graphql" => {
            let query = fill(&text, missing);
            let raw = interpolate(&request.body.graphql_vars, vars, true, missing);
            let variables: serde_json::Value = if raw.trim().is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(&strip_json_comments(&raw))
                    .map_err(|e| format!("las variables GraphQL no son JSON valido: {e}"))?
            };
            Body::Text(serde_json::json!({ "query": query, "variables": variables }).to_string())
        }
        Body::Text(text) => {
            // Igual que Bruno: en cuerpos JSON se permiten comentarios.
            let text = if request.body_mode == "json" {
                strip_json_comments(&text)
            } else {
                text
            };
            Body::Text(interpolate(&text, vars, is_json, missing))
        }
        Body::Form(pairs) => Body::Form(
            pairs
                .iter()
                .map(|(k, v)| (fill(k, missing), fill(v, missing)))
                .collect(),
        ),
        Body::Multipart(parts) => Body::Multipart(
            parts
                .into_iter()
                .map(|part| Part {
                    name: fill(&part.name, missing),
                    value: match part.value {
                        PartValue::Text(t) => PartValue::Text(fill(&t, missing)),
                        PartValue::File(p) => {
                            PartValue::File(fill(&p.to_string_lossy(), missing).into())
                        }
                    },
                    content_type: part.content_type,
                })
                .collect(),
        ),
    };

    let (mode, params) = chain.auth();
    let param = |name: &str, missing: &mut Vec<String>| {
        params
            .iter()
            .find(|p| p.key == name)
            .map(|p| interpolate(&p.value, vars, false, missing))
            .unwrap_or_default()
    };
    match mode {
        "" | "none" | "inherit" => {}
        "basic" => {
            let pair = format!(
                "{}:{}",
                param("username", missing),
                param("password", missing)
            );
            let token = base64::engine::general_purpose::STANDARD.encode(pair);
            set_header(&mut headers, "Authorization", &format!("Basic {token}"));
        }
        "bearer" => {
            let token = param("token", missing);
            set_header(&mut headers, "Authorization", &format!("Bearer {token}"));
        }
        "apikey" => {
            let (key, value) = (param("key", missing), param("value", missing));
            if param("placement", missing) == "queryparams" {
                url = append_query(&url, &key, &value);
            } else if !key.is_empty() {
                set_header(&mut headers, &key, &value);
            }
        }
        other => return Err(format!("Fumi todavia no soporta auth '{other}'")),
    }

    if url.is_empty() {
        return Err("la peticion no tiene URL".into());
    }
    if !url.contains("://") {
        url = format!("http://{url}");
    }
    url = apply_path_params(&url, &path_params);

    Ok(Prepared {
        method: draft.method,
        url,
        headers,
        body,
    })
}

fn append_query(url: &str, key: &str, value: &str) -> String {
    if key.is_empty() {
        return url.into();
    }
    let encoded: String = url::form_urlencoded::Serializer::new(String::new())
        .append_pair(key, value)
        .finish();
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}{encoded}")
}

/// Reemplaza `/:nombre` solo en la ruta, nunca en el host ni en la consulta.
fn apply_path_params(url: &str, params: &[(String, String)]) -> String {
    let (before_query, query) = match url.find(['?', '#']) {
        Some(i) => url.split_at(i),
        None => (url, ""),
    };
    let host_start = before_query.find("://").map_or(0, |i| i + 3);
    let Some(slash) = before_query[host_start..].find('/') else {
        return url.into();
    };
    let (origin, path) = before_query.split_at(host_start + slash);
    let path = path
        .split('/')
        .map(|segment| {
            segment
                .strip_prefix(':')
                .and_then(|name| params.iter().find(|(k, _)| k == name))
                .filter(|(_, v)| !v.trim().is_empty())
                .map_or(segment, |(_, v)| v.as_str())
        })
        .collect::<Vec<_>>()
        .join("/");
    format!("{origin}{path}{query}")
}

/// Quita `//` y `/* */` fuera de las cadenas.
pub fn strip_json_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('/', Some('/')) => {
                while chars.peek().is_some_and(|n| *n != '\n') {
                    chars.next();
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut previous = ' ';
                for n in chars.by_ref() {
                    if previous == '*' && n == '/' {
                        break;
                    }
                    previous = n;
                }
            }
            _ => {
                in_string = c == '"';
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_params_leave_port_and_query_alone() {
        let params = [("id".to_string(), "7".to_string())];
        assert_eq!(
            apply_path_params("http://h:3000/a/:id/b?x=/:id", &params),
            "http://h:3000/a/7/b?x=/:id"
        );
        assert_eq!(
            apply_path_params("http://h/:otro", &params),
            "http://h/:otro"
        );
    }

    #[test]
    fn comments_outside_strings_only() {
        let input = "{ // c\n \"u\": \"http://x\" /* y */ }";
        assert_eq!(strip_json_comments(input), "{ \n \"u\": \"http://x\"  }");
    }

    #[test]
    fn multipart_values() {
        let part = parse_part("f".into(), "@file(./a.png) @contentType(image/png)");
        assert_eq!(part.value, PartValue::File("./a.png".into()));
        assert_eq!(part.content_type.as_deref(), Some("image/png"));
    }
}
