# 6300 slice A: failed actions show a state word; the reason is an Issues row

Issue: #6300 (slice A of the UI audit #6292). Taken unattended.

## Chosen

- One shared store, `State::issues_view.reasons` (`StatusReasons`): one reason
  for each area (Open, Save, Export, Drop, Panel setup, Ribbon, MCP server,
  CLI link, Browser, Delete, STEP import, Deviate, Post warning). The map is
  bounded by the area names.
- `State::fail(area, word, reason)` writes the status line as
  "<word> - see Issues", logs the reason and stores it. The status toast
  reads " - see Issues" as a refusal (error dot), except a post warning.
- Each stored reason is one Issues row (`Failed`; a post warning is `Review`)
  with the fix "Dismiss". A row goes when the same area works again, when the
  user dismisses it, and when a new or opened document replaces the old one.
- The import refusal already had a row (#5955); only its status line changed.

- A row goes at the next attempt or success of its own area (Open, Drop,
  Delete, Deviate, STEP import, Machine file, Post file, Panel setup,
  Panel layout, Ribbon, Browser, Save, Export, Post warning). A new or opened
  document clears only the document areas (Open, Save, Export, Drop, Delete,
  Deviate, Post warning, STEP import); the window and user areas (MCP server,
  CLI link, panel setup and layout, ribbon, browser, machine and post files)
  stay until Dismiss or their own success. MCP server and CLI link start once,
  so only Dismiss clears them.
- One reason for each area: a later failure of the same area replaces the
  earlier one. Dismiss is a deliberate exception to "an issue goes only when
  its cause is fixed": these rows are reports of one failed action.

## Dropped

- A separate field for each area: more State fields in a file over 400 lines.
- Row fixes that open pages: the cause of these failures is a file or a
  folder, not a page; Dismiss is the one honest fix.
- The two help sentences of the operation pages (start/exit chamfer note and
  the Boundary line): they are page lines (group B), not status-line writes.
  They stay for the group B slice.

## Not in this slice

Drop refusals are in. Browser-only static refusals (`state_browser.rs`
`refused_in_browser`, `in_browser`), the ribbon search and gate hints, the
viewport toolbar disabled-reason hint, cancels and the STEP unit question are
not failures that carry a reason, or are hover hints: left as they are.
