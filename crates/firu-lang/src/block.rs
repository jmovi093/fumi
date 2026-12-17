//! Separacion del archivo en bloques.
//!
//! La regla del formato es simple: un bloque abre con `nombre {` en la columna 0
//! y cierra con `}` en la columna 0. Como el contenido va indentado, se puede
//! cortar el archivo sin entender que hay dentro de cada bloque.

use crate::dict::{Entry, parse_entries, write_entries};

/// Que forma tiene el contenido de un bloque. Depende solo del nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// `clave: valor`
    Dict,
    /// Texto libre indentado dos espacios (cuerpos, scripts, docs).
    Text,
    /// Elementos entre corchetes.
    List,
}

impl BlockKind {
    fn of(name: &str, open: char) -> Self {
        if open == '[' {
            return BlockKind::List;
        }
        let text = matches!(
            name,
            "body"
                | "body:json"
                | "body:text"
                | "body:xml"
                | "body:sparql"
                | "body:graphql"
                | "body:graphql:vars"
                | "tests"
                | "docs"
                | "example"
        ) || name.starts_with("script:");
        if text {
            BlockKind::Text
        } else {
            BlockKind::Dict
        }
    }
}

/// Un trozo del archivo. `source` es el texto exacto, sin el salto final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Nombre (`headers`, `body:json`). Vacio para texto suelto entre bloques.
    pub name: String,
    pub source: String,
}

impl Block {
    fn open_char(&self) -> Option<char> {
        let header = self.source.lines().next()?.trim_end();
        header.chars().last().filter(|c| matches!(c, '{' | '['))
    }

    pub fn kind(&self) -> BlockKind {
        BlockKind::of(&self.name, self.open_char().unwrap_or('{'))
    }

    /// Las lineas entre la apertura y el cierre.
    pub fn inner(&self) -> String {
        let lines: Vec<&str> = self.source.split('\n').collect();
        if lines.len() < 2 {
            return String::new();
        }
        // Un archivo truncado puede no tener cierre: en ese caso no se descarta nada.
        let closed = lines
            .last()
            .is_some_and(|l| l.starts_with('}') || l.starts_with(']'));
        let end = if closed { lines.len() - 1 } else { lines.len() };
        lines[1..end]
            .iter()
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Contenido de un bloque de texto, ya sin la indentacion.
    pub fn text(&self) -> String {
        outdent(&self.inner(), 2)
    }

    pub fn entries(&self) -> Vec<Entry> {
        parse_entries(&self.inner(), self.name == "assert")
    }

    /// Elementos de un bloque lista (`vars:secret [ a, b ]`).
    pub fn items(&self) -> Vec<String> {
        self.inner()
            .split([',', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('@'))
            .map(String::from)
            .collect()
    }

    pub fn new_text(name: &str, text: &str) -> Self {
        let body = indent(&text.replace("\r\n", "\n"), 2);
        Block {
            name: name.into(),
            source: format!("{name} {{\n{body}\n}}"),
        }
    }

    pub fn new_dict(name: &str, entries: &[Entry]) -> Self {
        let body = write_entries(entries, name == "assert");
        let source = if body.is_empty() {
            format!("{name} {{\n}}")
        } else {
            format!("{name} {{\n{body}\n}}")
        };
        Block {
            name: name.into(),
            source,
        }
    }

    pub fn new_list(name: &str, items: &[String]) -> Self {
        let body = items
            .iter()
            .map(|i| format!("  {i}"))
            .collect::<Vec<_>>()
            .join(",\n");
        Block {
            name: name.into(),
            source: format!("{name} [\n{body}\n]"),
        }
    }
}

/// Un archivo `.bru` completo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BruFile {
    pub blocks: Vec<Block>,
    /// Si el archivo original terminaba en salto de linea.
    trailing_newline: bool,
}

impl Default for BruFile {
    fn default() -> Self {
        BruFile {
            blocks: Vec::new(),
            trailing_newline: true,
        }
    }
}

impl BruFile {
    /// Nunca falla: lo que no se reconoce se guarda como texto suelto.
    pub fn parse(src: &str) -> Self {
        let trailing_newline = src.ends_with('\n');
        let body = src.strip_suffix('\n').unwrap_or(src);
        let lines: Vec<&str> = if body.is_empty() {
            Vec::new()
        } else {
            body.split('\n').collect()
        };

        let mut blocks = Vec::new();
        let mut loose: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let Some((name, open)) = header(lines[i]) else {
                loose.push(lines[i]);
                i += 1;
                continue;
            };
            flush_loose(&mut blocks, &mut loose);
            let close = if open == '{' { '}' } else { ']' };
            let mut end = i + 1;
            while end < lines.len() && !lines[end].starts_with(close) {
                end += 1;
            }
            let last = end.min(lines.len() - 1);
            blocks.push(Block {
                name: name.to_string(),
                source: lines[i..=last].join("\n"),
            });
            i = last + 1;
        }
        flush_loose(&mut blocks, &mut loose);

        BruFile {
            blocks,
            trailing_newline,
        }
    }

    pub fn get(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.name == name)
    }

    /// Reemplaza el bloque si existe; si no, lo agrega al final con una linea en blanco antes.
    pub fn set(&mut self, block: Block) {
        if let Some(existing) = self.blocks.iter_mut().find(|b| b.name == block.name) {
            *existing = block;
            return;
        }
        if self.blocks.last().is_some_and(|b| !b.name.is_empty()) {
            self.blocks.push(Block {
                name: String::new(),
                source: String::new(),
            });
        }
        self.blocks.push(block);
        self.trailing_newline = true;
    }

    /// Quita el bloque y el espacio en blanco que lo separaba del anterior.
    pub fn remove(&mut self, name: &str) {
        let Some(pos) = self.blocks.iter().position(|b| b.name == name) else {
            return;
        };
        self.blocks.remove(pos);
        let blank = |b: &Block| b.name.is_empty() && b.source.trim().is_empty();
        if pos > 0 && blank(&self.blocks[pos - 1]) {
            self.blocks.remove(pos - 1);
        } else if pos < self.blocks.len() && blank(&self.blocks[pos]) {
            self.blocks.remove(pos);
        }
    }
}

impl std::fmt::Display for BruFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, block) in self.blocks.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            f.write_str(&block.source)?;
        }
        if self.trailing_newline && !self.blocks.is_empty() {
            f.write_str("\n")?;
        }
        Ok(())
    }
}

fn flush_loose(blocks: &mut Vec<Block>, loose: &mut Vec<&str>) {
    if !loose.is_empty() {
        blocks.push(Block {
            name: String::new(),
            source: loose.join("\n"),
        });
        loose.clear();
    }
}

/// Reconoce `nombre {` o `nombre [` al inicio de una linea.
fn header(line: &str) -> Option<(&str, char)> {
    let line = line.trim_end();
    if !line.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let open = line.chars().last()?;
    if open != '{' && open != '[' {
        return None;
    }
    let name = line[..line.len() - 1].trim_end();
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":_-.".contains(c));
    valid.then_some((name, open))
}

pub(crate) fn indent(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    text.split('\n')
        .map(|l| format!("{pad}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Quita hasta `spaces` espacios al inicio de cada linea.
pub(crate) fn outdent(text: &str, spaces: usize) -> String {
    text.split('\n')
        .map(|l| {
            let lead = l.len() - l.trim_start_matches(' ').len();
            &l[lead.min(spaces)..]
        })
        .collect::<Vec<_>>()
        .join("\n")
}
