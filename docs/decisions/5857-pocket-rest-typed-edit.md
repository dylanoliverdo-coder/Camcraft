## #5857 - The 2D Pocket's rest group is a typed edit

**Decided.** The rest machining group of the 2D Pocket is edited as typed
fields (`operation::rest_op::edit`), not as a JSON merge patch over the
project encoding. The MCP params patch reads its `rest` key by name
(`mcp::edit::rest_patch`); every other key of the patch, and every other
kind, keeps the merge patch. The rules:

- an omitted key keeps its value;
- a stated value sets it, a default included (`source: entered_tool`);
- `null` on a key resets it to its default; `"rest": null` turns the
  group off;
- a group that is off starts from the defaults when any key (or `{}`) is
  given: the entered tool, a previous tool twice this operation's tool
  diameter (at least 1 mm, 12 mm when no tool is known), and zeros. These
  are the page's switch defaults (#1815), moved from the UI to the app;
- a key or a `source` word the group does not take, a value of the wrong
  type, or a `rest` that is neither an object nor null is refused by name.

One table (`edit::FIELDS`) names the keys and their defaults. The parser
reads exactly those keys, and `list_operation_types` adds `defaults` and
an `edit` rule to the Pocket's `rest` row from it. The page's switch
applies the same `RestEdit` (`arm` / `Off`); both clients commit through
`EditOperationParams`, whose door still checks the values. Public JSON
names and the compact project encoding are unchanged.

**Why.** The project writer skips defaults, so a merge patch checked
against the written keys could not tell a stated default from an unknown
key (#5642 restored one field by hand). Clearing a key used to give the
file's absent value (0 mm for the previous tool), which the door refuses
on the entered tool: a listed default could not be reset to. A typed edit
states the outcome for each case without reading the encoding.

**Changed behaviour.** `"rest": {}` or a partial group on a Pocket with
rest off now starts from the page's defaults instead of zeros (a 0 mm
previous tool was refused). `"previous_tool_diameter": null` resets to
the seed instead of 0. Previously accepted edits give the same result.

**Dropped.** Converting the 2D Adaptive's rest group (same type) or other
groups: this is the pilot (#5857 scope). The #5642 repair stays for the
2D Adaptive only. A serde `deny_unknown_fields` on `RestDto` was dropped:
it would refuse old files with stray keys on load and still not say what
an omitted or cleared key does.

**Cost to change later.** Another group follows the same shape: a field
table, a `Field<T>` struct, a parser beside `rest_patch`, and one
`annotate` line in `op_types`.
