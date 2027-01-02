## #9464 - a PathPilot tap row imports with the pitch not set

**Decided:** a tap row follows the rule of #7153 for thread mills. The table
imports, the tap has pitch 0 (not set), and the answer of the import names
it. A project keeps it, held by name. The hold is in the one door that the
creation, the generation and the post read (`tool_gate::repair_hold`), so no
operation takes the tap and no cached path of it posts until the user states
the pitch. A tap with no pitch marks no hole as tapped and is not suggested.
A `.camtools` export follows the thread mill too: the file is written, and
the reader refuses it by name until the user states the pitch and exports
again.

**Why:** the format has no pitch column. A pitch of 0 has no safe feed, and
"M4" has a coarse and a fine pitch.

**Dropped:** reading a pitch from the description ("M6x0.5", "1/4-20"): the
thread-mill rule does not read it, and the two must agree. Skipping the row:
it loses the tool and its number.

**Cost to change later:** small. A reader of stated pitches goes into
`tool_table_pathpilot_desc.rs`, for taps and thread mills together.

A Hurco `.TCM` export refuses it by name and says to set the pitch: the
format states a pitch for each tap, and the reader refuses a tap without one.

**The hand:** "LH", "L.H.", "M6x1LH", "L-hand" and "left hand" in the name
give a left-hand tap, and the note says it. "RH" and "right hand" give a
right-hand tap. For every other name the note says that it states no thread
hand that the reader knows, and that the tap is taken as right-hand. This
covers other languages, names with both hands, and words that can speak of
the flutes ("LH spiral"), with no list of words. A thread mill keeps the
right hand, as before.

## #9464 - "tap drill" is a drill

**Decided:** "tap drill" as one name ("tap size drill" too), and a "drill
for M4 tap", are drills. A row that is as wide as its thread (over 0.97 of
it), a "combination" or "combi" tool, "drill & tap", "drill tap", a name that
speaks of a spot drill too, and words that do not decide are taps. A drill
for a thread insert is wider than the thread, so it is a held tap too.

**Why:** a drill read as a tap is held and cuts nothing. A tap read as a
drill breaks in the hole. So a tap is the reading in doubt.

**Dropped:** "drill" anywhere in the name gives a drill: "drill tap M4" is
a tool that taps.

**Cost to change later:** small, all in `tool_table_pathpilot_tap.rs`.

## #9469 - a PathPilot spot drill row, and its point angle

**Decided:** "spot drill", "spotting drill", "spotdrill" and "NC spot" give
the kind `spot_drill` only where they stand alone. With another tool in the
name (tap, drill, mill, reamer, bore, ball, chamfer, thread ...) or a word of
a job (first, after, for ...), the other words decide, as before: "5 mm
drill, spot drill first" is a drill, and "M6 tap (spot drill first)" is a
held tap. The answer asks for a check of the kind.

One number with a degree mark, over 75 and up to 150, is the point angle.
The value decides and not the words: the reader takes no point angle over
150, so the half of one is never over 75. A number of 75 or less can be a
half angle ("2x70 deg", "+/-70 deg", "70 deg each side"), which would spot
about four times too deep. It is read only when it is over 60, the name calls
it included ("70 deg included"), and the name has no word or sign that the
reader does not know. This needs no list of the ways to say "half".

Not read, too: two candidates ("90/120 deg"); a number beside the word for a
helix, a ground angle or another part ("90 deg shoulder"); two numbers that a
comma or a dash can part ("100,45 deg", but "90,5 deg" is 90.5); a number
without a mark ("spot drill 90", which can be a length). The tool then gets
120 degrees, and the answer says that this is a guess and which numbers the
name has.

**Why:** the angle sets the posted depth. Of the two usual angles, 90 and
120, the guess of 120 gives the smaller depth: a real tool of 90 then makes
the spot too small, and it can be cut again. A guess of 90 would spot too
deep and mark the part when the real tool is 120. For a blunter tool, 135 or
142 degrees, the guess still makes the spot wider than asked: 4.18 or 5.03 mm
for 3 mm. The 118 degrees of the drill that the row was before went deeper.

**The warning:** the maintainer of this PR chose 120 with a warning. The
answer of the import says it for each tool. In the window the status line goes
after six seconds and is cut at 240 characters, so a "Review" row of the Issues
card names the tools and says what to do. It stands until each point angle is
set, or the user dismisses it. It is view state: a project that is opened again
does not have it.

**Dropped:** 90 degrees, the start value of the tool page, for that reason.
118 degrees, the twist drill value: it is no usual spot drill angle. 142
degrees: a real tool of 90 would leave a spot of a third of the size. A hold
like that of the tap: the issue asks for a message. A list of words for a
half angle: two readers of the PR found names that it missed.

**Export:** a tool that an import from before this change left as a drill
with "Spot Drill" in its name exports the same PathPilot table as before,
with a note that the name reads back as a spot drill. A Hurco `.TCM` file has
no spot drill: the tool is written as a drill with its point angle, as the
row was before, with a note.

**Cost to change later:** one constant, `GUESSED_ANGLE`. A spot drill with
no angle in its name exports only with that value, as a "drill" does with
118 degrees.
