## #3484 - Setups: a command and an MCP tool to change the setup order

**What was decided.** `ReorderSetup::new(world, name, index)` (0-based
index) moves a setup; the MCP tool `reorder_setup { name, position }`
takes a 1-based position (1 posts first), like `set_work_offset`'s
1-based index. Both are stated in the command's doc comment and the
tool's schema.

- **Order values.** The new list's i-th setup takes the i-th smallest
  stored `order`, so only the moved setup and the setups between the two
  places change. When a setup has no stored order (a file from before
  #3447) or two stored values tie, every setup is numbered 0..n-1: `None`
  sorts first and a tie sorts by name, so no partial write could state the
  new order. Undo writes the exact old values back, `None` included.
- **Datum.** No setup may end before the setup its `datum_from` names.
  The check walks every setup of the new order, so moving a source down
  past its dependent is refused like moving the dependent up. A legacy
  file whose order already breaks a datum pair (name order put a setup
  before its datum source) is not held against a move: only a pair the
  move itself turns round is refused, so the move that repairs it is
  allowed.
- **Carried stock.** Stricter than the issue's words: every setup must
  carry stock from the same setup after the move as before (or from none,
  as before), judged with `setup_stock::between` against the new
  predecessor. A move that would hand a from-previous setup a different
  source, or make a setup start or stop carrying stock through the
  implicit rule, is refused by name.
- **Implicit first setup.** A move that changes which setup is first is
  refused while any operation, program entry, pattern folder, DXF profile
  or fixture names no setup (it belongs to "the first setup" and would
  re-home to another stock and WCS). The text names it and says to give
  it a setup by name first.
- **Active setup.** When the first setup changes and no active setup is
  stored (the app then falls back to the first setup), the old first
  setup is stored as the active one, and undo clears it again. The
  context the user works in (mounted machine, WCS, where edits go) does
  not move with a reorder. Posting does not read the active setup.
- **Placement.** The command lives in `commands/operation/setup_order.rs`
  next to `ReorderOperation`, reached as
  `commands::operation::ReorderSetup`; the tool is in
  `mcp/order_tools.rs` next to `reorder_operation`. `commands/mod.rs`,
  `commands/setup.rs`, `mcp/tools.rs`, `mcp/mod.rs` and
  `mcp/setup_tools.rs` are over 400 lines and do not grow.

**Why.** The output must be correct or refused (Prime Directive): a
silent change of the stock a setup starts from, or of the setup that
operations without a named setup machine in, changes the simulation and
the gouge check behind the user's back.

**Dropped.** Refusing only the moved setup's own sources (misses a source
moved past its dependent). Renumbering every setup on every move (the
issue asks that only the range between the two places changes). Letting
the active setup follow the new first setup (the user's context would
jump). Checking `relative_to`: it reads another setup's alignment, not
its output, so order does not matter to it.

**Not done.** The issue asks for a row in the `camcraft-mcp` skill
(`.claude/skills/camcraft-mcp/SKILL.md` and its `.agents/` mirror). Those
are process files this change may not edit; the row is a follow-up. The
tool is in `tools/list`, `docs/agents/mcp-tools.md` and the MCP guide.

**Cost to change later.** Low. The command only writes `SetupDef::order`
and the stored active setup; a looser refusal is a change of the checks
in `setup_order.rs` alone.
