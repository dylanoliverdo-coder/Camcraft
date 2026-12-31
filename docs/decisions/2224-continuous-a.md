## #2224 - the NC reader reads a continuous A axis and G93 (first slice)

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **An option of its own.** `ParseOptions::continuous_a` opens an A word
  beside X, Y and Z on a `G0` or `G1` block, and `G93`. It needs `indexed_a`,
  which states the sense of the axis. Dropped: reading both with `indexed_a`
  alone. A 4th axis that only indexes alarms on such a block, so the refusal
  is an answer there. Each caller of today keeps its refusals.
- **A turning block becomes short lines on the part.** Each has the tool axis
  of the middle of its turn, its NC line and its two A angles
  (`ParsedSection::a_angles`). The stock engine cuts such moves already.
  Dropped: a new kind of move in `cl`. Each reader of a toolpath would have to
  know it.
- **How short.** The tool point stays within 0.005 mm of its true path, and one
  line turns at most 1 degree. The second limit is for the tool, not for its
  point: the axis is held through a line, and a wide tool leans with it. A
  block of more than 100 000 lines (277 turns) is refused.
- **An A block is a motion, not an index.** On this axis a turn with the tool
  in the part cuts. So `G1 A720.` is a ring, and it starts no section.
- **All axes start and end together**, as RS-274 states for `G1`. The same is
  taken for `G0`. A control can move a rapid in another way; the reader does
  not know it, as it does not know it for three axes.
- **The feed.** Under `G93` a move states its speed on the part: the length of
  the block times its F. Under `G94` it states the F word as it stands,
  because controls do not agree on what F means when A turns. A caller must not
  read that one as a speed on the part.
- **Refused by line, as before:** an arc or a canned cycle at an A angle other
  than 0, cutter compensation while A turns, and all of these under `G93`; `G53
  G1` under `G93`; B and C words; `G43.4`.
- **Read-back stays a 3-axis check.** It names a program that turns A as not
  checked, with this option also.

Cost to change later: small. The motion is in `crates/gcode/src/turning_a.rs`.

Provenance: RS-274/NGC (NISTIR 6556) for the motion and `G93`; ISO 841 for the
sense of A; the textbook bound for the error of a chord.
