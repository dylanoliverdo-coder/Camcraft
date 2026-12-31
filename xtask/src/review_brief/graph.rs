//! The callers that a graphify graph knows, for `cargo xtask review-brief` (#9750). It reads `graph.json` in one
//! pass and not through `graphify affected`: that command prints no confidence of an edge, refuses a name that two
//! files have, and loads the full graph again for each name (about 10 s).
//! Provenance: the node-link JSON that graphify writes (`nodes`, `links`, `built_at_commit`); our own code.

use std::collections::{HashMap, HashSet};
use std::path::Path;

/// One `calls` edge to a changed function: the place of the call at the commit of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub path: String,
    pub line: usize,
    /// EXTRACTED (read from the source); false for INFERRED. An AMBIGUOUS edge is dropped.
    pub sure: bool,
}

pub struct Graph {
    text: String,
    /// The commit that the graph was built at.
    pub commit: String,
}

/// The raw string value of `key` in one flat JSON object (or in the tail of the file).
fn field<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
    let mark = format!("\"{key}\":");
    let rest = obj[obj.find(&mark)? + mark.len()..].trim_start().strip_prefix('"')?;
    rest.split('"').next()
}

/// The objects of the array `key`, each as its text. Strings are skipped, so a brace in a label does no harm.
fn objects<'a>(text: &'a str, key: &str, mut each: impl FnMut(&'a str)) {
    let Some(at) = text.find(&format!("\"{key}\":")) else { return };
    let b = text.as_bytes();
    let Some(mut i) = text[at..].find('[').map(|x| at + x + 1) else { return };
    let (mut depth, mut start, mut in_str) = (0usize, i, false);
    while i < b.len() {
        match b[i] {
            b'\\' if in_str => i += 1,
            b'"' => in_str = !in_str,
            _ if in_str => {}
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    each(&text[start..=i]);
                }
            }
            b']' if depth == 0 => return,
            _ => {}
        }
        i += 1;
    }
}

impl Graph {
    pub fn read(path: &Path) -> Result<Graph, String> {
        let text = std::fs::read_to_string(path).map_err(|_| format!("there is no graph at {}", path.display()))?;
        Graph::parse(text)
    }

    pub fn parse(text: String) -> Result<Graph, String> {
        let at = text.rfind("\"built_at_commit\"").ok_or("the graph does not name its commit")?;
        let commit = field(&text[at..], "built_at_commit").ok_or("the graph does not name its commit")?.to_string();
        Ok(Graph { text, commit })
    }

    /// The calls of each wanted function, by (path of its file, name).
    pub fn callers(&self, wanted: &HashSet<(String, String)>) -> HashMap<(String, String), Vec<Edge>> {
        let mut ids: HashMap<&str, (String, String)> = HashMap::new();
        objects(&self.text, "nodes", |o| {
            let (Some(id), Some(label), Some(file)) = (field(o, "id"), field(o, "label"), field(o, "source_file")) else { return };
            let name = label.trim_start_matches('.').trim_end_matches("()");
            let key = (file.to_string(), name.to_string());
            if wanted.contains(&key) {
                ids.insert(id, key);
            }
        });
        let mut out: HashMap<(String, String), Vec<Edge>> = HashMap::new();
        let mut each = |o| {
            if field(o, "relation") != Some("calls") {
                return;
            }
            let Some(key) = field(o, "target").and_then(|t| ids.get(t)) else { return };
            let sure = match field(o, "confidence") {
                Some("EXTRACTED") => true,
                Some("INFERRED") => false,
                _ => return,
            };
            let line = field(o, "source_location").and_then(|l| l.trim_start_matches('L').parse().ok());
            if let (Some(path), Some(line)) = (field(o, "source_file"), line) {
                out.entry(key.clone()).or_default().push(Edge { path: path.to_string(), line, sure });
            }
        };
        objects(&self.text, "links", &mut each);
        objects(&self.text, "edges", &mut each);
        out
    }
}
