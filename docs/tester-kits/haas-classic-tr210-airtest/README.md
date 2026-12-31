# Haas classic TR210 A/B air-cut kit: `air_cut_tr210.nc`

**Machine:** a Haas mill on the classic control (96-8000 manual) with a TR210 trunnion: A tilts the cradle about X, B turns the platter and rides on A. Millimetres.
**Tests:** issue #5315. The program turns A and B together in `G93` while X, Y and Z follow, so that the gauge line of the spindle holds a fixed gap of 0.5 mm above the top of a reference ball: straight above the ball's centre, at every tilt. If the machine tracks the ball, the gap stays the same all the way round. The program is air only: nothing cuts.
**Built by CamCraft:** the Haas post with the option `airTest` writes the program from a stream. `crates/post/tests/script_rotary/ab_air_cut_kit.rs` makes the stream, posts it with `haas-vf5-tr210-classic.mch` (in this folder) and compares the result with `air_cut_tr210.nc`. The test also checks the program with its own forward model: the nose stands 0.5 mm straight above the top of the ball at every block end (to 0.003 mm) and at the middle of every block (to 0.01 mm). A second check measures the true clearance between the whole sphere and the tool end, taken as a flat face square to the spindle at the Z word, of any radius up to 50 mm, or a point: it is at least 0.497 mm at every block end and at least 0.49 mm at 15 points inside every block (the five axes interpolated in a straight line). The program as it is clears the ball by at least 0.4986 mm at the block ends and 0.4968 mm along the blocks.

There is no `.camproj`: no CamCraft operation makes a path that holds a gap above one point while the table turns, so the kit posts a stream directly.

## What is proven and what is not
The numbers come from the account of the person who measured them on a VF-5B/40TR with a TR210, with a spindle probe, on 2026-12-03.

| Value | In the kit | State |
|---|---|---|
| B axis (platter centre) | G54 X0 Y0 | probed from the platter bore at A0 B0; not yet proven by turning B |
| A axis height above the platter face | 3.2 mm | **UNPROVEN**: from the maker's drawing; the catalogue says 3.0; not measured |
| A axis Y | through the platter centre (Y0) | **UNPROVEN**: from the drawing |
| +A direction | the top of the platter tilts toward the operator | **UNPROVEN**: from the account; no tilted program has run |
| +B direction | the platter turns clockwise seen from above | **UNPROVEN**: from the account |
| A travel | plus and minus 120 | catalogue; the machine's own limits are not read |
| Ball top at A0 B0 | G54 X-55.428 Y-23.555 Z81.430 | probed; the ball is 12.695 mm |

The constants are at the top of the test. If a run shows a different value, change the constant, run the test with `WRITE_GOLDEN=1` and read the diff of the program.

## The setup
- **Work offset G54:** X0 Y0 on the platter centre (the bore), **Z0 on the platter face**. A0 and B0 are the machine's level zeros.
- **The ball:** a 12.695 mm steel ball on a stand, at G54 X-55.428 Y-23.555, top at Z81.430.
- **The spindle: EMPTY and stopped.** The program writes no tool change, no `G43` and no spindle start, and it cancels `G49`. The Z word is the spindle's gauge line (the nose). On a bare spindle it holds 0.5 mm above the top of the ball (above the centre, at every tilt). The checks do not cover the spindle housing, the ball stand or the platter: watch them as A tilts toward 90 degrees. **Do not put a probe in the spindle and run this program as it is:** a probe reaches below the gauge line by its length, and its stylus then stands that far lower than the gap. For a probe, set `BELOW_GAUGE_LINE` in the test to the probe's length and make the program again.

## Safety first
1. Air only: no part, nothing on the platter but the ball stand. The ball stays on its stand, and the gap is the only thing between the nose and the ball.
2. Run the first time in **single block**, with the **rapid override at 5 to 10 per cent**, one hand on **feed hold**.
3. Prove each direction with a **single-axis move before anything simultaneous**: in MDI, `G0 A5` from A0 (the top of the platter must tilt toward you), then `G0 B5` (the platter must turn clockwise seen from above). If either goes the other way, **stop**: the program's signs are wrong for this machine. Tell us on the issue; do not run it.
4. The program turns the brakes off (`M11 M13`) before the turns and on after (`M10 M12`).
5. The control wants simultaneous 5-axis motion in `G93`. The manual advises limiting the post to a low maximum speed in `G93` mode. This program's `G93` F is timed by the machine file's axis rates; the file's rates are made-up round numbers, not the machine's. Start at a low feed override and raise it by steps.
6. **The program ends with `G0 A0. B0.` with B at 360.** B has turned once round, so this last move turns the platter back one whole turn at rapid speed. Run it in single block and watch it.

## The run
1. **Approach:** A turns from 0 to about 69 degrees at B0 in blocks of at most 1 degree.
2. **Sweep:** B turns once round from 1 to 359 degrees (then to 360 at the end), while A follows `75 + 15 y / r` (y: the ball's Y at that B, r: its distance from the B axis), from about 60 to 90 degrees.
3. **Return:** A and B go back to zero together.

Each block turns A or B by at most one degree. The feed word of each block is the inverse-time value that the post computes from the machine file's axis rates. Watch the gap at the top of the ball: it must stay at 0.5 mm. Tell us on the issue at which A and B it changes.

The program has 498 `G1` blocks.
