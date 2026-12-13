//! The read-only post preview service (#2070): run a post script on a
//! built-in sample, or on the document's stream through the same gate as
//! the single-file post, and return the program text, the counted
//! warnings, the swallowed records and the script's errors at their
//! 1-based line and column. A preview writes no file. The MCP
//! `preview_post` tool (#2074) and every other app caller share it.
//!
//! Provenance: our own service over this repo's post gate
//! (`posting::program_context`), the post engine
//! (`camcraft_post::post::engine`) and its preview samples
//! (`camcraft_post::post::preview`); the error places are read from the
//! script engine's own message text.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;
use serde_json::Value;

use crate::post::options::OptionValue;
use crate::post::preview::{PreviewSample, DEFAULT_VMC_JSON};
use crate::post::{cnc, engine};
use crate::schema::PostRef;
use crate::{posting, setup};

/// What to preview.
#[derive(Clone, Default)]
pub struct PreviewRequest<'a> {
    /// The script text.
    pub cps: &'a str,
    /// The script's own `.cps` file, when it was read from one: a
    /// document preview reads that file's stored options and names it in
    /// the gate, as the post does.
    pub path: Option<&'a str>,
    /// A built-in sample stream; `None` = the document's operations.
    pub sample: Option<&'a PreviewSample>,
    /// The machine JSON of a sample; `None` = the default VMC. A document
    /// preview refuses one: the gate judges the machine of the mount.
    pub machine: Option<Value>,
    /// Values for options that the script declares (`declaredOptions`).
    pub options: Option<&'a BTreeMap<String, OptionValue>>,
}

/// One error of the script, at its 1-based place in the script when the
/// engine names one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub message: String,
    pub line: Option<u64>,
    pub column: Option<u64>,
}

impl ScriptError {
    /// The error of an engine message, with the place that it names.
    pub fn from_message(message: String) -> Self {
        let (line, column) = error_location(&message);
        Self { message, line, column }
    }
}

/// What a preview that ran gives back. `program` is `None` when the
/// script failed, and when a document preview has engine warnings (the
/// post writes no program then either); `errors` says why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptPreview {
    pub program: Option<String>,
    /// `WARN` records and `message()` calls, in file order (the count is
    /// the post gate's warning count).
    pub warnings: Vec<String>,
    /// Records the script swallowed by returning false from `onCommand`.
    pub swallowed: usize,
    pub errors: Vec<ScriptError>,
}

impl ScriptPreview {
    /// The program ran and gave a program.
    pub fn ok(&self) -> bool {
        self.program.is_some() && self.errors.is_empty()
    }

    fn failed(message: String) -> Self {
        Self { errors: vec![ScriptError::from_message(message)], ..Self::default() }
    }
}

/// The 1-based line and column of the script that an engine message
/// names, when it names them: `user.cps:3:5` (a runtime place), or
/// `line 3, col 5` (a syntax error). The column is `None` when the
/// message names a line only.
pub fn error_location(msg: &str) -> (Option<u64>, Option<u64>) {
    if let Some(i) = msg.find("user.cps:") {
        return place(&msg[i + "user.cps:".len()..], ":");
    }
    // "line" as its own word: "outline 4" or "spline 3" names no line.
    msg.match_indices("line ")
        .find(|(i, _)| msg[..*i].chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
        .map_or((None, None), |(i, _)| place(&msg[i + "line ".len()..], ", col "))
}

/// The number that `text` starts with, then the number after `sep`
/// right behind it (no line, no column).
fn place(text: &str, sep: &str) -> (Option<u64>, Option<u64>) {
    let (line, rest) = number(text);
    let column = line.and(rest.strip_prefix(sep)).and_then(|r| number(r).0);
    (line, column)
}

/// The leading decimal number of `text`, and the text behind it.
fn number(text: &str) -> (Option<u64>, &str) {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    (text[..end].parse().ok(), &text[end..])
}

/// Run `req.cps` without writing a file. A sample runs on its machine; the
/// document stream passes the gate of the single-file post with this
/// script and reads the records, the machine and the setup that the post
/// reads, so a program that the post blocks is refused here by the same
/// text (`Err`). A script that does not run is an `Ok` with its errors.
pub fn preview(world: &World, req: PreviewRequest<'_>) -> Result<ScriptPreview, String> {
    let file = req.path.map(|p| PostRef::File(p.to_owned()));
    let document = req.sample.is_none();
    let (stream, id, post, mch, setup, setups, not_judged) = match req.sample {
        Some(s) => {
            let mch = match req.machine {
                Some(m) => m,
                None => serde_json::from_str(DEFAULT_VMC_JSON).map_err(|e| format!("machine file: {e}"))?,
            };
            (
                s.stream().map_err(|e| format!("sample {}: {e}", s.name))?,
                Default::default(),
                None,
                mch,
                setup::active(world),
                Vec::new(),
                None,
            )
        }
        None => {
            // The post takes no machine, so a document preview takes none
            // either: a named machine would give a program the gate did not judge.
            if req.machine.is_some() {
                return Err("\"machine\" applies to a sample only; the document uses the machine of its mount".into());
            }
            let context = posting::program_context(world, req.cps, req.path)?;
            let stream = cnc::serialize(&context.records);
            let setups = crate::setup_mount::program_mounts(world, file.is_none())
                .into_iter()
                .next()
                .map(|m| m.setups)
                .unwrap_or_else(|| vec![context.setup.clone().unwrap_or_default()]);
            let id = posting::document_program_id_for_setups(world, 1, &setups)?;
            (stream, id, file.as_ref(), context.machine, context.setup, setups, context.not_judged)
        }
    };
    let opts = match posting::program_options_for_script(world, req.cps, post, setup.as_deref(), req.options) {
        Ok(o) => o,
        Err(why) => return Ok(ScriptPreview::failed(why)),
    };
    Ok(match engine::run_program_with(req.cps, &mch, &stream, &opts, &id) {
        // The post writes no program with engine warnings; neither does a
        // document preview. A sample keeps its program for the author.
        Ok(out) if document && !out.warnings.is_empty() => ScriptPreview {
            errors: vec![ScriptError {
                message: format!("post blocked - {}", crate::post_refusal_groups::warning_list(&out.warnings)),
                line: None,
                column: None,
            }],
            warnings: out.warnings,
            swallowed: out.swallowed,
            program: None,
        },
        Ok(mut out) => {
            out.warnings.extend(posting::bake_yaw_warnings_for_setups(
                world,
                &setups,
                post,
                Some(req.cps),
            ));
            out.warnings.extend(not_judged);
            ScriptPreview { program: Some(out.program), warnings: out.warnings, swallowed: out.swallowed, errors: Vec::new() }
        }
        Err(e) => ScriptPreview::failed(e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::error_location;

    #[test]
    fn an_error_place_is_read_from_the_engine_message() {
        assert_eq!(error_location("SyntaxError: expected token ')', got ';' in arguments at line 3, col 16"), (Some(3), Some(16)));
        assert_eq!(error_location("ReferenceError: x is not defined (user.cps:4:9)"), (Some(4), Some(9)));
        assert_eq!(error_location("thrown at user.cps:7"), (Some(7), None));
        assert_eq!(error_location("abrupt end at line 2"), (Some(2), None));
        assert_eq!(error_location("the outline 4 is open"), (None, None));
        assert_eq!(error_location("no place here"), (None, None));
        // The cases of the MCP tool's former line reader (#2074).
        assert_eq!(error_location("SyntaxError: bad token at user.cps:3:5"), (Some(3), Some(5)));
        assert_eq!(error_location("post script: unexpected token at line 12, col 1"), (Some(12), Some(1)));
        assert_eq!(error_location("post script: onOpen threw"), (None, None));
        assert_eq!(error_location("bad outline 4 at line 7"), (Some(7), None));
        assert_eq!(error_location("spline 3 has no knots"), (None, None));
    }
}
