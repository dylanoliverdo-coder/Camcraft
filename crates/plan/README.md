# camcraft-plan | Offline process options

The fork's step-zero planner lists the next setup, feature or tool choices
for a fixed-axis job. It reads a local JSON job and a policy. It runs
without a model, network or machine connection and produces no NC output.

## Try a synthetic job

Save this example as `demo.json` in the workspace root.

```json
{
  "source": "synthetic pilot and tap",
  "sides": [{"label":"top","axis":[0,0,1],"grip":"vise on base","setup_minutes":2}],
  "features": [
    {"label":"drill","axis":[0,0,1],"kind":"pilot","depth_mm":7,"max_diameter_mm":5},
    {"label":"thread","axis":[0,0,1],"kind":"tap","needs":[0]}
  ],
  "tools": [
    {"label":"small","family":"Drill","diameter_mm":5,"flute_mm":12},
    {"label":"large","family":"Drill","diameter_mm":9,"flute_mm":20},
    {"label":"tap","family":"Tap","diameter_mm":6}
  ],
  "trace": [{"side":0},{"feature":0},{"tool":0},{"feature":1},{"tool":2}]
}
```

Build with `cargo build -p camcraft-plan`. From the workspace root, use
the resulting binary in `target/debug` or put it on your path.

```
camcraft-plan crates/plan/rules.json demo.json options
camcraft-plan crates/plan/rules.json demo.json pick side:0
camcraft-plan crates/plan/rules.json demo.json why-not side:0 feature:1
camcraft-plan crates/plan/rules.json demo.json best
camcraft-plan crates/plan/rules.json demo.json replay
```

Each invocation starts fresh. Supply the full sequence of picks, using
zero-based array indices. `pick` lists the options after those picks.
`why-not` explains the last argument without applying it. In this example
it reports `pilot` because feature 1 needs feature 0 first. The CLI prints
JSON on success and exits with an error for a refused pick.

## Describe the job

Give the job a nonempty `source`. Labels describe rows. Indices identify
them. The following checks use the supplied [rules.json](rules.json).

* **Sides** (1 to 16). Give each side a unit direction `axis` and, if
  known, a `grip`. Use distinct rows for different grips. List indices in
  `jaws` for cuts the jaws cover, in `needs` for cuts required before
  loading, and in `loses_grip_after` for cuts that prevent any later
  loading of this side. The planner checks grip loss at side selection.
* **Features** (1 to 63). Each row represents one removal. Its unit
  `axis` must face the same way as the selected side. All features in
  `needs` must be complete. For `tap` and `bore`, include the matching
  `pilot` there. The caller establishes which hole the pilot belongs to.
  `depth_mm` is required reach, `corner_mm` limits cutter radius and
  `max_diameter_mm` limits cutter diameter. Negative `through_clearance_mm`
  indicates a cut past the protected floor. Zero is allowed.
* **Tools** (1 to 128). Each row identifies an assembly by index. Give
  its `family` and `diameter_mm`. Use separate rows for each `holder`.
  The policy maps feature kinds to families. Reach uses the shorter of
  `flute_mm` and `stickout_mm` when both are known, or the one supplied.
  The supply rule blocks a tool only if `available` and `buyable` are false.
* **Quotes** (optional). Provide at most one per `side`, `feature`, `tool`
  combination, with a nonempty `source`. Supply cycle `minutes` excluding
  changes, `load_pct` for display and signed assembly `clearance_mm` as
  available. Zero or negative assembly clearance blocks the tool.

Missing optional dimensions leave those checks unverified. Even an
`open` plan needs a physical check with the actual assembly and workholding.
The library's `verify` helpers operate on stock and materialized paths
separately from the options search.

## Read the result

`open` means the search found a finish under the supplied constraints.
`dead end` means a rule blocks the pick or the search ruled out every
finish. `not proven` means the search reached its `max_states` or `max_ms`
budget without establishing either result. Such picks remain selectable.
`opens` and `closes` compare selectable choices before and after a pick.

Each loading counts toward `max_setups` and costs `setup_minutes`, including
the first. A feature pick reserves work at no cost. The tool pick completes
it and charges the quoted cycle plus `change_minutes` if the assembly index
changes from a previous one. Missing costs remain unknown.

`best` returns a finishing sequence if it found one. Only a fully priced,
exhaustive search certifies a minimum or an `equal time` tie. In the example,
missing prices leave `minimum_certified` false even with a complete plan.

`replay` reads the optional `trace` from the start. It records a blocked
choice and follows the observation to diagnose later steps. An invalid
stage or index stops replay. `trace_complete` reports whether the trace
removed every piece, even if a step was blocked.
