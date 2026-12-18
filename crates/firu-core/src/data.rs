//! Datos para ejecutar una carpeta varias veces: archivos JSON en `datos/`.
//!
//! Cada archivo es una lista de objetos; cada objeto es una iteracion y sus
//! claves se usan como `{{clave}}`. Se editan a mano, con un agente o en la tabla de la interfaz.

use serde_json::Value;

use crate::collection::{Collection, valid_name};
use crate::error::{Error, IoContext, Result};
use crate::vars::Vars;

const DIR: &str = "datos";

impl Collection {
    /// Nombres (sin `.json`) de los archivos de datos.
    pub fn data_files(&self) -> Result<Vec<String>> {
        let dir = self.root().join(DIR);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Ok(Vec::new());
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_string)
            })
            .collect();
        names.sort();
        Ok(names)
    }

    /// Las filas tal como estan en el archivo.
    pub fn read_data(&self, name: &str) -> Result<Vec<Vars>> {
        let path = self
            .root()
            .join(DIR)
            .join(format!("{}.json", valid_name(name)?));
        let text = std::fs::read_to_string(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::NotFound(format!("datos/{name}.json"))
            } else {
                Error::Io {
                    path: path.clone(),
                    source: e,
                }
            }
        })?;
        parse_rows(&text).map_err(|m| Error::Invalid(format!("datos/{name}.json: {m}")))
    }

    pub fn save_data(&self, name: &str, rows: &[Vars]) -> Result<()> {
        let dir = self.root().join(DIR);
        std::fs::create_dir_all(&dir).at(&dir)?;
        let path = dir.join(format!("{}.json", valid_name(name)?));
        let json = serde_json::to_string_pretty(rows).map_err(|e| Error::Config(e.to_string()))?;
        std::fs::write(&path, json + "\n").at(&path)
    }

    pub fn delete_data(&self, name: &str) -> Result<()> {
        let path = self
            .root()
            .join(DIR)
            .join(format!("{}.json", valid_name(name)?));
        std::fs::remove_file(&path).at(&path)
    }
}

/// Acepta `[ {...}, {...} ]`. Los valores pueden ser texto, numeros, booleanos u objetos.
pub fn parse_rows(text: &str) -> std::result::Result<Vec<Vars>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("no es JSON valido: {e}"))?;
    let Value::Array(items) = value else {
        return Err("debe ser una lista de objetos: [ { \"campo\": \"valor\" }, ... ]".into());
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| match item {
            Value::Object(map) => Ok(map),
            _ => Err(format!("la fila {} no es un objeto", i + 1)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_must_be_objects() {
        assert!(parse_rows("[{\"a\":1},{\"a\":2}]").unwrap().len() == 2);
        assert!(parse_rows("{\"a\":1}").is_err());
        assert!(parse_rows("[1]").unwrap_err().contains("fila 1"));
        assert!(parse_rows("nada").is_err());
    }

    #[test]
    fn save_then_read_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let collection = Collection::create(dir.path().join("c"), "c").unwrap();
        assert!(collection.data_files().unwrap().is_empty());
        let rows = parse_rows("[{\"usuario\":\"ana\"},{\"usuario\":\"luis\"}]").unwrap();
        collection.save_data("usuarios", &rows).unwrap();
        assert_eq!(collection.data_files().unwrap(), ["usuarios"]);
        assert_eq!(collection.read_data("usuarios").unwrap(), rows);
        assert!(collection.read_data("../fuera").is_err());
    }
}
