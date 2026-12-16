## #3218 - an empty list in an operation params patch is a known field (item 2)

**Decided.**
- The params patch check (`commands/operation/params_patch`, `merged`)
  checks each patch key against the typed round-trip of the patched
  parameters. The project file does not write an empty list or an empty
  text (`skip_serializing_if = "Vec::is_empty"` and `"String::is_empty"`),
  so `{"skims": []}` did not come back, and the check refused it as
  "unknown field skims". `list_operation_types` gives `[]` as the default of
  `skims`. The same check serves `edit_operation`, `add_operation`,
  `add_quick_op`, `add_hole_pattern` and the program-entry edit, so all of
  them take the empty value now.
- One rule now covers every such field (`nested_keys::kept_empty`): a patch
  value that is empty (`[]`, `""` or `{}`), at any object depth outside a
  list, and that did not come back, is kept when the typed reader knows its
  key. The reader knows a key when it refuses one of the five type probes of
  `takes_any` there (the probe that #4783 already uses inside lists). An
  unknown key takes each probe, so it is still refused by name.
- The special case for the `picks` object (#3339) stays as it is on main and
  runs first. It also serves the kinds that have no `picks` field (Rotary
  Guided, Center Punch, Rotary Flow), where main takes `picks: {}`,
  `picks: {start: []}` and the legacy `approach.start_point: null` clears
  as no-ops. A version of this change that let the new rule handle `picks`
  too refused those on such kinds, so it was dropped: this PR only widens.
- Run in the pinning tests: Wire Contour `skims` and `condition` (an empty
  condition now reaches the wire door's own refusal) and `tabs.at`, Drill
  `cross`, Laser Profile `cut_sequence` and `contour_leads`; the unknown keys
  `skimz`, `crosss`, `cut_sequense`, `label` (`""`) and `picks.zzz` are
  refused by name; on Rotary Guided `picks: {}` and the legacy start-point
  clear are still taken. On a Wire Contour without tabs, `tabs: {at: []}`
  (and `tabs: {cutoff_condition: ""}`, seen in a probe) creates an empty
  `tabs` object, as `tabs: {}` already did on main.
- A probe matrix of 157 patches (Contour, 2D Pocket, Drill, Rotary Guided,
  Wire Contour with and without picks) on main and on this change differs
  only where an empty value of a known field is now taken, or where the
  next key named in a refusal is the real unknown one (`zzz` beside
  `skims: []`).
- Read in the DTOs only, not run: Wire Contour `four_axis.sync` (a
  `four_axis` patch needs its `pairing` too); Deburr and Multi-Axis Deburr
  `exclude_edges`; Waterjet and Plasma `contour_leads` and `cut_sequence`;
  the Waterjet tab `overrides` and `suppress`; Plasma `action_points`.
  Contour `chain_overrides: []` and 2D Pocket `corner_relief: {overrides:
  []}` already worked before this change (`restore_override_defaults` and
  the `corner_relief` special case put them back). Contour has no
  `corner_relief` field, so a Contour patch with it is refused, correctly.
- An unknown key with an empty value is refused only when the type probe
  works. The probe merges into the base fields and skips the links patch
  steps (`prepare_links_patch`, `finalize_links_fields`), as the `in_lists`
  check of #4783 does. No patch was found that reads in the main path but
  fails each probe.

**Why.** A patch that sets a list to its advertised default is a correct
edit. Refusing it as an unknown field is a wrong message, and `null` was the
only way to clear the list. A rule for each field would miss the next list
that is added with the same `skip_serializing_if`.

**Dropped.**
- Write empty lists to the project file. That changes the saved file of each
  operation and is out of scope for a patch-check fix.
- Accept every key whose type probe is refused, for every value (not only an
  empty one). That would replace the special cases for opt-in defaults,
  `pass_start: auto` and the zero taper too. It is a wider change of the
  check, so it is not in this PR.
- The same gap in `edit_tool` (it has its own `lost` check) is not changed
  here: the issue names operation params only.

**Cost to change later.** Low: one function in
`commands/operation/params_patch/nested_keys.rs` and one call in
`params_patch/mod.rs`.
