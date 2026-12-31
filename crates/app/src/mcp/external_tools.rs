//! The tools of an external MCP server under CamCraft's names (#3812):
//! `<server_id>__<tool>`, so that none can shadow a built-in tool.
//! Provenance: the public MCP specification, revision 2025-06-18 (Tools);
//! the name limits are in the public Anthropic, OpenAI and Gemini tool documentation.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::tools as registry;

/// What parts a server id from a tool name.
pub const SEPARATOR: &str = "__";
/// The longest tool name that each provider takes.
const NAME_MAX: usize = 64;
/// The longest server id.
const ID_MAX: usize = 32;
/// The most characters of a tool description that reach the model (#5179):
/// the server writes it, and a long one fills the request.
const DESCRIPTION_MAX: usize = 1024;
/// The most characters of each `description` or `title` in a schema.
const SCHEMA_TEXT_MAX: usize = 256;
/// The longest schema, in bytes of JSON, after those texts are cut.
const SCHEMA_MAX: usize = 8192;

/// One external tool whose name and schema passed the checks of
/// [`from_list`]. Private fields keep it that way.
#[derive(Clone, Debug, PartialEq)]
pub struct ExternalTool {
    full_name: String,
    remote_name: String,
    description: String,
    schema: Value,
    read_only: bool,
}

impl ExternalTool {
    /// `<server_id>__<tool>`: the only name that a model sees.
    #[must_use]
    pub fn full_name(&self) -> &str {
        &self.full_name
    }

    /// The name that the server itself knows.
    #[must_use]
    pub fn remote_name(&self) -> &str {
        &self.remote_name
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    #[must_use]
    pub fn schema(&self) -> &Value {
        &self.schema
    }

    /// The server marks this tool `readOnlyHint`. Its own claim: the
    /// specification calls annotations untrusted.
    #[must_use]
    pub fn read_only(&self) -> bool {
        self.read_only
    }
}

/// A server id starts with a letter and has letters, digits and `-` only.
/// With no underscore in it, the first `__` of a full name ends the id.
pub fn check_server_id(id: &str) -> Result<(), String> {
    let legal = id.len() <= ID_MAX
        && id.starts_with(|c: char| c.is_ascii_alphabetic())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if legal {
        Ok(())
    } else {
        Err(format!("a server id is a letter, then letters, digits or '-', at most {ID_MAX} characters"))
    }
}

/// The tools of a `tools/list` answer that CamCraft can offer, and one note
/// for each that it refuses. A refused tool never hides the others.
pub fn from_list(server_id: &str, rows: &[Value]) -> Result<(Vec<ExternalTool>, Vec<String>), String> {
    check_server_id(server_id)?;
    let built_in: BTreeSet<String> =
        registry::list(false).iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect();
    let (mut tools, mut refused, mut seen) = (Vec::new(), Vec::new(), BTreeSet::new());
    for (index, row) in rows.iter().enumerate() {
        match read(server_id, row) {
            Err(why) => refused.push(format!("{server_id}: tool {} refused: {why}", index + 1)),
            Ok(tool) if built_in.contains(&tool.full_name) => {
                refused.push(format!("{}: refused: a built-in tool has this name", tool.full_name));
            }
            Ok(tool) if !seen.insert(tool.full_name.clone()) => {
                refused.push(format!("{}: refused: the server lists this name twice", tool.full_name));
            }
            Ok(tool) => tools.push(tool),
        }
    }
    Ok((tools, refused))
}

fn read(server_id: &str, row: &Value) -> Result<ExternalTool, String> {
    let name = row["name"].as_str().filter(|n| !n.is_empty()).ok_or("it has no name")?;
    let full_name = format!("{server_id}{SEPARATOR}{name}");
    let shown: String = name.chars().take(NAME_MAX).collect();
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(format!("name {shown:?} has a character other than a letter, a digit, '_' or '-'"));
    }
    if full_name.len() > NAME_MAX {
        return Err(format!("name {shown:?} with its prefix is longer than {NAME_MAX} characters"));
    }
    let schema = schema(&row["inputSchema"]).map_err(|why| format!("{shown:?}: {why}"))?;
    Ok(ExternalTool {
        full_name,
        remote_name: name.to_owned(),
        description: format!(
            "[From the external MCP server '{server_id}'; not CamCraft's text] {}",
            cut(row["description"].as_str().unwrap_or_default(), DESCRIPTION_MAX)
        ),
        schema,
        read_only: row["annotations"]["readOnlyHint"] == json!(true),
    })
}

/// At most `max` characters, each control character but a newline made a
/// space, and "…" where text was cut.
fn cut(text: &str, max: usize) -> String {
    let clean = |c: char| if c.is_control() && c != '\n' { ' ' } else { c };
    let mut out: String = text.chars().take(max).map(clean).collect();
    if text.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// Each `description` and `title` text of a schema, at any depth, cut.
fn cut_texts(at: &mut Value) {
    match at {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                match value {
                    Value::String(text) if key == "description" || key == "title" => *text = cut(text, SCHEMA_TEXT_MAX),
                    _ => cut_texts(value),
                }
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(cut_texts),
        _ => {}
    }
}

/// A schema that each provider takes. One refused schema fails a whole chat
/// request, so a tool that would do that is not offered.
fn schema(raw: &Value) -> Result<Value, String> {
    let mut out: Map<String, Value> = raw.as_object().cloned().ok_or("inputSchema is not an object")?;
    if out.get("type") != Some(&json!("object")) {
        return Err("inputSchema.type is not \"object\"".into());
    }
    for key in ["anyOf", "oneOf", "allOf", "not", "enum"] {
        if out.contains_key(key) {
            return Err(format!("inputSchema has '{key}' at its top level"));
        }
    }
    if !out.entry("properties").or_insert_with(|| json!({})).is_object() {
        return Err("inputSchema.properties is not an object".into());
    }
    check_refs(raw, raw)?;
    let mut out = Value::Object(out);
    cut_texts(&mut out);
    if out.to_string().len() > SCHEMA_MAX {
        return Err(format!("inputSchema is longer than {SCHEMA_MAX} bytes"));
    }
    Ok(out)
}

/// Each `$ref` points into the schema itself. Nothing is ever fetched.
fn check_refs(root: &Value, at: &Value) -> Result<(), String> {
    match at {
        Value::Object(map) => {
            if let Some(target) = map.get("$ref").and_then(Value::as_str) {
                let found = target == "#" || target.strip_prefix('#').is_some_and(|p| p.starts_with('/') && root.pointer(p).is_some());
                if !found {
                    return Err("inputSchema has a $ref that is not in the schema".into());
                }
            }
            map.values().try_for_each(|v| check_refs(root, v))
        }
        Value::Array(rows) => rows.iter().try_for_each(|v| check_refs(root, v)),
        _ => Ok(()),
    }
}
