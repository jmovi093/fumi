//! Variables `{{nombre}}`: busqueda, recursion y variables dinamicas `{{$guid}}`.

use serde_json::{Map, Value};

pub type Vars = Map<String, Value>;

const MAX_DEPTH: usize = 10;

/// Reemplaza las variables de `input`. Lo que no existe queda tal cual y su nombre
/// se agrega a `missing`.
///
/// `escape_json`: el texto esta dentro de un JSON, asi que comillas y saltos
/// de linea del valor deben escaparse.
pub fn interpolate(
    input: &str,
    vars: &Vars,
    escape_json: bool,
    missing: &mut Vec<String>,
) -> String {
    expand(input, vars, escape_json, missing, &mut Vec::new())
}

fn expand(
    input: &str,
    vars: &Vars,
    escape_json: bool,
    missing: &mut Vec<String>,
    seen: &mut Vec<String>,
) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start + 2..].find("}}") else {
            break;
        };
        // En `{{a{{b}}` la variable es la llave mas interna.
        let start = start
            + rest[start + 2..start + 2 + len]
                .rfind("{{")
                .map_or(0, |i| i + 2);
        let end = start + 2 + rest[start + 2..].find("}}").unwrap_or(0);
        let name = &rest[start + 2..end];
        out.push_str(&rest[..start]);

        let cycle = seen.iter().any(|s| s == name) || seen.len() >= MAX_DEPTH;
        let found = match name.strip_prefix('$') {
            Some(dynamic) => dynamic_value(dynamic),
            None if cycle => None,
            None => lookup(vars, name),
        };
        match found {
            Some(value) => {
                let is_text = value.is_string();
                let text = match value {
                    Value::String(s) => s,
                    other => other.to_string(),
                };
                seen.push(name.to_string());
                let expanded = expand(&text, vars, false, missing, seen);
                seen.pop();
                // Objetos y numeros se insertan como JSON, sin escapar.
                if escape_json && is_text {
                    out.push_str(&json_escape(&expanded));
                } else {
                    out.push_str(&expanded);
                }
            }
            None => {
                if !cycle && !missing.iter().any(|m| m == name) {
                    missing.push(name.to_string());
                }
                out.push_str(&rest[start..end + 2]);
            }
        }
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Acepta la clave completa (`process.env.X`) o una ruta dentro de un objeto (`usuario.id`).
pub fn lookup(vars: &Vars, path: &str) -> Option<Value> {
    if let Some(value) = vars.get(path) {
        return Some(value.clone());
    }
    let mut parts = path.split('.');
    let mut current = vars.get(parts.next()?)?;
    for part in parts {
        current = match current {
            Value::Object(map) => map.get(part)?,
            Value::Array(list) => list.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current.clone())
}

fn json_escape(text: &str) -> String {
    let quoted = Value::String(text.into()).to_string();
    quoted[1..quoted.len() - 1].to_string()
}

fn dynamic_value(name: &str) -> Option<Value> {
    const FIRST: [&str; 8] = [
        "Ana", "Luis", "Maria", "Carlos", "Sofia", "Diego", "Elena", "Pablo",
    ];
    const LAST: [&str; 8] = [
        "Mora", "Rojas", "Vargas", "Solano", "Chaves", "Araya", "Quesada", "Brenes",
    ];
    let pick = |list: &[&str]| list[fastrand::usize(..list.len())].to_string();
    let millis = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    };
    Some(match name {
        "guid" | "randomUUID" => uuid::Uuid::new_v4().to_string().into(),
        "timestamp" => (millis() / 1000).into(),
        "isoTimestamp" => iso_from_millis(millis()).into(),
        "randomInt" => fastrand::u32(0..=1000).into(),
        "randomBoolean" => fastrand::bool().into(),
        "randomFirstName" => pick(&FIRST).into(),
        "randomLastName" => pick(&LAST).into(),
        "randomFullName" => format!("{} {}", pick(&FIRST), pick(&LAST)).into(),
        "randomEmail" => format!(
            "{}.{}{}@example.com",
            pick(&FIRST).to_lowercase(),
            pick(&LAST).to_lowercase(),
            fastrand::u32(0..1000)
        )
        .into(),
        _ => return None,
    })
}

/// Fecha UTC sin dependencias. Algoritmo de calendario civil de Howard Hinnant.
fn iso_from_millis(millis: i64) -> String {
    let secs = millis.div_euclid(1000);
    let (days, time) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60,
        millis.rem_euclid(1000)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(input: &str, vars: Value, escape: bool) -> (String, Vec<String>) {
        let mut missing = Vec::new();
        let out = interpolate(input, vars.as_object().unwrap(), escape, &mut missing);
        (out, missing)
    }

    #[test]
    fn recursion_paths_and_missing() {
        let vars = json!({"host": "http://{{dominio}}", "dominio": "x.dev", "u": {"ids": [7]}});
        let (out, missing) = run("{{host}}/{{u.ids.0}}/{{nada}}", vars, false);
        assert_eq!(out, "http://x.dev/7/{{nada}}");
        assert_eq!(missing, ["nada"]);
    }

    #[test]
    fn cycles_terminate() {
        let (out, _) = run("{{a}}", json!({"a": "{{b}}", "b": "{{a}}"}), false);
        assert_eq!(out, "{{a}}");
    }

    #[test]
    fn json_context_escapes_strings_only() {
        let (out, _) = run(
            r#"{"t":"{{t}}","n":{{n}}}"#,
            json!({"t": "a\"b\n", "n": 5}),
            true,
        );
        assert_eq!(out, r#"{"t":"a\"b\n","n":5}"#);
    }

    #[test]
    fn dynamic_and_dates() {
        let (out, missing) = run("{{$guid}}|{{$nope}}", json!({}), false);
        assert_eq!(out.split('|').next().unwrap().len(), 36);
        assert_eq!(missing, ["$nope"]);
        assert_eq!(iso_from_millis(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}
