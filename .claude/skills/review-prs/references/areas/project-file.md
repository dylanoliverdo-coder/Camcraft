# Project file, saved paths and undo
**Paths:** `crates/app/src/project/**`, `crates/app/src/operation/stamp*.rs`, `crates/app/src/path_sig.rs`, `crates/app/src/commands/**`,
`crates/app/src/schema*.rs`, `crates/app/src/document_copy.rs`, `crates/app/src/document_copy/**`, `crates/app/tests/project_*.rs`,
`crates/app/tests/project_roundtrip/**`, `crates/app/tests/commands_undo/**`
**Overlap:** the `stamp*.rs` glob wins against the 2D card: a stamp decides if a saved path can still post.
**Promise:** save, load, save gives the same bytes. An older file opens with the same meaning, or a note says what changed. Undo gives the old document back.
**Flow:** world -> `project::save` (DTO structs, atomic write) -> `.cc` file -> `project::open_noted` (checks, migration, world) -> `operation::status_of`
compares the saved stamp with the inputs now -> only a current path can post. The background post copies the document through the same DTOs.
**Who reads its result:** all areas. A field with no DTO is lost at a save. A new component also needs a row in `document_copy::census`.
**Came back more than once:**
- The generator or a law changed, and a saved path stayed current: #2152, #3704; reviews found it in PRs #8162, #8494, #8657, #8840.
  Ask: which saved operations have the old path? Does the salt cover each of them, and only them?
- A path was stale after save and open, with no edit: #169, #1351, #1560, #5787. Ask: is each float the same, bit for bit, after a load?
- A saved project did not open again: #4691, #8984; PR #5213. Ask: does a new check refuse a file that an older version could write?
- An older file kept a wrong place, or posted at old places, with no message: #8878, #8879, #9447. Ask: what does the user see when the old file opens?
- A save destroyed work on the disk: #3509 (write in place), #3608 (another program changed the file). Ask: is the old file whole after each failure?
- Undo brought back the wrong stock or a false status: #7475, #7462, #8629. Ask: does the test do undo and redo, and then read the status?
- A test pinned the project version, and `main` went red or the PR was stopped: #344, PR #6792. Ask: did another PR take this version number?
**For a new field, ask:** what does an older file mean with no value? Does a test save and load the field? If the path reads it, is it in the stamp?
If an older version drops the field, does it post a wrong path without a word? Then see the conditional steps, for example `deep_peck_version.rs`.
**Laws:** `project_roundtrip`, `float_roundtrip`, `load_keeps_world`, `save_overwrite_guard`, `stock_stamp`, `stale_rapid_law`, `commands_undo`, `batch_undo`,
`document_copy`. `GENERATOR_OUTPUT_VERSION` in `operation/stamp.rs`. **Everything Is a Command** in `docs/process/code.md`.
