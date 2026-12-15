## #3850 - `camcraft-cli --ui script <job.js>`: a job script on a running window

The issue asks that `--ui script <job.js>` runs each script verb on the
selected window, on its History, and exits 3 with no window. Each answer
below was taken unattended, as the recommended option.

**1. Where the script runs.** In the CLI process, in the same boa host as
`camcraft-cli script`. Only the verbs travel: each `cam` verb that reads or
changes the document is sent over the window's UI link as the MCP tool that
is its twin (`cam.save` is `save_project`, `cam.import` is `import_model`,
`cam.generate` is `generate`, `cam.post` is `post`, `cam.call(tool, args)`
is that tool).
- This follows `docs/decisions/3751-cli-ui-link.md` point 3: the session
  speaks the MCP JSON-RPC of `camcraft-cli mcp`, answered by
  `answer_live_with` on the window's History behind the same live gate, and
  "there is no second command set". Point 3 also named the way: "the script
  host sends each verb over the link". This change does that.
- Dropped: a new window tool that runs a script verb by name. The live gate
  decides approval by tool name and by `path`/`output` arguments, so a
  wrapper would hide a `post`, a file write or `open_project` from it, and it
  would be a second command set. With the twins, the window's gate stays the
  one authority: a post or a file write still needs the user's approval in
  the window, and `open_project` stays refused.

**2. One session per run.** The link is opened before the job is read or
run, and stays open until the job ends.
- With no window the lane exits 3 and nothing runs (no headless fallback);
  several windows without `--window` exit 2; a busy window exits 4.
- Dropped: one connection per verb. Another client could take the window
  between two verbs of one job.
- Cost: while a job runs, another `--ui` client gets "busy" (exit 4).

**3. Undo.** Each verb that changes the document is its own step on the
window's History, as the issue asks. One Ctrl+Z undoes the job's last verb,
not the whole job.

**4. Verbs with no window form are refused by name.** A refusal is a script
`Error` and an `errors` line, as in a headless run, so the job exits 1.
- `cam.load`: the window refuses `open_project` (it would replace the user's
  document without the unsaved-changes prompt). The text says to open the
  file in the window.
- `cam.operations`, `cam.report`: no tool answers in their shape. The text
  points to `cam.call("get_job")` and `cam.verify()`.
- `cam.post` with `program` or `options`: the post tool has no such argument.
- `cam.verify` / `cam.check` with more than one name: the tool checks one
  operation or all.
- `cam.log` and `cam.result` stay local: they touch only the run's console
  and its parked value.
- An answer is the window tool's answer (for example `cam.post` returns the
  post tool's files); `cam.generate` returns the joined `generated` lists,
  the shape it returns headless.

**5. Out of scope.** `process --ui` (also named in 3751 point 3) is not part
of this issue.

**Cost to change later.** The verb map is one table in
`crates/app/src/script/window.rs`. A verb that gains a twin tool is one arm
there.
