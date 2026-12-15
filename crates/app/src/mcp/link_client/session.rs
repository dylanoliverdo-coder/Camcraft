//! One open UI link session (#3850): the CLI keeps the window's link for
//! as many `tools/call` lines as a job sends, so no other client takes
//! the window between two of them. `--ui call` sends one line on it;
//! `--ui script` sends each verb of a job on it.
//!
//! Provenance: our own std code over our own link (link.rs); the framing
//! is the MCP stdio transport (modelcontextprotocol.io, revision
//! 2025-06-18). Clean-room, public sources only.

use std::io::{BufReader, Write};
use std::path::Path;

use serde_json::{json, Value};

use super::{connect, describe, read_answer_line, LinkError, ReadLineError, Select, MAX_ANSWER_LINE};
use crate::mcp::link::Entry;
use crate::mcp::wire::Stream;

/// An open session with one window.
pub struct Session {
    entry: Entry,
    writer: Stream,
    reader: BufReader<Stream>,
    next_id: u64,
}

impl Session {
    /// Find the selected window and open a session with its token.
    ///
    /// # Errors
    /// See [`connect`]: no window is [`LinkError::NoWindow`].
    pub fn open(dir: &Path, select: &Select) -> Result<Self, LinkError> {
        let (entry, stream) = connect(dir, select)?;
        let writer = stream.try_clone().map_err(|e| lost(&entry, &e))?;
        Ok(Self { entry, writer, reader: BufReader::new(stream), next_id: 1 })
    }

    /// Send one `tools/call` and return its MCP result (`content`,
    /// `structuredContent`, `isError`).
    ///
    /// # Errors
    /// The session broke before the answer came, or the window refused
    /// the line itself.
    pub fn call(&mut self, tool: &str, args: &Value) -> Result<Value, LinkError> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        writeln!(self.writer, "{line}").and_then(|()| self.writer.flush()).map_err(|e| lost(&self.entry, &e))?;
        loop {
            let text = match read_answer_line(&mut self.reader, MAX_ANSWER_LINE) {
                Ok(t) => t,
                Err(ReadLineError::Eof) => {
                    return Err(LinkError::Failed(format!(
                        "the window {} closed the link before it answered",
                        describe(&self.entry)
                    )));
                }
                Err(ReadLineError::TooLong { limit, .. }) => {
                    return Err(LinkError::Failed(format!(
                        "the window {} sent an answer line exceeding the limit of {limit} bytes",
                        describe(&self.entry)
                    )));
                }
                Err(ReadLineError::Io(e)) => {
                    return Err(LinkError::Failed(format!("the link to {} broke: {e}", describe(&self.entry))));
                }
            };
            let Ok(msg) = serde_json::from_str::<Value>(text.trim()) else { continue };
            // A notification (an idle note) has no id; only our answer counts.
            if msg.get("id") != Some(&json!(id)) {
                continue;
            }
            if let Some(result) = msg.get("result") {
                return Ok(result.clone());
            }
            let why = msg["error"]["message"].as_str().unwrap_or("an unreadable answer");
            return Err(LinkError::Failed(format!("the window refused the call: {why}")));
        }
    }
}

fn lost(entry: &Entry, e: &std::io::Error) -> LinkError {
    LinkError::Failed(format!("the link to {} broke: {e}", describe(entry)))
}
