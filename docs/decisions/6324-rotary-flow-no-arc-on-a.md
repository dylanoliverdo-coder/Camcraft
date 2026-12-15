## #6324 - Rotary Flow sends no G2/G3 while A turns

**Decided:** A Rotary Flow pass whose pose turns goes out as straight chords
between its stations, within the chord budget. No G2/G3 is offered to the
post while A turns, for every link style (Lift, Spiral, SpiralLap).

**Why:** The 4th-axis posts write a turning A on straight G0/G1 moves only,
and they refuse an arc that turns it by name. That refusal is correct: an
RS-274 arc does not carry a rotary word as meant, so a G2/G3 with an A word
is not a program the control runs as the toolpath says. The fix is to not
produce that arc, instead of making the post accept it.

**Dropped:** (1) Teaching the post to accept an arc with a turning A: it
would write a program the control does not run as meant. (2) Fitting arcs in
a turned frame: the frame turns with A inside one move, and no fixed plane
holds the arc.

**Cost:** Longer programs on the posed spiral, because the turning passes are
chords where an arc could have been. If a control with true rotary arcs shows
up, the arc path can come back behind a post capability.
The rotor pins that read an arc's center and its Z-extremum split have no
posed fixture left that reaches them; they now pin that the chords ride the
stated origin's circle instead.
