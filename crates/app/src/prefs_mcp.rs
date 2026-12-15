//! The external MCP servers of `prefs.json` (#3812): which local programs
//! the person lets CamCraft start, split from `prefs.rs` along the domain
//! seam. They are the machine's, not the part's: no project file has them.
//!
//! An entry has no field for a secret, and one whose command line carries
//! an obvious credential is refused: on load and on save, by name and
//! never with its text. The guard knows the usual shapes only. A refused
//! entry that the file states stays in the file, unused: a save writes the
//! stated list back while no control of the app changes it.
//!
//! Provenance: our own design, specced from issue #3812.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mcp::external_tools::check_server_id;

/// One external MCP server. Each switch is off until the person sets it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalMcpServer {
    /// The namespace of its tools: `<id>__<tool>`.
    pub id: String,
    /// The program. It is started directly; no shell reads it.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// CamCraft may start it.
    #[serde(default)]
    pub enabled: bool,
    /// The SHA-256 (lower-case hex) the person trusted. Stored only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trusted_hash: Option<String>,
    /// Its data may go to a cloud model. Stored only.
    #[serde(default)]
    pub allow_cloud_data: bool,
    /// Its read-only tools may run without a question. Stored only.
    #[serde(default)]
    pub allow_read_only_auto: bool,
    /// The names of the variables of CamCraft's environment that the child
    /// gets in addition to the few that each child gets. Names only: the
    /// file never holds a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pass_env: Vec<String>,
}

impl ExternalMcpServer {
    /// Why this entry is not one CamCraft keeps or starts. The answer never
    /// holds text of the command line.
    pub fn check(&self) -> Result<(), String> {
        check_server_id(&self.id)?;
        if self.command.trim().is_empty() {
            return Err("the command is empty".into());
        }
        if std::iter::once(&self.command).chain(&self.args).any(|text| carries_secret(text)) {
            return Err("the command line seems to carry a secret, which prefs.json never holds".into());
        }
        let is_name = |n: &String| {
            n.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        };
        if !self.pass_env.iter().all(is_name) {
            return Err("a passEnv entry is not a variable name".into());
        }
        let is_hash = |h: &String| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !self.trusted_hash.as_ref().is_none_or(is_hash) {
            return Err("trustedHash is not 64 lower-case hex digits".into());
        }
        Ok(())
    }
}

/// Words that name a credential in an option or a variable.
const SECRET_WORDS: &[&str] =
    &["token", "apikey", "accesskey", "privatekey", "password", "passwd", "secret", "credential", "bearer", "authorization"];
/// How well-known issued keys start.
const KEY_PREFIXES: &[&str] = &["sk-", "ghp_", "gho_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "aiza", "akia"];

/// Whether a command-line text has the shape of a credential: a
/// `--token`-like option, a `NAME_KEY=` pair, a header, an issued key or a
/// URL with a user part.
fn carries_secret(text: &str) -> bool {
    text.split_whitespace().any(|raw| {
        let word = raw.trim_matches(['"', '\'']).to_ascii_lowercase();
        let name = word.split(['=', ':']).next().unwrap_or_default();
        let bare: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let names_a_value = word.starts_with('-') || word.contains('=') || word.contains(':') || word == "bearer";
        (names_a_value && SECRET_WORDS.iter().any(|w| bare.contains(w)))
            || word.split(['=', ':', ',']).any(|piece| KEY_PREFIXES.iter().any(|p| piece.starts_with(p)))
            || has_user_part(&word)
    })
}

/// `scheme://user@host`, or `user:password@host` without a scheme.
fn has_user_part(word: &str) -> bool {
    let (authority, url) = match word.split_once("://") {
        Some((_, rest)) => (rest, true),
        None => (word, false),
    };
    let authority = authority.split(['/', '\\', '?']).next().unwrap_or_default();
    authority.rsplit_once('@').is_some_and(|(user, _)| url || user.contains(':'))
}

/// The entries that pass, in order, and one note for each that does not: a
/// bad entry, or an id that an earlier entry has.
#[must_use]
pub fn accept(servers: &[ExternalMcpServer]) -> (Vec<ExternalMcpServer>, Vec<String>) {
    let (mut kept, mut notes, mut ids) = (Vec::new(), Vec::new(), BTreeSet::new());
    for (index, server) in servers.iter().enumerate() {
        match server.check() {
            // A refused id is not repeated: it can be any text.
            Err(why) if check_server_id(&server.id).is_err() => {
                notes.push(format!("external MCP server {} ignored: {why}", index + 1));
            }
            Err(why) => notes.push(format!("external MCP server '{}' ignored: {why}", server.id)),
            Ok(()) if !ids.insert(server.id.as_str()) => {
                notes.push(format!("external MCP server '{}' ignored: the id is used twice", server.id));
            }
            Ok(()) => kept.push(server.clone()),
        }
    }
    (kept, notes)
}

/// Read the list as the file has it. One bad entry never takes the others
/// or the rest of the preferences down.
pub(crate) fn from_value(value: Option<Value>, notes: &mut Vec<String>) -> Vec<ExternalMcpServer> {
    let rows = match value {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Array(rows)) => rows,
        Some(_) => {
            notes.push("externalMcpServers is not a list - ignored".into());
            return Vec::new();
        }
    };
    let mut read = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        // The serde error can quote a value of the file, so it is not shown.
        match serde_json::from_value(row) {
            Ok(server) => read.push(server),
            Err(_) => notes.push(format!("external MCP server {} ignored: not a server entry", index + 1)),
        }
    }
    let (kept, refused) = accept(&read);
    notes.extend(refused);
    kept
}

/// The list as the file gets it: `None` when it has no entry. While
/// `servers` is what `stated` (the value of the file) reads as, `stated`
/// is written back as it is, refused entries included. Else a refused entry
/// is left out and logged, and the rest is written.
pub(crate) fn to_value(servers: &[ExternalMcpServer], stated: Option<&Value>) -> Option<Value> {
    if let Some(stated) = stated
        && from_value(Some(stated.clone()), &mut Vec::new()) == servers
    {
        return Some(stated.clone());
    }
    let (kept, notes) = accept(servers);
    for note in notes {
        tracing::warn!("preferences: {note}");
    }
    if kept.is_empty() {
        return None;
    }
    serde_json::to_value(kept)
        .inspect_err(|e| tracing::warn!("preferences: external MCP servers not serialised: {e}"))
        .ok()
}
