## #6303 - the Issues-card row of a failed preferences save

**What was decided.** A failed preferences write stands as one failed row in
the Issues card. The reason lives in one new `State` field,
`prefs_save_failure`, that both write paths set: `persist_prefs` (the pick
path) and the held write of the Settings window (`write_held_prefs`). The
next write that lands clears it. A new row source
(`crates/ui/src/egui_app/issues_card/prefs_reasons.rs`, after the
`machine_reasons.rs` pattern of #6300) reads the field in `collect`. The row
has a new fix, `Fix::OpenSettings`, whose button opens the Settings window
(`settings_window::open`, the existing entry): there a pick or Apply retries
the write. The log-line pin of the issue's "Done means" lives in
`crates/app/tests/logging.rs`, alone in its binary. The effort label moved
`effort:low` to `effort:medium`, with the reason in an issue comment.

**Why.** The #5955 `import_failure` field and the #6300 `save_error` rows
are the known pattern: a failure stands in one `State` field until it lands,
and `collect` turns it into one row. The doc comment of `write_held_prefs`
and the test header of `settings_window/failures.rs` already promised that a
refused held write is "named in the Issues card"; feeding the same field
from that path makes the promise true and keeps one row for one failed file.
The log line is emitted in `camcraft_app::prefs::save`; tracing caches a
callsite's interest per process (#2595), so its pin lives in a test binary
no other test writes preferences in. The work is one crate with a known
pattern: `effort:medium` by the effort table. The claim continued under the
ORDER of the maintainer session (2026-12-13: work #6303 to a draft PR)
instead of the escalate-and-release path; the record is here and in the
issue comment.

**Considered and dropped.**

- Reusing `Fix::ChooseMachine` (the machine-editor write-failure precedent):
  it opens the Machine page, which fixes nothing of a preferences write.
- A typed `PrefsFailure` struct like `ImportFailure`: the failure holds one
  string; a struct adds a type and a module for no field.
- A "show details" notice like the import failure: the issue asks for the
  status line (done in #6308) and the card row; a third surface adds
  nothing.
- Clearing the field on a document switch: the preferences are the person's,
  not the document's; the row lives until a write lands.
- Naming the refused view-file write in the card too: #6308 left the view
  twin out of scope, and the issue names the preferences file. The doc
  comment now says which refusal is named where.

**What it would cost to change later.** Two tests pin the field name, the
row cause text and the fix; a rename touches `state.rs`, `state_prefs.rs`,
`state_settings.rs`, `prefs_reasons.rs`, `rows.rs`, `issues_card.rs` and
the two tests. Dropping the held path returns its documentation to the
claim it makes today.