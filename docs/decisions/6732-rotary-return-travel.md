## #6732 - the rotary return to zero stays inside the stated travel

**What was decided.** The Fanuc and Doosan DNM posts (`rotariesToZero`,
used after a tilt and at the program end) and the Haas post (`aHome`, at
the program end and at a home) judge the whole sweep of the return, from
the held word to 0, against the travel that the machine file states for
that rotary. A sweep that leaves the travel is refused by name with a
counted warning, and no return word is written. In the app a counted
warning blocks the post. A rotary that states no travel is unchanged:
the machine file says that it turns continuously, so the return goes
back to 0 through each turn the program counted on.

**Why.** The return is one rapid. The posts did not check it against
anything, so a machine whose stated travel does not hold 0 got an A0 or
B0 that overtravels, without a diagnostic (reproduced on `main`: B travel
5..120 on the tilt head, `G00 B0.` written with no warning; Haas A travel
-400..-10, `G0 A0.` written with no warning). The Prime Directive asks
for a visible refusal, not an overtravel alarm on the control. Both ends
of the sweep are checked, so a held word outside the travel is caught
too.

**The largest return (pinned).**
- Fanuc and Doosan DNM: the held A and B words come from the pose law
  (A in (-90, 90), B in (-180, 180]), so the return turns at most 180
  degrees, and never past a stated travel
  (`crates/post/tests/script_rotary/upright_after_tilt/zero_sweep.rs`).
- Haas on a table with no stated travel (HRT210): the return is the
  program's own count of turns, for example 361 degrees after a wrapped
  operation that ended at A-361
  (`crates/app/tests/machine/haas_footer_return.rs`).

**Considered and dropped.**
- *Return the short way to the nearest whole turn* (A-360 in place of
  A0 on a continuous table). Dropped: the position register would then
  read -360, and the next program's first `G0 A0.` turns the full turn
  anyway, at its start, where the operator expects it less. The #3540
  purpose (the operator unloads at zero, and the next program starts at
  zero) needs the register at 0.
- *A comment or a warning on a return of more than one turn.* Dropped
  for now: a continuous table has no limit to protect, a warning would
  block a legal program, and a comment changes each golden that ends
  wrapped. The machine file's `rollover` field is mirrored to the script
  but no post reads it; a post that reads it can choose the controller's
  short-way return later.
- *Refuse every return on a table with no stated travel.* Dropped: it
  refuses each legal 4th-axis job on the HRT210.

**Cost to change later.** Low: one function in each post. A short-way
or rollover return changes the Haas goldens that end wrapped.
