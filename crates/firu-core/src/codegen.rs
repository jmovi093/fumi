//! Genera el codigo que hace la misma peticion en otros lenguajes y herramientas.

use crate::prepare::{Body, PartValue, Prepared};

/// (id, nombre para mostrar)
pub const LANGUAGES: &[(&str, &str)] = &[
    ("curl", "cURL"),
    ("powershell", "PowerShell"),
    ("httpie", "HTTPie"),
    ("javascript", "JavaScript (fetch)"),
    ("node-axios", "Node.js (axios)"),
    ("python", "Python (requests)"),
    ("rust", "Rust (reqwest)"),
    ("go", "Go (net/http)"),
    ("php", "PHP (cURL)"),
    ("csharp", "C# (HttpClient)"),
    ("java", "Java (HttpClient)"),
];

/// Comillas dobles para JS, Python, Go, Rust, C# y Java.
fn dq(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Comillas simples de shell: la unica forma segura de pasar texto cualquiera.
fn sh(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn ps(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn php(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn content_type(p: &Prepared) -> Option<&str> {
    crate::prepare::get_header(&p.headers, "content-type")
}

fn is_json(p: &Prepared) -> bool {
    content_type(p).is_some_and(|c| c.contains("json"))
}

/// Cuerpo como texto cuando no es multipart.
fn text_body(p: &Prepared) -> Option<String> {
    match &p.body {
        Body::None | Body::Multipart(_) => None,
        Body::Text(t) => Some(t.clone()),
        Body::Form(pairs) => Some(
            url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs)
                .finish(),
        ),
    }
}

/// Sin los headers que la herramienta pone sola.
fn headers_for(p: &Prepared, skip_content_type: bool) -> Vec<&(String, String)> {
    p.headers
        .iter()
        .filter(|(k, _)| !(skip_content_type && k.eq_ignore_ascii_case("content-type")))
        .collect()
}

pub fn generate(language: &str, p: &Prepared) -> Result<String, String> {
    Ok(match language {
        "curl" => curl(p),
        "powershell" => powershell(p),
        "httpie" => httpie(p),
        "javascript" => javascript(p),
        "node-axios" => axios(p),
        "python" => python(p),
        "rust" => rust(p),
        "go" => go(p),
        "php" => php_code(p),
        "csharp" => csharp(p),
        "java" => java(p),
        other => return Err(format!("lenguaje desconocido: {other}")),
    })
}

fn curl(p: &Prepared) -> String {
    let mut parts = vec![format!("curl --request {} {}", p.method, sh(&p.url))];
    let multipart = matches!(p.body, Body::Multipart(_));
    for (k, v) in headers_for(p, multipart) {
        parts.push(format!("--header {}", sh(&format!("{k}: {v}"))));
    }
    match &p.body {
        Body::None => {}
        Body::Text(t) => parts.push(format!("--data-raw {}", sh(t))),
        Body::Form(pairs) => {
            for (k, v) in pairs {
                parts.push(format!("--data-urlencode {}", sh(&format!("{k}={v}"))));
            }
        }
        Body::Multipart(items) => {
            for item in items {
                let value = match &item.value {
                    PartValue::Text(t) => format!("{}={t}", item.name),
                    PartValue::File(f) => format!("{}=@{}", item.name, f.display()),
                };
                parts.push(format!("--form {}", sh(&value)));
            }
        }
    }
    parts.join(" \\\n  ")
}

fn powershell(p: &Prepared) -> String {
    let mut out = String::new();
    if !p.headers.is_empty() {
        out.push_str("$headers = @{\n");
        for (k, v) in &p.headers {
            out.push_str(&format!("  {} = {}\n", ps(k), ps(v)));
        }
        out.push_str("}\n");
    }
    let mut call = format!("Invoke-RestMethod -Method {} -Uri {}", p.method, ps(&p.url));
    if !p.headers.is_empty() {
        call.push_str(" -Headers $headers");
    }
    if let Some(body) = text_body(p) {
        call.push_str(&format!(" -Body {}", ps(&body)));
    }
    out + &call
}

fn httpie(p: &Prepared) -> String {
    let mut line = match &p.body {
        Body::Form(_) => format!("http --form {} {}", p.method, sh(&p.url)),
        Body::Multipart(_) => format!("http --multipart {} {}", p.method, sh(&p.url)),
        _ => format!("http {} {}", p.method, sh(&p.url)),
    };
    let skip = matches!(p.body, Body::Form(_) | Body::Multipart(_));
    for (k, v) in headers_for(p, skip) {
        line.push_str(&format!(" \\\n  {}", sh(&format!("{k}:{v}"))));
    }
    match &p.body {
        Body::Form(pairs) => {
            for (k, v) in pairs {
                line.push_str(&format!(" \\\n  {}", sh(&format!("{k}={v}"))));
            }
        }
        Body::Multipart(items) => {
            for item in items {
                let field = match &item.value {
                    PartValue::Text(t) => format!("{}={t}", item.name),
                    PartValue::File(f) => format!("{}@{}", item.name, f.display()),
                };
                line.push_str(&format!(" \\\n  {}", sh(&field)));
            }
        }
        _ => {}
    }
    match text_body(p).filter(|_| matches!(p.body, Body::Text(_))) {
        Some(body) => format!("printf %s {} | \\\n{line}", sh(&body)),
        None => line,
    }
}

fn headers_object(p: &Prepared, indent: &str, skip: bool, sep: &str) -> String {
    headers_for(p, skip)
        .iter()
        .map(|(k, v)| format!("{indent}{}{sep} {}", dq(k), dq(v)))
        .collect::<Vec<_>>()
        .join(",\n")
}

fn javascript(p: &Prepared) -> String {
    let mut options = format!("  method: {}", dq(&p.method));
    let multipart = matches!(p.body, Body::Multipart(_));
    let headers = headers_object(p, "    ", multipart, ":");
    if !headers.is_empty() {
        options.push_str(&format!(",\n  headers: {{\n{headers}\n  }}"));
    }
    let mut prelude = String::new();
    match &p.body {
        Body::None => {}
        Body::Multipart(items) => {
            prelude.push_str("const form = new FormData();\n");
            for item in items {
                match &item.value {
                    PartValue::Text(t) => {
                        prelude.push_str(&format!("form.append({}, {});\n", dq(&item.name), dq(t)));
                    }
                    PartValue::File(f) => prelude.push_str(&format!(
                        "// {}: adjunta el archivo {}\n",
                        item.name,
                        f.display()
                    )),
                }
            }
            options.push_str(",\n  body: form");
        }
        _ => {
            if let Some(body) = text_body(p) {
                options.push_str(&format!(",\n  body: {}", dq(&body)));
            }
        }
    }
    format!(
        "{prelude}const response = await fetch({}, {{\n{options}\n}});\nconsole.log(response.status, await response.text());",
        dq(&p.url)
    )
}

fn axios(p: &Prepared) -> String {
    let mut options = format!(
        "  method: {},\n  url: {}",
        dq(&p.method.to_lowercase()),
        dq(&p.url)
    );
    let headers = headers_object(p, "    ", false, ":");
    if !headers.is_empty() {
        options.push_str(&format!(",\n  headers: {{\n{headers}\n  }}"));
    }
    if let Some(body) = text_body(p) {
        options.push_str(&format!(",\n  data: {}", dq(&body)));
    }
    format!(
        "import axios from \"axios\";\n\nconst response = await axios({{\n{options}\n}});\nconsole.log(response.status, response.data);"
    )
}

fn python(p: &Prepared) -> String {
    let multipart = matches!(p.body, Body::Multipart(_));
    let mut out = String::from("import requests\n\n");
    let headers: Vec<String> = headers_for(p, multipart)
        .iter()
        .map(|(k, v)| format!("    {}: {},", dq(k), dq(v)))
        .collect();
    if !headers.is_empty() {
        out.push_str(&format!("headers = {{\n{}\n}}\n", headers.join("\n")));
    }
    let mut args = vec![dq(&p.method), dq(&p.url)];
    if !headers.is_empty() {
        args.push("headers=headers".into());
    }
    match &p.body {
        Body::None => {}
        Body::Multipart(items) => {
            let fields: Vec<String> = items
                .iter()
                .map(|i| match &i.value {
                    PartValue::Text(t) => format!("    ({}, (None, {}))", dq(&i.name), dq(t)),
                    PartValue::File(f) => format!(
                        "    ({}, open({}, \"rb\"))",
                        dq(&i.name),
                        dq(&f.to_string_lossy())
                    ),
                })
                .collect();
            out.push_str(&format!("files = [\n{}\n]\n", fields.join(",\n")));
            args.push("files=files".into());
        }
        _ => {
            if let Some(body) = text_body(p) {
                args.push(format!("data={}.encode(\"utf-8\")", dq(&body)));
            }
        }
    }
    out.push_str(&format!(
        "\nresponse = requests.request({})\nprint(response.status_code, response.text)",
        args.join(", ")
    ));
    out
}

fn rust(p: &Prepared) -> String {
    let multipart = matches!(p.body, Body::Multipart(_));
    let mut chain = format!(
        "    let response = client\n        .request(reqwest::Method::{}, {})",
        p.method.to_uppercase(),
        dq(&p.url)
    );
    for (k, v) in headers_for(p, multipart) {
        chain.push_str(&format!("\n        .header({}, {})", dq(k), dq(v)));
    }
    let mut prelude = String::new();
    match &p.body {
        Body::None => {}
        Body::Multipart(items) => {
            prelude.push_str("    let form = reqwest::multipart::Form::new()");
            for item in items {
                match &item.value {
                    PartValue::Text(t) => {
                        prelude.push_str(&format!(
                            "\n        .text({}, {})",
                            dq(&item.name),
                            dq(t)
                        ));
                    }
                    PartValue::File(f) => prelude.push_str(&format!(
                        "\n        .file({}, {}).await?",
                        dq(&item.name),
                        dq(&f.to_string_lossy())
                    )),
                }
            }
            prelude.push_str(";\n");
            chain.push_str("\n        .multipart(form)");
        }
        _ => {
            if let Some(body) = text_body(p) {
                chain.push_str(&format!("\n        .body({})", dq(&body)));
            }
        }
    }
    format!(
        "// reqwest con las caracteristicas \"multipart\" si hace falta; tokio como runtime\n#[tokio::main]\nasync fn main() -> Result<(), Box<dyn std::error::Error>> {{\n    let client = reqwest::Client::new();\n{prelude}{chain}\n        .send()\n        .await?;\n    println!(\"{{}} {{}}\", response.status(), response.text().await?);\n    Ok(())\n}}"
    )
}

fn go(p: &Prepared) -> String {
    let body = text_body(p);
    let reader = body.as_ref().map_or("nil".to_string(), |b| {
        format!("strings.NewReader({})", dq(b))
    });
    let mut out = format!(
        "package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n\t\"net/http\"\n{}\n)\n\nfunc main() {{\n\treq, _ := http.NewRequest({}, {}, {})\n",
        if body.is_some() { "\t\"strings\"" } else { "" },
        dq(&p.method),
        dq(&p.url),
        reader
    );
    for (k, v) in &p.headers {
        out.push_str(&format!("\treq.Header.Set({}, {})\n", dq(k), dq(v)));
    }
    out.push_str("\n\tres, err := http.DefaultClient.Do(req)\n\tif err != nil {\n\t\tpanic(err)\n\t}\n\tdefer res.Body.Close()\n\tdata, _ := io.ReadAll(res.Body)\n\tfmt.Println(res.StatusCode, string(data))\n}");
    if matches!(p.body, Body::Multipart(_)) {
        out.push_str("\n// El cuerpo multipart se arma con mime/multipart; aqui no se incluye.");
    }
    out
}

fn php_code(p: &Prepared) -> String {
    let mut out = format!(
        "<?php\n$curl = curl_init({});\ncurl_setopt_array($curl, [\n  CURLOPT_RETURNTRANSFER => true,\n  CURLOPT_CUSTOMREQUEST => {},\n",
        php(&p.url),
        php(&p.method)
    );
    if !p.headers.is_empty() {
        out.push_str("  CURLOPT_HTTPHEADER => [\n");
        for (k, v) in &p.headers {
            out.push_str(&format!("    {},\n", php(&format!("{k}: {v}"))));
        }
        out.push_str("  ],\n");
    }
    match &p.body {
        Body::Multipart(items) => {
            out.push_str("  CURLOPT_POSTFIELDS => [\n");
            for item in items {
                match &item.value {
                    PartValue::Text(t) => {
                        out.push_str(&format!("    {} => {},\n", php(&item.name), php(t)));
                    }
                    PartValue::File(f) => out.push_str(&format!(
                        "    {} => new CURLFile({}),\n",
                        php(&item.name),
                        php(&f.to_string_lossy())
                    )),
                }
            }
            out.push_str("  ],\n");
        }
        _ => {
            if let Some(body) = text_body(p) {
                out.push_str(&format!("  CURLOPT_POSTFIELDS => {},\n", php(&body)));
            }
        }
    }
    out.push_str("]);\n$response = curl_exec($curl);\ncurl_close($curl);\necho $response;");
    out
}

fn csharp(p: &Prepared) -> String {
    let mut out = format!(
        "using var client = new HttpClient();\nvar request = new HttpRequestMessage(new HttpMethod({}), {});\n",
        dq(&p.method),
        dq(&p.url)
    );
    let content = text_body(p);
    for (k, v) in &p.headers {
        if content.is_some() && k.eq_ignore_ascii_case("content-type") {
            continue;
        }
        out.push_str(&format!(
            "request.Headers.TryAddWithoutValidation({}, {});\n",
            dq(k),
            dq(v)
        ));
    }
    if let Some(body) = content {
        let media = content_type(p).unwrap_or(if is_json(p) {
            "application/json"
        } else {
            "text/plain"
        });
        let media = media.split(';').next().unwrap_or(media).trim();
        out.push_str(&format!(
            "request.Content = new StringContent({}, System.Text.Encoding.UTF8, {});\n",
            dq(&body),
            dq(media)
        ));
    }
    out.push_str("var response = await client.SendAsync(request);\nConsole.WriteLine($\"{(int)response.StatusCode} {await response.Content.ReadAsStringAsync()}\");");
    out
}

fn java(p: &Prepared) -> String {
    let body = text_body(p);
    let publisher = body.as_ref().map_or_else(
        || "HttpRequest.BodyPublishers.noBody()".to_string(),
        |b| format!("HttpRequest.BodyPublishers.ofString({})", dq(b)),
    );
    let mut out = format!(
        "var request = HttpRequest.newBuilder()\n    .uri(java.net.URI.create({}))\n    .method({}, {})\n",
        dq(&p.url),
        dq(&p.method),
        publisher
    );
    for (k, v) in &p.headers {
        out.push_str(&format!("    .header({}, {})\n", dq(k), dq(v)));
    }
    out.push_str("    .build();\nvar response = HttpClient.newHttpClient().send(request, HttpResponse.BodyHandlers.ofString());\nSystem.out.println(response.statusCode() + \" \" + response.body());");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(body: Body) -> Prepared {
        Prepared {
            method: "POST".into(),
            url: "https://api.test/items?a=1".into(),
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("x-nota".into(), "it's \"ok\"".into()),
            ],
            body,
        }
    }

    #[test]
    fn curl_quotes_single_quotes() {
        let code = generate("curl", &sample(Body::Text("{\"a\":\"it's\"}".into()))).unwrap();
        assert!(code.contains("--data-raw '{\"a\":\"it'\\''s\"}'"));
        assert!(code.contains("--header 'x-nota: it'\\''s \"ok\"'"));
    }

    #[test]
    fn every_language_produces_code() {
        let p = sample(Body::Text("{}".into()));
        for (id, _) in LANGUAGES {
            let code = generate(id, &p).unwrap();
            assert!(code.contains("api.test/items"), "{id}");
        }
    }

    #[test]
    fn unknown_language_is_an_error() {
        assert!(generate("cobol", &sample(Body::None)).is_err());
    }
}
