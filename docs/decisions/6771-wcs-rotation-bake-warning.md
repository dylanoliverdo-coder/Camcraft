## #6771 - Warn and annotate NC headers when a Z-turned WCS posts in Bake mode

**What was decided**

When a setup's work offset is rotated about Z (`OffsetFrame::Yaw`) and posts in
the default `WcsRotationOutput::Bake` mode, keep emitting Setup/table XY
coordinates in the G-code stream (`Bake` semantics from #760 / #2359 / #2501 /
#5603) and make the coordinate basis explicit at every surface:

1. Show a non-blocking warning on the WCS page (`crates/ui/src/egui_app/wcs_footer.rs`,
   called from `wcs_page.rs`) naming the active offset word (`G54`, etc.),
   yaw angle, and that posted XY coordinates use machine table axes rather than
   WCS axes (suggesting `Control (G68 / ROT)` when supported, or naming why `Control`
   is unavailable — e.g. `Grbl 1.1` lacking `wcsRotation = true`).
2. Show the same non-blocking warning inside the desktop Post dialog
   (`crates/ui/src/egui_app/post_dialog.rs`) above the tab body before posting.
3. Add a short NC header comment via `ProgramId.notes`
   (`Bake: <offset> turned <deg> deg Z - table XY, not WCS axes`, `<= 70` chars
   with no inner parentheses so 79-char controllers like Grbl 1.1 never
   truncate it) and include the warning in `Posted.warnings` / `ScriptPreview.warnings`
   across single-file, multi-mount, per-operation, and preview posting.
4. Clarify the setup sheet yaw line (`crates/app/src/setup_sheet/sections.rs`)
   with `- program uses table axes, not WCS axes` while preserving the
   `(baked into XY)` substring.

**Why**

On controllers without `G68` / `ROT` (such as Grbl 1.1 / grblHAL) or when
`Bake` is left at default, users see a rotated G54 triad in the 3D viewport
while the posted XY moves run in unrotated table axes. Prior to this fix,
neither the WCS page, Post dialog, post warnings, nor the posted NC header said
so, making a 90° workpiece misalignment easy to miss before cutting.

**What was considered and dropped**

- **Rotating posted XY coordinates around G54 in `Bake` mode without `G68`**:
  Dropped because `Bake` is defined and pinned across existing suites (#760,
  #2359, #5603) as keeping the machine/table origin orientation while baking
  toolpaths in table axes.
- **Refusing `Bake` posts whenever a WCS is turned on a non-G68 post**: Dropped
  because users intentionally clamp parts squarely on the table or use angled
  WCS directions (e.g. facing/pocketing direction) while still posting in table XY.
- **Parsing `.cps` via Boa JS on every UI render frame**: Dropped to preserve
  the #2238 frame-cost rule; `voices_wcs_rotation` is cached in
  `posting_wcs_rotation_bake.rs` by text hash and file stamp (`1s` restat).

**What it would cost to change later**

Low and localized: `bake_yaw_setup_warning`, `bake_yaw_warnings_for_setups`, and
`bake_yaw_header_notes` live in `crates/app/src/posting_wcs_rotation_bake.rs`.
Adjusting wording or switching a controller family to a post-processor block
refusal is a single-function change with pinned tests in
`crates/app/tests/wcs_rotation_carry/grbl_bake_warning.rs` and
`crates/ui/src/egui_app/tests/wcs_bake_warning.rs`.
