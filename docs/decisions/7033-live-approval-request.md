## #7033 - A gated live call opens an approval request in the window

**Decided.** A gated call (file write, post, machine or limit edit, file
path) from `camcraft-cli --ui` or the MCP port is no longer only refused.
The window holds one request (`LiveApproval`, app crate) and shows a kit
`Confirm` with the tool, each path argument made absolute, the document
and the other arguments, with Approve and Refuse. The caller gets
`approval pending ... send this same call again`. After Approve, the next
identical call runs once. A refusal is told to the caller one time.

Fix round of the pre-review:

- One request at a time. While a request waits, each other gated call is
  refused with `another approval request ... waits`; it never replaces the
  request on screen. A click counts only for the request that the window
  drew in an earlier frame (a serial per request).
- A notification (no `id`) or a malformed call opens no request. The
  server answers or drops it, and it runs nothing.
- The window drops a request that is older than 5 minutes, or of another
  document, each frame before it draws it. `approve` checks the age and
  the document again.
- File > New and File > Open (any document replacement) drop each request,
  grant and refusal, also between two unsaved documents.
- The approval prompt sits in the prompt order where the shell draws it
  (over the other confirms, under the unsaved-changes prompt). Escape and
  the buttons act on the prompt that is on top.
- When the unsaved-changes prompt covers the approval prompt, no request
  opens. The caller gets `approval unavailable ... no approval request is
  pending` and the window's own action (File > Save As for a save). When
  the window draws no frame at all, it answers no call, so the caller's
  own time limit applies.
- Paths: each `path`, `output`, `file`, `directory`, `library` and `.cps`
  `post` argument gets its own line, never cut. A relative path is shown
  absolute against the window's working folder; an existing folder is
  resolved by the system (links, `..`). A relative path is refused by name
  when the working folder is unknown. `save_post_script` shows the file in
  the user posts folder. A post also states the folder and the name
  pattern of the files that it can write per operation or per mount. A
  script `source` is shown by its size. Only the other arguments are cut.

**Why.** The CLI call is one request and one answer; holding it open
until a click would block the window's frame and the CLI's 5-minute idle
window. A repeat of the same call is a simple check that binds the tool,
the arguments, the document and one use. The caller has no door to the
click: only the window's button calls `approve`. A refusal of the second
call is simpler and safer than a queue: the window never holds calls
that the operator did not see, and the caller already repeats calls.

**Dropped.** (1) Holding the call open until the click: it blocks the
caller and needs a timer thread. (2) Auto-approve for save paths: the
gate stays. (3) One approval for a tool name: the path is the risk, so
the arguments are bound. (4) A new `CommandKind`: the answer is not a
document change; it only lets one call run, and that call is an
ordinary undoable command. (5) A queue of requests: refused above. (6)
Binding the grant to one client: any local client that sends the
identical call does the same write, so the grant is not bound to a client.
(7) A list of each post file by name: the names depend on the operations
at post time, so the request states the folder and the pattern.

**Cost to change.** Small: the state machine and its text are two files
with their tests.
