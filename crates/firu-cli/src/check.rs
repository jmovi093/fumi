//! Revision estatica de una coleccion. Pensada para que un agente que acaba de
//! escribir archivos `.bru` sepa si quedaron bien sin enviar nada.

use std::collections::BTreeSet;

use firu_core::prepare::{Chain, draft, finish};
use firu_core::run::environment_vars;
use firu_core::{Collection, Node, RunOptions, Session};
use firu_lang::model::Settings;

pub fn check(
    collection: &Collection,
    only: Option<&str>,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut problems = BTreeSet::new();
    let tree = collection.tree()?;
    let mut requests: Vec<&Node> = Vec::new();
    tree.iter().for_each(|n| n.requests(&mut requests));

    let environments: Vec<Option<String>> = match only {
        Some(name) => {
            collection.environment(name)?;
            vec![Some(name.to_string())]
        }
        None => {
            let all = collection.environments()?;
            if all.is_empty() {
                vec![None]
            } else {
                all.into_iter().map(Some).collect()
            }
        }
    };

    // Lo que algun script o vars:post-response puede definir en ejecucion.
    let mut produced = BTreeSet::new();
    let mut all_levels = Vec::new();
    for node in &requests {
        let request = collection.request(&node.id)?;
        let levels: Vec<Settings> = Collection::ancestors(&node.id)
            .iter()
            .map(|f| collection.settings(f))
            .collect::<Result<_, _>>()?;
        for common in levels.iter().map(|l| &l.common).chain([&request.common]) {
            produced.extend(common.vars_post.iter().map(|v| v.key.clone()));
            for script in [&common.script_pre, &common.script_post, &common.tests] {
                produced.extend(set_variables(script));
            }
        }
        all_levels.push((node, request, levels));
    }

    for (node, request, levels) in &all_levels {
        if request.method.is_empty() {
            problems.insert(format!(
                "{}: falta el bloque del metodo (get, post...)",
                node.id
            ));
            continue;
        }
        for param in request.query.iter().filter(|p| p.enabled) {
            if !request.url.contains(&format!("{}=", param.key)) {
                problems.insert(format!(
                    "{}: el parametro '{}' esta en params:query pero no en la url",
                    node.id, param.key
                ));
            }
        }
        for env in &environments {
            let options = RunOptions {
                environment: env.clone(),
                system_env: true,
                ..RunOptions::default()
            };
            let chain = Chain { levels, request };
            let mut vars = environment_vars(collection, &Session::default(), &options)?;
            let (in_collection, folder, own) = chain.pre_vars();
            for (key, value) in in_collection.into_iter().chain(folder).chain(own) {
                vars.insert(key, value);
            }
            for (key, value) in collection.dotenv() {
                vars.insert(format!("process.env.{key}"), value.into());
            }
            let suffix = env
                .as_ref()
                .map(|e| format!(" (entorno {e})"))
                .unwrap_or_default();
            let mut missing = Vec::new();
            if let Err(error) = finish(&chain, draft(&chain), &vars, &mut missing) {
                problems.insert(format!("{}: {error}{suffix}", node.id));
            }
            for name in missing.into_iter().filter(|n| !produced.contains(n)) {
                problems.insert(format!(
                    "{}: variable sin definir '{name}'{suffix}",
                    node.id
                ));
            }
        }
    }
    Ok(problems.into_iter().collect())
}

/// Nombres en `bru.setVar("x", ...)`, `setEnvVar` y `setCollectionVar`.
fn set_variables(script: &str) -> Vec<String> {
    ["setVar(", "setEnvVar(", "setCollectionVar("]
        .iter()
        .flat_map(|call| script.split(call).skip(1))
        .filter_map(|rest| {
            let rest = rest.trim_start();
            let quote = rest.chars().next().filter(|c| "\"'`".contains(*c))?;
            rest[1..].split(quote).next().map(String::from)
        })
        .collect()
}
