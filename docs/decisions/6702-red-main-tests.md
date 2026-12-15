## #6702 - red main after the 2026-12-12 batch: test fixtures follow the merged laws

**What was decided.** The fix changes tests only. No product code changes.

- `first_4axis_part_right_side` states the rotary pivot (`CreateSetup`,
  then `SetSetupWcsFromPivot` at `[0, 0, 0]`). This is the same step that
  #5455 added to the sibling fixtures. The fixture has its WCS origin on the
  A line. The suite merged without it, so the #5455 refusal stopped its post.
  (`operations/rotary_flow_no_arc_on_a` got the same fix in #6690, and the
  probe pin of `script_rotary/ab_probe_armed` got its fix in #6708. The
  merge of main takes those versions.)
- `turning/haas_lathe_dry_run::dry_run_axial_drill_peck_drill_and_tap`
  generates the two drills again after the tap is created. #6125 pairs a tap
  drill with the tap on its axis, and the stamp of the drill records that
  pairing (`operation/stamp.rs`, `tap_pair::stamp_into`). Thus the drills
  read Stale until they are generated again. This is the designed behaviour:
  the post refuses a stale drill.
- The test `klartext_readback::contour_tabs_reads_back_as_klartext` loses
  its known-fail marker and becomes a normal regression test. #6558 is
  closed and the test passes (release run: 1 passed), so the marker made the
  heavy known-fail step red ("Tests that start red use the known-fail
  marker"). An earlier head moved the test to the binary root; that move is
  dropped, because a passing test needs no known-fail check.

**Why.** Each failure is a fixture or a pin that does not match a law that
merged in the same batch. The laws are safe: they refuse a post or they lift
Z. Therefore the tests change and the laws stay.

**Dropped.** A change to the `xtask` known-fail scan (so that it reads the
submodules of a test binary) was dropped. `xtask/` is a process file, and the
test now passes, so no known-fail check is needed. The
`site_step::INPUTS` failure (the site test names
`crates/app/tests/first_4axis_part_right_side.rs`) needs a line in
`xtask/src/site_step.rs`. That file is a process file, so the maintainer gets
an ASK on #6702. If the site test did not name the path, the input rule would
stop the check, so that change was also dropped.

**Cost to change later.** Low. All the changes are in tests.
