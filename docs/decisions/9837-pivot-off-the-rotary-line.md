## #9837 - A tilt about a line that the WCS origin is not on is refused

A setup states where its WCS origin is from the rotary pivot
(`wcs_from_pivot`, #5455). The swing clauses read the figure. No post read
it: a post with no tool tip control turned the program about the work
offset's Y0 Z0, also when the setup said that the line is 10 mm lower.

**Decided.**

- The program gate refuses each tilted operation whose setup states its
  origin off the rotary's line, when the post writes no tool tip control.
  The refusal names the operation, the setup, the distance and the fix.
- An offset along the line only posts as before. An operation that does not
  tilt posts as before: A stays at 0, and the line moves no word.
- A script declares `toolTipControl = true` when it writes G43.4 for its
  tilted sections. Fanuc and Doosan DNM declare it. The declaration counts
  only on a machine whose control has RTCP (the rule of `machine.rtcp`).
- A script that declares nothing is read the strict way.
- A rotary that does not state `turns_part` (a project saved before #804)
  counts as a table here, because the scripts index it all the same. The
  refusal says to load the machine again.
- The distance that still reads as on the line is 0.0005 mm, half of the
  last digit in mm.

**Why.** The output is correct or it is refused. The gate is the one place
that each post route and the verify tool read, and it knows the script that
will write the file. `machine.rtcp` alone cannot decide: it reads true on a
tilting machine that states nothing, and the Haas HRT210 and the Tormach
microARC files state nothing while their posts write no tool tip control.

**Dropped.**

- *Post the coordinates of the stated pivot.* It is the better end state for
  a user, but it changes six scripts, their travel checks and the
  first-traverse law, and the figure is a hand measurement that then moves
  each cut. It is a feature with its own tests, not the fix of a wrong
  program.
- *A refusal in each script.* Six copies of one law, and a user's own script
  would still post the wrong program.
- *Look for G43.4 in the text of the script.* A comment has the word too.

**Cost to change.** Small. When a post learns to read the figure, it gets its
own declaration and the clause lets it through.
