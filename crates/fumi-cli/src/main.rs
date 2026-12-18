//! `fumi`: la misma logica que la interfaz, desde la terminal.

mod check;
mod mcp;
mod report;

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};
use fumi_core::http::HttpOptions;
use fumi_core::{Collection, Node, NodeKind, RunOptions, Session, run_iterations, run_many};

#[derive(Parser)]
#[command(
    name = "fumi",
    version,
    about = "Cliente de API compatible con colecciones .bru"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Dice si hay una version nueva de Fumi.
    Update,
    /// Ejecuta peticiones o carpetas. Sale con 1 si algo falla.
    Run(RunArgs),
    /// Muestra el arbol y los entornos de una coleccion.
    Ls {
        #[arg(default_value = ".")]
        collection: PathBuf,
    },
    /// Busca errores sin enviar nada: variables sin definir, archivos raros.
    Check {
        #[arg(default_value = ".")]
        collection: PathBuf,
        /// Entorno a revisar. Sin esto revisa todos.
        #[arg(long)]
        env: Option<String>,
    },
    /// Crea una coleccion nueva.
    New {
        dir: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Abre la interfaz web sobre una carpeta.
    Serve {
        /// Coleccion, o carpeta que contiene colecciones.
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Usar una IP distinta de 127.0.0.1 expone Fumi a esa red.
        #[arg(long, default_value = "127.0.0.1")]
        host: IpAddr,
        #[arg(long, default_value_t = 4680)]
        port: u16,
        /// Nombre extra aceptado en el header Host (repetible).
        #[arg(long)]
        allow_host: Vec<String>,
        #[arg(long, env = "FUMI_TOKEN", hide_env_values = true)]
        token: Option<String>,
    },
    /// Imprime el codigo que hace una peticion en otro lenguaje (curl, python, rust...).
    Code {
        /// Peticion, relativa a la coleccion (ej. `Productos/Listar productos.bru`).
        request: String,
        #[arg(short = 'C', long, default_value = ".")]
        collection: PathBuf,
        #[arg(long)]
        env: Option<String>,
        /// Lenguaje: curl, python, javascript, node-axios, rust, go, php, csharp, java, powershell, httpie.
        #[arg(short, long, default_value = "curl")]
        lang: String,
    },
    /// Servidor MCP por stdin/stdout, para que un agente de IA maneje Fumi.
    Mcp {
        /// Carpeta con colecciones (o una coleccion).
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// API de prueba en memoria, para la coleccion de ejemplo.
    Demo {
        #[arg(long, default_value_t = 4477)]
        port: u16,
    },
}

#[derive(Args)]
struct RunArgs {
    /// Peticiones o carpetas, relativas a la coleccion. Sin nada: todo.
    paths: Vec<String>,
    #[arg(short = 'C', long, default_value = ".")]
    collection: PathBuf,
    #[arg(long)]
    env: Option<String>,
    /// nombre=valor, por encima del entorno (repetible).
    #[arg(long = "env-var", value_name = "NOMBRE=VALOR")]
    env_vars: Vec<String>,
    /// Detenerse en el primer fallo.
    #[arg(long)]
    bail: bool,
    /// No verificar certificados TLS.
    #[arg(long)]
    insecure: bool,
    /// Segundos de espera por peticion.
    #[arg(long, default_value_t = 60)]
    timeout: u64,
    /// Repite la ejecucion por cada fila de un archivo JSON (lista de objetos).
    /// Es una ruta o el nombre de un archivo de `datos/` de la coleccion.
    #[arg(long, value_name = "ARCHIVO")]
    data: Option<String>,
    /// Escribe el reporte en JSON (`-` para la salida estandar).
    #[arg(long, value_name = "ARCHIVO")]
    json: Option<PathBuf>,
    /// Muestra headers, cuerpo y console.log.
    #[arg(short, long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    match dispatch(Cli::parse().command).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

async fn dispatch(command: Command) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match command {
        Command::Run(args) => run(args).await,
        Command::Ls { collection } => {
            let collection = Collection::open(collection)?;
            println!("{}", collection.name());
            print_tree(&collection.tree()?, 1);
            let envs = collection.environments()?;
            if !envs.is_empty() {
                println!("\nentornos: {}", envs.join(", "));
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Check { collection, env } => {
            let problems = check::check(&Collection::open(collection)?, env.as_deref())?;
            for problem in &problems {
                println!("{problem}");
            }
            if problems.is_empty() {
                println!("sin problemas");
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Command::New { dir, name } => {
            let fallback = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("coleccion");
            let collection = Collection::create(&dir, name.as_deref().unwrap_or(fallback))?;
            println!("coleccion creada en {}", collection.root().display());
            Ok(ExitCode::SUCCESS)
        }
        Command::Serve {
            dir,
            host,
            port,
            allow_host,
            token,
        } => serve(&dir, host, port, allow_host, token).await,
        Command::Update => {
            let current = env!("CARGO_PKG_VERSION");
            match fumi_core::update::check(current).await {
                Ok(Some(info)) if info.available => {
                    println!(
                        "Hay una version nueva: {} (tienes {})",
                        info.latest, info.current
                    );
                    println!("{}", info.url);
                }
                Ok(_) => println!("Fumi {current} esta al dia."),
                Err(error) => return Err(format!("no se pudo consultar: {error}").into()),
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Code {
            request,
            collection,
            env,
            lang,
        } => {
            let collection = Collection::open(collection)?;
            let id = select(&collection.tree()?, std::slice::from_ref(&request))?
                .into_iter()
                .next()
                .ok_or("no hay peticion con ese nombre")?
                .0;
            let options = RunOptions {
                environment: env,
                system_env: true,
                ..RunOptions::default()
            };
            let (prepared, missing) =
                fumi_core::prepare_only(&collection, &id, None, &Session::default(), &options)?;
            println!("{}", fumi_core::codegen::generate(&lang, &prepared)?);
            if !missing.is_empty() {
                eprintln!("aviso: variables sin definir: {}", missing.join(", "));
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Mcp { dir } => {
            mcp::serve(&dir).await?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Demo { port } => {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            println!("API de prueba en http://{}", listener.local_addr()?);
            fumi_server::serve(listener, fumi_server::demo::router()).await?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

async fn serve(
    dir: &Path,
    host: IpAddr,
    port: u16,
    allowed_hosts: Vec<String>,
    token: Option<String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let token = match token {
        Some(token) if token.len() >= 16 => token,
        Some(_) => return Err("el token debe tener al menos 16 caracteres".into()),
        None => fumi_server::load_or_create_token()?,
    };
    let listener = tokio::net::TcpListener::bind(SocketAddr::new(host, port)).await?;
    let address = listener.local_addr()?;
    let shown = allowed_hosts
        .first()
        .cloned()
        .unwrap_or_else(|| address.ip().to_string());
    let config = fumi_server::Config {
        root: dir.to_path_buf(),
        token: token.clone(),
        allowed_hosts,
    };
    let router = fumi_server::app(config, address)?;
    println!("Fumi en http://{shown}:{}/#token={token}", address.port());
    if !address.ip().is_loopback() {
        println!("aviso: accesible desde la red. Quien tenga el enlace controla esta carpeta.");
    }
    fumi_server::serve(listener, router).await?;
    Ok(ExitCode::SUCCESS)
}

fn print_tree(nodes: &[Node], depth: usize) {
    for node in nodes {
        let pad = "  ".repeat(depth);
        match node.kind {
            NodeKind::Folder => {
                println!("{pad}{}/", node.name);
                print_tree(&node.children, depth + 1);
            }
            NodeKind::Request => {
                let method = node.method.as_deref().unwrap_or("").to_uppercase();
                println!("{pad}{method:<7} {}  ({})", node.name, node.id);
            }
        }
    }
}

/// Traduce los argumentos (archivos o carpetas) a peticiones en orden.
fn select(tree: &[Node], paths: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut all = Vec::new();
    tree.iter().for_each(|n| n.requests(&mut all));
    let pair = |n: &&Node| (n.id.clone(), n.name.clone());
    if paths.is_empty() {
        return Ok(all.iter().map(pair).collect());
    }
    let mut selected = Vec::new();
    for path in paths {
        let wanted = path.trim_start_matches("./").trim_end_matches('/');
        let folder = format!("{wanted}/");
        let found: Vec<_> = all
            .iter()
            .filter(|n| {
                n.id == wanted
                    || n.id == format!("{wanted}.bru")
                    || n.id.starts_with(&folder)
                    || wanted == "."
            })
            .map(pair)
            .collect();
        if found.is_empty() {
            return Err(format!("no hay peticiones en '{path}'"));
        }
        selected.extend(found);
    }
    Ok(selected)
}

async fn run(args: RunArgs) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let collection = Collection::open(&args.collection)?;
    if let Some(env) = &args.env {
        collection.environment(env)?;
    }
    let mut options = RunOptions {
        environment: args.env.clone(),
        system_env: true,
        http: HttpOptions {
            insecure: args.insecure,
            timeout: Duration::from_secs(args.timeout),
            ..HttpOptions::default()
        },
        ..RunOptions::default()
    };
    for pair in &args.env_vars {
        let (name, value) = pair
            .split_once('=')
            .ok_or_else(|| format!("--env-var espera nombre=valor, no '{pair}'"))?;
        options.extra_env.insert(name.into(), value.into());
    }
    let ids = select(&collection.tree()?, &args.paths)?;
    let mut session = Session::default();
    // Con `--json -` la salida estandar es solo el JSON.
    let quiet = args.json.as_deref() == Some(Path::new("-"));

    let results = if let Some(data) = &args.data {
        if args.bail {
            return Err("--bail no se combina con --data".into());
        }
        let path = {
            let direct = PathBuf::from(data);
            if direct.is_file() {
                direct
            } else {
                collection.root().join("datos").join(format!("{data}.json"))
            }
        };
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
        let rows = fumi_core::parse_rows(&text).map_err(|m| format!("{}: {m}", path.display()))?;
        if rows.is_empty() {
            return Err("el archivo de datos no tiene filas".into());
        }
        let mut current = 0;
        run_iterations(&collection, &ids, &rows, &mut session, &options, |r| {
            if quiet {
                return;
            }
            if r.iteration != Some(current) {
                current = r.iteration.unwrap_or(0);
                println!("\n-- iteracion {current} de {} --", rows.len());
            }
            report::print(r, args.verbose);
        })
        .await?
    } else if args.bail {
        let mut results = Vec::new();
        for id in &ids {
            let one = std::slice::from_ref(id);
            let mut batch = run_many(&collection, one, &mut session, &options, |r| {
                if !quiet {
                    report::print(r, args.verbose);
                }
            })
            .await?;
            let failed = batch.iter().any(|r| !r.passed());
            results.append(&mut batch);
            if failed {
                break;
            }
        }
        results
    } else {
        run_many(&collection, &ids, &mut session, &options, |r| {
            if !quiet {
                report::print(r, args.verbose);
            }
        })
        .await?
    };

    if !quiet {
        report::summary(&results);
    }
    if let Some(path) = &args.json {
        let json = serde_json::to_string_pretty(&report::json(&results))?;
        if quiet {
            println!("{json}");
        } else {
            std::fs::write(path, json)?;
        }
    }
    let ok = results.iter().all(|r| r.passed());
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
