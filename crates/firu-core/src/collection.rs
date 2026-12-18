//! Una coleccion es una carpeta. No se guarda estado en memoria: cada operacion
//! lee del disco, asi los cambios hechos por fuera se ven de inmediato.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use firu_lang::BruFile;
use firu_lang::model::{Environment, Request, Settings};
use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};

const RESERVED: [&str; 2] = ["folder.bru", "collection.bru"];

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
struct Config {
    name: String,
    ignore: Vec<String>,
    scripts: ScriptsConfig,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
struct ScriptsConfig {
    flow: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Folder,
    Request,
}

/// Un elemento del arbol. `id` es la ruta relativa con `/`.
#[derive(Debug, Clone, Serialize)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
    pub seq: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

impl Node {
    /// Todas las peticiones debajo de este nodo, en orden de ejecucion.
    pub fn requests<'a>(&'a self, out: &mut Vec<&'a Node>) {
        match self.kind {
            NodeKind::Request => out.push(self),
            NodeKind::Folder => self.children.iter().for_each(|c| c.requests(out)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Collection {
    root: PathBuf,
    config: Config,
}

impl Collection {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let root = dunce::canonicalize(path).at(path)?;
        let config_path = root.join("bruno.json");
        if !config_path.is_file() {
            return Err(Error::NotACollection(root));
        }
        let raw = fs::read_to_string(&config_path).at(&config_path)?;
        let config = serde_json::from_str(&raw).map_err(|e| Error::Config(e.to_string()))?;
        Ok(Collection { root, config })
    }

    /// Crea la carpeta con lo minimo y la abre.
    pub fn create(dir: impl AsRef<Path>, name: &str) -> Result<Self> {
        let dir = dir.as_ref();
        let config_path = dir.join("bruno.json");
        if config_path.exists() {
            return Err(Error::AlreadyExists(dir.display().to_string()));
        }
        fs::create_dir_all(dir.join("environments")).at(dir)?;
        let config = serde_json::json!({
            "version": "1",
            "name": name,
            "type": "collection",
            "ignore": ["node_modules", ".git"],
        });
        let text = serde_json::to_string_pretty(&config).unwrap_or_default();
        fs::write(&config_path, text + "\n").at(&config_path)?;
        let gitignore = dir.join(".gitignore");
        if !gitignore.exists() {
            fs::write(&gitignore, ".env\n").at(&gitignore)?;
        }
        Collection::open(dir)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> &str {
        if self.config.name.is_empty() {
            self.root.file_name().and_then(|n| n.to_str()).unwrap_or("")
        } else {
            &self.config.name
        }
    }

    /// Flujo de scripts: en el normal ("sandwich") lo posterior corre de adentro hacia afuera.
    pub fn sequential_scripts(&self) -> bool {
        self.config.scripts.flow == "sequential"
    }

    /// Convierte un id en ruta real, sin permitir salirse de la coleccion.
    pub fn resolve(&self, id: &str) -> Result<PathBuf> {
        let relative = Path::new(id);
        let plain = relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !plain {
            return Err(Error::BadPath(id.into()));
        }
        let path = self.root.join(relative);
        // Un enlace simbolico dentro de la coleccion podria apuntar afuera.
        let mut existing = path.as_path();
        while !existing.exists() {
            existing = existing.parent().unwrap_or(&self.root);
        }
        let real = dunce::canonicalize(existing).at(existing)?;
        if !real.starts_with(&self.root) {
            return Err(Error::BadPath(id.into()));
        }
        Ok(path)
    }

    pub fn read_bru(&self, id: &str) -> Result<BruFile> {
        let path = self.resolve(id)?;
        let source = fs::read_to_string(&path).at(&path)?;
        Ok(BruFile::parse(&source))
    }

    fn write_bru(&self, id: &str, file: &BruFile) -> Result<()> {
        let path = self.resolve(id)?;
        write_atomic(&path, &file.to_string())
    }

    fn ignored(&self, name: &str) -> bool {
        name.starts_with('.')
            || name == "node_modules"
            || self.config.ignore.iter().any(|i| i == name)
    }

    pub fn tree(&self) -> Result<Vec<Node>> {
        self.scan("")
    }

    fn scan(&self, folder: &str) -> Result<Vec<Node>> {
        let dir = self.resolve(folder)?;
        let mut folders = Vec::new();
        let mut requests = Vec::new();
        for entry in fs::read_dir(&dir).at(&dir)? {
            let entry = entry.at(&dir)?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if self.ignored(&name) {
                continue;
            }
            let id = join_id(folder, &name);
            let kind = entry.file_type().at(&dir)?;
            if kind.is_dir() {
                // `datos` guarda archivos JSON para las iteraciones, no peticiones.
                if folder.is_empty() && (name == "environments" || name == "datos") {
                    continue;
                }
                let settings = self.settings(&id).unwrap_or_default();
                folders.push(Node {
                    name: first_non_empty(&settings.name, &name),
                    seq: settings.seq,
                    method: None,
                    children: self.scan(&id)?,
                    kind: NodeKind::Folder,
                    id,
                });
            } else if kind.is_file() && name.ends_with(".bru") && !RESERVED.contains(&name.as_str())
            {
                // Un archivo ilegible no debe tumbar el arbol entero.
                let request = self.request(&id).unwrap_or_default();
                requests.push(Node {
                    name: first_non_empty(&request.name, name.trim_end_matches(".bru")),
                    seq: request.seq,
                    method: Some(request.method),
                    children: Vec::new(),
                    kind: NodeKind::Request,
                    id,
                });
            }
        }
        let order = |n: &Node| (n.seq.unwrap_or(u32::MAX), n.name.to_lowercase());
        folders.sort_by_key(order);
        requests.sort_by_key(order);
        folders.append(&mut requests);
        Ok(folders)
    }

    pub fn request(&self, id: &str) -> Result<Request> {
        Ok(Request::from_bru(&self.read_bru(id)?))
    }

    pub fn save_request(&self, id: &str, request: &Request) -> Result<()> {
        let mut file = self.read_bru(id)?;
        request.apply_to(&mut file);
        self.write_bru(id, &file)
    }

    fn settings_id(folder: &str) -> String {
        if folder.is_empty() {
            "collection.bru".into()
        } else {
            join_id(folder, "folder.bru")
        }
    }

    /// Ajustes de la coleccion (`""`) o de una carpeta. Vacios si no hay archivo.
    pub fn settings(&self, folder: &str) -> Result<Settings> {
        let id = Self::settings_id(folder);
        if !self.resolve(&id)?.is_file() {
            return Ok(Settings::default());
        }
        Ok(Settings::from_bru(&self.read_bru(&id)?))
    }

    pub fn save_settings(&self, folder: &str, settings: &Settings) -> Result<()> {
        let id = Self::settings_id(folder);
        let mut file = if self.resolve(&id)?.is_file() {
            self.read_bru(&id)?
        } else {
            BruFile::default()
        };
        settings.apply_to(&mut file);
        if file.blocks.is_empty() {
            return Ok(());
        }
        self.write_bru(&id, &file)
    }

    /// Carpetas desde la raiz hasta la que contiene `id`. Siempre empieza con `""`.
    pub fn ancestors(id: &str) -> Vec<String> {
        let mut folders = vec![String::new()];
        let parts: Vec<&str> = id.split('/').collect();
        for end in 1..parts.len() {
            folders.push(parts[..end].join("/"));
        }
        folders
    }

    pub fn environments(&self) -> Result<Vec<String>> {
        let dir = self.root.join("environments");
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir).at(&dir)? {
            let path = entry.at(&dir)?.path();
            if path.extension().is_some_and(|e| e == "bru")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                names.push(stem.to_string());
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        Ok(names)
    }

    fn environment_id(name: &str) -> Result<String> {
        Ok(format!("environments/{}.bru", valid_name(name)?))
    }

    pub fn environment(&self, name: &str) -> Result<Environment> {
        let id = Self::environment_id(name)?;
        if !self.resolve(&id)?.is_file() {
            return Err(Error::NotFound(format!("entorno {name}")));
        }
        Ok(Environment::from_bru(&self.read_bru(&id)?))
    }

    /// Crea o actualiza.
    pub fn save_environment(&self, name: &str, env: &Environment) -> Result<()> {
        let id = Self::environment_id(name)?;
        let path = self.resolve(&id)?;
        let mut file = if path.is_file() {
            self.read_bru(&id)?
        } else {
            BruFile::default()
        };
        env.apply_to(&mut file);
        if file.blocks.is_empty() {
            file.set(firu_lang::Block::new_dict("vars", &[]));
        }
        let dir = self.root.join("environments");
        fs::create_dir_all(&dir).at(&dir)?;
        self.write_bru(&id, &file)
    }

    pub fn delete_environment(&self, name: &str) -> Result<()> {
        let path = self.resolve(&Self::environment_id(name)?)?;
        fs::remove_file(&path).at(&path)
    }

    /// Variables de `.env`, que se leen como `{{process.env.X}}`.
    pub fn dotenv(&self) -> BTreeMap<String, String> {
        fs::read_to_string(self.root.join(".env"))
            .map(|text| parse_dotenv(&text))
            .unwrap_or_default()
    }

    fn next_seq(&self, folder: &str) -> Result<u32> {
        let highest = self.scan(folder)?.iter().filter_map(|n| n.seq).max();
        Ok(highest.unwrap_or(0) + 1)
    }

    /// Crea una peticion nueva y devuelve su id.
    pub fn create_request(&self, folder: &str, name: &str, url: &str) -> Result<String> {
        let id = join_id(folder, &format!("{}.bru", valid_name(name)?));
        if self.resolve(&id)?.exists() {
            return Err(Error::AlreadyExists(id));
        }
        let request = Request {
            name: name.trim().into(),
            kind: "http".into(),
            seq: Some(self.next_seq(folder)?),
            method: "get".into(),
            url: url.into(),
            ..Request::default()
        };
        let mut file = BruFile::default();
        request.apply_to(&mut file);
        self.write_bru(&id, &file)?;
        Ok(id)
    }

    pub fn create_folder(&self, parent: &str, name: &str) -> Result<String> {
        let id = join_id(parent, valid_name(name)?);
        let path = self.resolve(&id)?;
        if path.exists() {
            return Err(Error::AlreadyExists(id));
        }
        let seq = self.next_seq(parent)?;
        fs::create_dir(&path).at(&path)?;
        self.save_settings(
            &id,
            &Settings {
                name: name.trim().into(),
                seq: Some(seq),
                ..Settings::default()
            },
        )?;
        Ok(id)
    }

    /// Renombra archivo y nombre visible. Devuelve el id nuevo.
    pub fn rename(&self, id: &str, name: &str) -> Result<String> {
        let from = self.resolve(id)?;
        if id.is_empty() || !from.exists() {
            return Err(Error::NotFound(id.into()));
        }
        let folder = from.is_dir();
        let stem = valid_name(name)?;
        let file_name = if folder {
            stem.to_string()
        } else {
            format!("{stem}.bru")
        };
        let new_id = join_id(parent_id(id), &file_name);
        let to = self.resolve(&new_id)?;
        if to != from && to.exists() {
            return Err(Error::AlreadyExists(new_id));
        }
        fs::rename(&from, &to).at(&from)?;
        if folder {
            let mut settings = self.settings(&new_id)?;
            settings.name = name.trim().into();
            self.save_settings(&new_id, &settings)?;
        } else {
            let mut request = self.request(&new_id)?;
            request.name = name.trim().into();
            self.save_request(&new_id, &request)?;
        }
        Ok(new_id)
    }

    pub fn duplicate(&self, id: &str) -> Result<String> {
        let mut request = self.request(id)?;
        let folder = parent_id(id);
        let base = request.name.clone();
        let (name, new_id) = (1..)
            .map(|n| {
                let name = if n == 1 {
                    format!("{base} copia")
                } else {
                    format!("{base} copia {n}")
                };
                let new_id = join_id(folder, &format!("{name}.bru"));
                (name, new_id)
            })
            .find(|(_, new_id)| !self.root.join(new_id).exists())
            .ok_or_else(|| Error::AlreadyExists(id.into()))?;
        let mut file = self.read_bru(id)?;
        request.name = name;
        request.seq = Some(self.next_seq(folder)?);
        request.apply_to(&mut file);
        self.write_bru(&new_id, &file)?;
        Ok(new_id)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let path = self.resolve(id)?;
        if id.is_empty() {
            return Err(Error::BadPath("la raiz de la coleccion".into()));
        }
        if path.is_dir() {
            fs::remove_dir_all(&path).at(&path)
        } else {
            fs::remove_file(&path).at(&path)
        }
    }
}

pub fn join_id(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.into()
    } else {
        format!("{folder}/{name}")
    }
}

pub fn parent_id(id: &str) -> &str {
    id.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn first_non_empty(a: &str, b: &str) -> String {
    if a.is_empty() { b.into() } else { a.into() }
}

/// Rechaza nombres que romperian la ruta en cualquier sistema operativo.
pub fn valid_name(name: &str) -> Result<&str> {
    let name = name.trim();
    let bad = name.is_empty()
        || name.len() > 120
        || name.starts_with('.')
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || RESERVED.iter().any(|r| r.trim_end_matches(".bru") == name);
    if bad {
        Err(Error::BadName(name.into()))
    } else {
        Ok(name)
    }
}

/// Escribe a un temporal y renombra: un corte a la mitad no deja el archivo roto.
pub(crate) fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".firu-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, content).at(&tmp)?;
    fs::rename(&tmp, path).at(path)
}

fn parse_dotenv(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let quoted = value.len() >= 2
                && (value.starts_with('"') && value.ends_with('"')
                    || value.starts_with('\'') && value.ends_with('\''));
            let value = if quoted {
                &value[1..value.len() - 1]
            } else {
                value.split(" #").next().unwrap_or("").trim()
            };
            Some((key.trim().to_string(), value.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crud_stays_inside_the_collection() {
        let dir = tempfile::tempdir().unwrap();
        let col = Collection::create(dir.path().join("api"), "API").unwrap();
        let folder = col.create_folder("", "Usuarios").unwrap();
        let id = col.create_request(&folder, "Listar", "http://x").unwrap();
        assert_eq!(id, "Usuarios/Listar.bru");

        let copy = col.duplicate(&id).unwrap();
        assert_eq!(col.request(&copy).unwrap().seq, Some(2));
        let renamed = col.rename(&copy, "Buscar").unwrap();
        assert_eq!(col.request(&renamed).unwrap().name, "Buscar");

        let tree = col.tree().unwrap();
        assert_eq!(tree[0].children.len(), 2);

        assert!(col.resolve("../fuera").is_err());
        assert!(col.resolve("/etc/passwd").is_err());
        assert!(col.create_request("", "a/b", "").is_err());
        assert!(col.delete("").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_escape() {
        let dir = tempfile::tempdir().unwrap();
        let col = Collection::create(dir.path().join("api"), "API").unwrap();
        std::os::unix::fs::symlink("/etc", col.root().join("fuera")).unwrap();
        assert!(col.resolve("fuera/passwd").is_err());
    }

    #[test]
    fn dotenv_quotes_and_comments() {
        let vars = parse_dotenv("# c\nA=1\nexport B=\"dos palabras\"\nC=x # nota\n");
        assert_eq!(vars["A"], "1");
        assert_eq!(vars["B"], "dos palabras");
        assert_eq!(vars["C"], "x");
    }
}
