## #2070 - User post store and preview service: public app modules; draft saves of a broken script left open

**Decided:** The user post folder code of #2074 moves from the MCP module
(`mcp/post_files.rs`) to the public app module `camcraft_app::post_store`
with no change in behaviour. The preview core moves from the MCP tool to
the public app module `camcraft_app::post_preview` (`preview`,
`PreviewRequest`, `ScriptPreview`, `ScriptError`). The MCP `preview_post`
tool is now a thin wrapper over it. A script error carries its 1-based
`line` and `column` when the engine message names them (`at line L, col C`
for a syntax error, `user.cps:L:C` for a runtime place). The MCP answer
adds `column` to each error and `warning_count` next to `warnings`.

**Left open for the maintainer:** item 3 of the issue, "allow saving
work-in-progress `.cps` drafts even when the script has compile errors".
`post_store::save` still runs the script before it writes, and refuses a
script that does not run (validate-before-write, as `machine::store` does
for a `.mch`). This PR does not loosen that rule. A draft save needs a
maintainer decision on one of these:

- a separate draft save (for example a `drafts/` subfolder, or a
  `.cps.draft` extension) that `list_posts`, `SelectPost` and
  `SetSetupPost` never offer or load, with the compile status in the
  answer;
- or saving broken scripts as `.cps` in the user folder, and relying on
  the front doors (`commands::post::validate`, `posting::post_setup`) to
  refuse them at assignment and at the post.

The second option puts files that cannot run in the folder that the post
picker lists. The first option adds a second store. The post editor of
#2071 is the first caller that needs drafts, so it is the natural place
to decide.

**Why:** mkinney's completion check names three missing parts: draft
storage, the error column and a shared entry point for app callers. Two of
them do not change any safety rule. The draft save does (a broken script
written to the user posts folder), so it waits for the maintainer.

**Dropped:** A `column` field in `camcraft_post::post::PostError`. The
column is read from the engine message text, as the line already was, so
`crates/post` does not change (open PR #6283 changes that file).

**Cost to change:** A draft save is a new function in `post_store` and an
MCP argument or tool. Its tests are new; the existing ones stay.
