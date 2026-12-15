## #6547 - Klartext plate review: cycle 200, Q204, same-tool call, final retract

**What was decided**

1. Cause of "a drill is written as plain L moves": the drill was a PECK. The
   Auto cycle law picks PECK for a hole up to four diameters deep, and the Auto
   peck is three diameters, which is more than the travel of the plate hole.
   The chain is then one plunge, but the post wrote every PECK and DEEP as L
   blocks (#4224). A PECK or DEEP whose peck is at least the travel from R to
   the depth is one plunge: its chain is the chain of DRILL, and the post now
   writes cycle 200 with Q202 = the whole depth. A peck with several plunges
   stays a chain: cycle 200 re-approaches by an advance stop distance that the
   control decides, and the post cannot prove that this is the chain (#4224).
   Cycle 205 was considered and dropped for the same reason.
2. Q204 is the Z where the chain leaves the hole. The engine gives a cycle a
   `HopZ` property (the first rapid above R in the hole's own column). The
   post writes Q204 = HopZ - entry and no move for that lift: the control does
   it, so the moves between holes stay at the second set-up clearance. When
   there is no `HopZ`, Q204 is R as before. The motion is the same as before,
   so the collision and gouge checks read the same chain.
3. A call of the tool that is running writes no stop. M9 and M5 now wait for
   the next operation: with the same tool, speed and coolant the post writes
   only the retract `L M140 MB MAX` (kept, because the clearance planes of two
   operations can differ). With the same tool and a new speed or coolant it
   writes M9, M5, TOOL CALL, `L M140 MB MAX`, M3 and M8 or M9, with no
   tip-height stop: the tool did not change. The end of the program writes the
   held M9 and M5 first. A note record between sections refuses the program
   (failOnWarning), so the held stop needs no flush there.
4. The tip-height stop of a NEW tool is the post option `tipHeightStop`
   (default on, so the output of a tool change does not change). Off: no
   tip-height comments and no M0 after the TOOL CALL. The stop for the manual
   quill change is not this option and stays.
5. The program ends with `L M140 MB MAX` before M2 (after M9 and M5).
6. A rapid to the point where the tool stands is not written (the repeated
   position of every operation start). Two positions are the same when their
   text on the control grid is the same.
7. The header note is wrapped at 72 characters of comment text, not 64, so
   that the usual accuracy note (67 characters) is one block. Source: a
   programming-station test of the control: a comment of 72 characters or
   fewer stays on one line; from 73 characters the control re-wraps it with
   continuation lines; far above 500 characters it truncates silently. The
   manuals state no limit for `;` comments. A longer note still wraps at a
   word, within 72.

8. (#6563 review) `HopZ` is only a lift that is the first thing the chain does
   above R, as a rapid: a cutting move above R, a non-finite Z, an arc or a
   move in another column ends the search (no `HopZ`, old output). The post
   refuses a hole whose Q204 retract the chain does not make. A section with
   cycle 207 (rigid tap) is never continued without M5 and M3, because the
   cycle runs the spindle itself.

**Why:** the machinist's review of the posted plate program (issue #6547).

**Changes posted output on purpose** (safety floor: posted Klartext). The
Klartext goldens are updated; the PR body lists every changed line. Other
posts are byte-identical.

**Cost to change later:** the option and the cycle rule live in
`assets/posts/heidenhain-klartext.cps`; `HopZ` is a new cycle property
(`chain_props` in `crates/post/src/post/fine_bore.rs`, `docs/CNC-INTERMEDIATE.md`).
