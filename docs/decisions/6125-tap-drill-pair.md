## #6125 - A tap drill paired with its thread

**Decided (maintainer).** `Maintainer: #6125 · decision: the gouge check accepts a tap drill only when a Tap or Thread operation exists on the same axis (option A) · "Pair with Tap op" · 2026-12-08`. A drill without such a pair keeps the full verdict, and the Drill operation gets no new parameter. The coordinator's brief first read the allowance as "up to the thread's major". The owner, a machinist, corrected that: a drill near the major leaves no thread. The allowance is therefore the thread's internal minor-diameter band only. This correction is stricter than the first reading.

**How.** `operation::tap_pair::pair_of` reads a plain Drill operation: not a tapping cycle, no cross holes, not tilted. It looks for threads cut by the other unsuppressed operations of the same effective setup whose axis lies within 0.01 mm of a drill hole. A suppressed operation is not posted and cuts no thread, so it pairs nothing:
- a Tap-kind tool in a tapping cycle, with nominal = tool Ø and pitch = `tool.pitch`;
- an internal Thread operation, with nominal = modelled minor wall + 2 x thread depth, at its resolved pitch. For a Thread operation the band therefore follows the modelled wall, not a nominal size.

Each such thread has the band D1 .. D1 + TD1:
- D1 is the ISO 724 basic minor diameter.
- TD1 is the ISO 965-1 grade-6 tolerance; the H position puts the band's floor at D1.
- M8 x 1.25 gives Ø6.647 .. Ø6.912. The standard Ø6.8 tap drill lies inside it.
- The thread's tolerance class is not recorded anywhere, so the 6H band is used for every thread.
- For a pitch between table rows, the row of the largest pitch not above it is used. That is the narrower band.

Three outcomes:
- **Band.** Every hole has a thread on its axis and the drill lies in each band (D1 <= d <= D1 + TD1). The drill is judged at its diameter less the least TD1 (the same re-read a tap gets at its core, `tap_core::acquit`, #266). It may cut the modelled minor wall out to D1 + TD1 and no further. Its `RapidInPart` is re-read the same way only for a rapid that stays on a hole's axis, because that retract runs in its own kerf; a rapid between holes keeps the full verdict. The program simulation sweeps the drill at `d/2 - TD1/2`. This draws the played-back hole slightly smaller than the real cut, which is the conservative side for later operations. A real-diameter sweep with the band excused only in the gouge cells would need per-cell axis bookkeeping in the sim.
- **Over.** A hole has a thread on its axis and the drill is larger than that band (Ø6.95 or Ø8 in M8). The full verdict stands, so the drill is a gouge. Its path carries the sentence "the 6.950 mm drill at (x, y) is larger than the tap drill band of M8 x 1.25 (Ø6.647 to Ø6.912, ISO 965-1 6H) ...".
- **None.** No thread is on some hole's axis, or the drill is under a thread's minor D1 (a pilot, or a thread of another size): the full verdict, and the drill's stamp does not move.

**Stamp.** The pair is an input of the drill's stamp:
- Band writes `P` and the allowance.
- Over writes `O` and the sentence.
- A drill with no thread on its axes writes nothing, so its stamp does not move. There is no `GENERATOR_OUTPUT_VERSION` bump: every changed output comes with a changed stamp.

Creating, re-pitching, suppressing or deleting the paired operation reads the drill Stale (pinned). The stamp bytes are written by `tap_pair::stamp_into`. A project that already holds a tap drill and its tap reads that drill Stale once, by design.

**Pinned (tests/drill_prior/tap_drill_pair.rs, plus `tap_core` and `tap_pair` unit tests).**
- Ø6.8 paired with a thread mill: clean (the generator, the post gate and the sim).
- Ø6.8 paired with a tap, and with the Auto and floating tap cycles: clean.
- Ø6.95 and Ø8 paired: a gouge, named on the path.
- Ø6.8 off the axis by 0.3 mm: a gouge.
- Ø6.8 unpaired: a gouge, both before the thread exists and after it is deleted.
- A suppressed thread pairs nothing; a drill under the minor (Ø6.6 in M8) is not paired and keeps its stamp.
- One unthreaded hole keeps the whole op at the full verdict; a thread of another size pairs nothing or names the drill.
- A pitch under the ISO table (0.15) is named, never granted. A re-pitched thread moves the drill's stamp. A thread in another setup pairs nothing.
- The `hole-work` example keeps its stamps.
- Only a rapid on a paired hole's axis is re-read (unit pin).
- `td1_6h`: an exact row, a pitch between rows (the narrower row), a pitch above 6.0, and a pitch under 0.2 (unit pins).

**Stated limits.**
- The posted-program sim (`nc_sim`) judges the paired drill at its full radius. It can only over-report.
- A Drill op where only some holes have a thread keeps the full verdict for the whole op. Split the op.
- A paired drill in its band is judged at the narrower diameter along its whole axis. A coaxial wall above or below the thread (a neck or a counterbore) that is modelled under D1 gets the same slack (at most TD1/2 on the radius).
- The committed `hole-work` example keeps its stamps: its Ø6.6 tap drill is under the M8 minor, so it is not paired (pinned).

**Considered and dropped.**
- B, an explicit tap-drill parameter: the maintainer chose the pair.
- C, inferring the thread from an ISO minor match: it is silent.
- D, keeping the full law.
- Allowing removal up to the major: it is wrong for a tap drill (the correction above).
- A per-hole grant inside one op: it needs per-move axis bookkeeping in the solid law.

**Cost to change.** `tap_pair.rs` holds the rule and the TD1 table. A recorded tolerance class would replace the fixed 6H row lookup.
