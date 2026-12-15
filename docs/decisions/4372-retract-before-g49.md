## #4372 - Haas lifts Z before a later section's G49; Tormach and LinuxCNC not affected

**What was decided.**

- `haas.cps` now keeps the #4341 law ("Z goes up before a later tool
  change's G49", `assets/posts/AGENTS.md`). A section after the first lifts
  Z once with `retractHome(false)` (the `safeRetract` method: `G91 G28 Z0`
  and `G90` by default, or `G53 G49 G0 Z<safeRetractZ>`), before its safe
  block `G17 G90 G94 <wcs> G40 G49 G80`. A `zUp` flag, as in `mazak.cps`,
  skips the lift after a Go home or a setup-change lift. The first section
  and single-section programs do not change.
- `tormach.cps` and `linuxcnc.cps` are recorded as not affected. They do
  not change.

**Why.**

- Haas is a Fanuc-family control, the reason of #4341. Before this
  change a multi-tool Haas program changed tools with no Z lift at all:
  `program_entry/haas_pause_home.nc` went from `M0` to
  `G17 G90 G94 G54 G40 G49 G80`, then `T2 M6`.
- Tormach PathPilot runs on LinuxCNC. In the LinuxCNC interpreter, `G43`
  and `G49` change the active tool length offset; the offset applies to
  the next move that names the axis, and the block makes no motion of
  its own (LinuxCNC G-code reference, sections G43 and G49). Both posts
  already lift Z in machine coordinates (`G53 G0 Z`, or the chosen
  `retractMode`) before each `T M6` and again after the `G43`, before
  the first X/Y move. A `G53` move is not shifted by the length offset, so
  the order of the `G49` block and that lift does not move the tool.
  The pin `tormach_and_linuxcnc_lift_z_before_the_second_m6` keeps that
  order.

**Dropped.**

- Moving the Tormach and LinuxCNC lift before the `G49` too (the
  stricter reading). It was tried: it changes the order that the #1594,
  #1596 and #495 pins hold (`G53 G0 Z0` directly before `G30`), eight
  app tests and five goldens, for a move that the manual says the `G49`
  block does not make. A reviewer who reads the LinuxCNC reference
  differently can ask for it; the change is three lines in each
  `startPreamble`.

**What was not confirmed.** The manual text was not quoted in this
session (no web access). The LinuxCNC reading above is from the public
G-code reference as the author knows it; the reviewer should confirm it.

**Cost to change later.** Small. The Haas lift is one guarded call in
`startPreamble`. Goldens that change: `haas/drill_default_r_plane.nc`,
`program_entry/haas_pause_home.nc`, `haas_classic/contour.nc` and
`machine/haas_fourth_axis/index_4face_hrt210.nc`. Pinned by
`crates/post/tests/script_wcs/setup_change/retract_before_g49.rs`.
