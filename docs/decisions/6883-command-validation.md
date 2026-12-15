## #6883 - MCP-only checks move into the command constructors

**Decided.**

- The params patch (JSON merge patch, typed round trip, the unknown-key
  refusal, the 2D Pocket `rest` group, the Contour links fields) and the
  unread-stepover law (#5619) moved from `crates/app/src/mcp/` into
  `crates/app/src/commands/operation/params_patch/`. Two new doors build
  from a patch: `CreateOperation::with_params_patch` and
  `EditOperationParams::with_params_patch`. MCP `add_operation` and
  `edit_operation` call them and keep only argument parsing and the
  wrapped-kind suggestion (#5802), which names an MCP call.
- The unchanged-origin refusal is in `SetWcsOrigin::moved_for_setup`. MCP
  `place_setup_origin` and the UI's Place origin both build it, so the UI
  now refuses a second Place that changes nothing ("origin not placed:
  setup '...' already holds that origin") in place of an empty undo step.
- The finite-margin check already lived in the fit's door
  (`stock_fit::check_kind`); MCP drops its `is_finite` copy and keeps the
  number parse. A JSON number is never NaN or infinite, so no MCP reading
  changes.
- Refusals keep their text: a patch refusal is `CommandError::Needs`,
  shown with no "invalid parameters:" prefix.
- `nested_keys` moved with the patch; MCP's schema check (`unlisted`) and
  the tool edit reach it through a `use` in `mcp/mod.rs`.

**Why.** The issue's "Done means": each check is in an app constructor, the
MCP tool gives the same refusal through it, no front end has its own copy.

**Dropped.** Putting the origin check into `SetWcsOrigin::for_setup`: its
other callers (the sheet job, the setup tools) never refused an unchanged
placement, and a refusal there would change those paths. A new `CommandError`
variant: `Needs` already prints the text as is, and `commands/mod.rs` is
over 400 lines.

**Cost to change.** Low: the doors are thin; a different front end calls
them by name.
