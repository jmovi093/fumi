use std::path::PathBuf;

/// Errores con un mensaje que se puede mostrar tal cual a quien usa Fumi.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no se pudo acceder a {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} no es una coleccion: falta bruno.json")]
    NotACollection(PathBuf),
    #[error("bruno.json invalido: {0}")]
    Config(String),
    #[error("ruta no permitida: {0}")]
    BadPath(String),
    #[error("nombre no valido: {0}")]
    BadName(String),
    #[error("ya existe: {0}")]
    AlreadyExists(String),
    #[error("no existe: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Agrega la ruta al error de E/S, que por si solo no dice que archivo fallo.
pub(crate) trait IoContext<T> {
    fn at(self, path: &std::path::Path) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: &std::path::Path) -> Result<T> {
        self.map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}
