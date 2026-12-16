## #6889 - Feeds and speeds maths move to the app; the stated machine limits judge the UI

**What was decided:**

- The UI's feeds-and-speeds formulas now delegate to the app's pure
  formulas: `camcraft_app::tool_cutting` re-exports `camcraft_tools::cutting`
  (its `rpm_for` and `feed_for`), and `camcraft_app::tool_cutting_inverse`
  re-exports the new sibling module `camcraft_tools::cutting_inverse`
  (`surface_speed` and `feed_per_tooth`, the inverses of the first two).
  The inverses live in their own module because `cutting.rs` is at the
  400-line limit (review of PR #7001). `recipes_speeds`,
  `recipes_fill`, `spindle_row` and `recipes_held` delegate their formula
  bodies; each keeps its own refusal checks and unit handling.
- The `Limits` struct moves from `recipes_held` to a new app module
  `cutting_limits`, with one mapping: `Limits::of(Option<&Machine>)` reads
  the machine's stated spindle maximum and feed ceiling and nothing else.
  The held-edit functions (`held_edit`, `held_base`, `flutes_after`,
  `held_flutes`) take `lim: Limits` from the caller instead of building
  `Limits::default()` inside.
- The UI's held edits and the Recipes tab's Suggest read the machine
  through `camcraft_app::cutting_limits::judged_machine` (moved from
  `cutting.rs`, made public) and `Limits::judged`: the mounted machine,
  or - with none mounted - the default machine file (#6000). The world
  read lives beside the mapping, so `cutting_limits` is the app's one
  reader of "which machine, which limits". The MCP suggestion (`compute`
  in `cutting.rs` and in `cutting_turn.rs`) now reads its spindle
  maximum and feed ceiling through `Limits::of` too, so both readers
  use the one mapping. The stated limits now apply at every UI reader,
  and the window's suggestion clamps exactly where the MCP suggestion
  clamps.
- Two new tests pin it: `mcp_parity.rs` (under the
  `tool_library_recipe_speeds` tests, so the 5000-line `tests.rs` does
  not grow) drives the window's Suggest and
  the MCP `suggest_cutting_data` in-process and asserts one number set;
  `a_base_rpm_over_the_stated_machine_maximum_is_refused_and_put_back`
  asserts an edit over the stated maximum is refused by name and put back
  (with `Limits::default()` it was accepted, so the test is red on main).

**Why:**

- Issue #6889 (WP11C of #6875) asks for three things: the UI calls app
  functions for each feed, speed and limit; the stated machine limits
  apply, not `Limits::default()`; and tests compare UI and MCP results.
- The UI formulas were re-implementations of the `camcraft_tools::cutting`
  relations; one home keeps them from drifting. The hold path checked
  every value against `Limits::default()` - three `None` limits, a check
  that could never refuse - while the suggestion beside it clamped to the
  machine. The same numbers must come from the same place.

**Considered and dropped:**

- `spindle_row.rs`'s machine read (`machine::of` for the row's help
  text) stays as it is: the audit's range is the formulas and the hold
  path, and that read states the mounted machine for display only.
- The dead `Accessory::Block { 76.2, 50.8, 25.4 }` fallback in
  `state_accessory.rs` stays: removing it needs `AccessoryDraft.params`
  turned into an `Option`, or zero dimensions fabricated in its place -
  and a fabricated dimension is the silent wrong answer the Prime
  Directive forbids. A follow-up issue carries it.
- `DEFAULT_ABOVE` (`state_accessory.rs`) and the `StockUi` `fit_margin`
  (`state.rs`): no app-side source exists for either; moving the literals
  would invent API. They stay, recorded here.
- The MCP `add_tool {definition}` path for the comparison test: the
  definition goes through `ToolDto`, and the round trip of an app `Tool`
  is not guaranteed. Both sides use the catalog path instead - the same
  tool as the catalog states it.

**Cost to change:**

- The re-export is additive; the formula functions can move or rename
  inside the app without touching a formula.
- `Limits::of` is the one machine-to-limits mapping; a stated limit a
  future machine file carries (a chip load, say) changes that function
  and its test.
- The pinning test reads the judged machine at run time; a new default
  machine file moves the limit and the test follows - it pins no number.