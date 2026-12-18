use std::io::IsTerminal;

use fumi_core::RunResult;
use serde_json::{Value, json};

fn paint(code: &str, text: &str) -> String {
    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    if color {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn mark(ok: bool) -> String {
    if ok {
        paint("32", "ok   ")
    } else {
        paint("31", "fallo")
    }
}

pub fn print(result: &RunResult, verbose: bool) {
    let status = result.response.as_ref().map_or_else(
        || {
            if result.skipped {
                "omitida".into()
            } else {
                "sin respuesta".into()
            }
        },
        |r| format!("{} {} en {} ms", r.status, r.status_text, r.total_ms),
    );
    println!(
        "{} {}  {}",
        mark(result.passed()),
        result.name,
        paint("2", &status)
    );
    if let Some(error) = &result.error {
        println!("      {error}");
    }
    for error in &result.script_errors {
        println!("      {error}");
    }
    for check in result.assertions.iter().chain(&result.tests) {
        if !check.passed || verbose {
            println!("      {} {}", mark(check.passed), check.name);
        }
        if let Some(error) = &check.error {
            println!("            {error}");
        }
    }
    if !result.missing.is_empty() {
        println!("      sin definir: {}", result.missing.join(", "));
    }
    if !verbose {
        return;
    }
    if let Some(request) = &result.request {
        println!("      > {} {}", request.method, request.url);
        for (name, value) in &request.headers {
            println!("      > {name}: {value}");
        }
    }
    if let Some(response) = &result.response {
        for (name, value) in &response.headers {
            println!("      < {name}: {value}");
        }
        println!("{}", String::from_utf8_lossy(&response.body));
    }
    for log in &result.logs {
        println!("      [{}] {}", log.level, log.text);
    }
}

pub fn summary(results: &[RunResult]) {
    let passed = results.iter().filter(|r| r.passed()).count();
    let checks = results
        .iter()
        .flat_map(|r| r.tests.iter().chain(&r.assertions));
    let (ok, total) = checks.fold((0, 0), |(ok, total), c| {
        (ok + usize::from(c.passed), total + 1)
    });
    println!(
        "\npeticiones: {passed}/{} correctas   comprobaciones: {ok}/{total}",
        results.len()
    );
}

pub fn json(results: &[RunResult]) -> Value {
    let items: Vec<Value> = results
        .iter()
        .map(|r| {
            let mut value = serde_json::to_value(r).unwrap_or_default();
            value["passed"] = r.passed().into();
            if let Some(response) = &r.response {
                value["response"]["body"] = response.body_value();
            }
            value
        })
        .collect();
    let passed = results.iter().filter(|r| r.passed()).count();
    json!({ "total": results.len(), "passed": passed, "results": items })
}
