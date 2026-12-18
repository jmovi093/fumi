//! Nucleo de Fumi: todo lo que una peticion necesita, sin saber de interfaces.
//!
//! `collection` lee y escribe la carpeta, `prepare` arma la peticion, `http` la envia,
//! `script` corre JavaScript y `run` une las fases en orden.

pub mod codegen;
pub mod collection;
mod data;
mod error;
pub mod http;
pub mod prepare;
pub mod run;
pub mod script;
pub mod secrets;
pub mod update;
pub mod vars;

pub use collection::{Collection, Node, NodeKind};
pub use data::parse_rows;
pub use error::{Error, Result};
pub use run::{
    RunOptions, RunResult, Session, prepare_only, run_iterations, run_many, run_request,
};
