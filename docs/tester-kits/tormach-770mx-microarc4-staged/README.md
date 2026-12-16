# Tormach 770MX + microARC 4 (right side): a staged 4th-axis kit

**Machine:** Tormach 770MX, PathPilot v2.14.4, with the microARC 4 on the **right side** of the table (the chuck at the +X end).
**Machine file:** `Tormach 770MX + microARC 4 (right side)` (`assets/machines/tormach-770mx-microarc4-right.mch`). The Tormach post negates the A words for this file.
**Tests:** issue #7109. The kit runs in order, one step at a time. Each step is an air cut first, then a cut in wax or 6061.
**Units:** inch (`G20`) in every program.

The kit stages a step only when the CamCraft feature that it tests is ready on `main`. A step that is not ready is listed with the issue that must close first. Do not make your own program for a step that is not staged.

| Step | Tests | State |
|---|---|---|
| 1 | A axis alone: direction, unit, the turn past 360 | **Staged** (MDI lines, no CamCraft program) |
| 2 | Indexed (3+2) pocket on four faces of a square block | **Not staged:** waits for #6865 |
| 3 | Wrapped (continuous A) ring groove on a round bar | **Staged:** catalog case `examples/catalog/multiaxis/wrap-right-inch/` |
| 4 | Rotary 3D finishing (Rotary Flow) on a turned shape | **Not staged:** waits for #6696 |

## Before each step

1. **The A direction (do this first, one time).** In MDI, with the tool well clear, run `G0 A90` from `A0`. On the right side, the side of the bar that faced the **back (+Y)** must come to the **top**. If the front comes up, **stop**: the direction is reversed for this post. Do not set a PathPilot setting that reverses A as well (A is then reversed two times). Tell us on #7109.
2. **Work offset G54:** X0 at the **free end face** of the bar (the chuck is at +X), Y0 and Z0 **on the A centreline**. Z0 is the centre of the bar, not its top.
3. **Swept radius.** Before the first A move, jog Z to the top (`G53 G0 Z0`) and turn A one full turn by hand. The tool tip and the collet nut must clear the bar, the chuck and the jaws. CamCraft does not model the chuck or the jaws.
4. **G30.** A `G30` with no axis words moves A to the stored G30 position as well. Keep the stored G30 Z at the top of travel.
5. **Air cut:** shift G54 Z up 1" (Z0 is then 1" above the centreline). Run at 25% feed and rapid override with single block on. Then run in PathPilot Hub (or the control's own simulator) if you have it, and record what it shows.
6. **Then cut**, wax first, then 6061, with a hand on feed hold.

## Step 1: A axis alone (staged)

No CamCraft program: the step tests the control and the rotary, not a CamCraft feature. Type these lines in MDI, one at a time, with Z at the top (`G53 G0 Z0`) and the tool clear of the part. Mark a line on the top of the bar at A0.

| Line | What to record |
|---|---|
| `G20 G90 G94` | inch, absolute, feed per minute |
| `G0 A0` | the mark is on top |
| `G0 A90` | the back (+Y) side comes to the top (see "Before each step", 1) |
| `G0 A180`, then `G0 A270`, then `G0 A360` | each turn is 90 degrees, in the same direction; the DRO reads 360, not 0 |
| `G0 A0` | does A turn back a **full turn** (360 degrees), or the short way (0 degrees)? |
| `G1 A90 F360` | in `G94` the A-only F is degrees per minute: 90 degrees takes about 15 s |
| `G1 A0 F360` | back to A0, about 15 s |
| `G0 A-90` | the front (-Y) side comes to the top |
| `G0 A0` | end |

What CamCraft expects: the Tormach post treats A as plain degrees with no rollover, so `G0 A0` from `A360` turns a full turn back. Inside a wrapped operation, A counts on past 360, each step the short way. Between operations the post writes the first angle of each operation as -180 to 180, so after a wrapped operation that ended at A370 the next `G0 A10` unwinds a full turn, with Z at the top. If `G0 A0` from `A360` does not turn (a short-way rule on the control), report it: the unwind then does not happen where the post expects it.

Measure: nothing to cut. Record the direction of `G0 A90`, the turn of `G0 A0` from `A360`, and the time of `G1 A90 F360`.

## Step 2: indexed (3+2) pocket on four faces (not staged)

**Waits for #6865.** The playback of an indexed operation on a work-turning rotary tilts the tool and does not turn the workpiece. Until the fix merges, the picture that you check before you post is wrong for this machine, so the kit has no program for this step.

When #6865 closes, this step gets a catalog case: a 1" square block in the chuck, one shallow 2D pocket on each of the four faces, one setup, A indexed between them (`G53 G0 Z0`, then `G0 A..` on its own line before each face).

## Step 3: wrapped ring groove on a round bar (staged)

**The case:** `examples/catalog/multiaxis/wrap-right-inch/`: the project `wrap-right-inch.camproj` and the program `wrap-right-inch.nc`, posted by the current Tormach post in inch. The program is pinned: the example catalog tests rebuild it from `build.camscript` and compare it byte for byte.

**The part:** 3/4" round bar, wax first, then 6061, at least **2" sticking out** of the chuck. The program cuts one round-bottom ring groove, 0.059" (1.5 mm) deep and about 0.28" wide at the skin, 1/2" from the free end. One 6 mm ball end mill (T1, 15 mm or more of flute), 9000 rpm (high belt range), 31.5 ipm, flood coolant. The run is about 12 minutes at 100%.

**What the program does** (the case README lists the lines to check):
- The passes run along X, one for each stepover round the bar. Each pass rides the skin, dips into the groove, and runs over the free end face down to the centreline (air past the end of the bar).
- No move passes X1.0 toward the chuck: the chuck-side end is left.
- A turns together with X Y Z only in `G93` (inverse time); every other feed is `G94`. A counts on through the turn (A88.475 down to A-267.977) and does not jump back through 0.
- The program ends at A-261.352 with Z at the top and no A return. The next program's first `G0 A..` unwinds A at the top of Z.

**Air cut** (G54 Z up 1"): at 25% override it takes about 50 minutes. Watch the first `G0 A-44.396` (Z must be at the top), the first `G93` line (the feed must look smooth, not a stop and go), and the end of each pass at X1.0 (the tool must stop short of the chuck jaws by the jaw clearance that you measured).

**Measure:** the groove depth (bar diameter less the diameter in the groove: 0.750 - 0.632 = 0.118"), its width at the skin, and its distance from the free end (0.500" to the centre). A groove that is deeper on one side than the other means Y0 or Z0 is off the centreline.

## Step 4: rotary 3D finishing (not staged)

**Waits for #6696.** Rotary Flow (the rotary 3D finishing operation) posts on the Tormach 4th axis only when the setup states its WCS on the rotary pivot, and the issue that pins it for each link style is still open. The kit has no program for this step until it closes.

When #6696 closes, this step gets a catalog case: one short Rotary Flow finishing pass on a simple turned shape (a bar with a shallow taper and a fillet), on the right-side machine, in inch.

## Report form

Send each step as one machine support report (the "Machine support" issue form of NeoTech/Camcraft). Use one report for each step and each test method:

| Step | Form field "Test method" | Proposed support tier | Attach |
|---|---|---|---|
| 1 | Air cut | none yet: A axis checks only | the three readings of step 1 |
| 2 | (not staged) | - | - |
| 3 | Control simulator, then Air cut, then Measured part | `drafted` until the air cut is reported; `supported` is set by the maintainer | the PathPilot version, the simulator result, what the A did at the first ring, the groove depth and width, a photo |
| 4 | (not staged) | - | - |

A maintainer copies an accepted report into the support table. The form does not publish a tier itself.
