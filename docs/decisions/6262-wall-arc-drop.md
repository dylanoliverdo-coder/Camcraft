## #6262 - 2D Contour: the wall arc's capped drop at a next level names its stand-in

**Decided.** Where the wall-side arc entry (`contour_entry::wall_arc`) feeds
from the rapid's stop down to the arc top, and that plunge is into stock
the path has not cleared (`plunge_law::into_solid`, over the stock
footprint, the tool centre-cutting), the plunge is a named stand-in dive:
the same `entry:` note and `STAND_IN_DIVE_NOTE` marker that
`entry_warn::contour_stand_in_dive` writes for a later ring link (#6254),
with the asked entry `Arc`. The motion is kept. A tool that is not
centre-cutting is already refused by `contour_link::guard` at the arc's
axial drop, and then no stand-in note is written.

**Why.** The issue's "Done means" allows the arc from cleared stock, a
named stand-in, or a refusal. A centre-cutting tool may legally plunge, so
the drop stays and is named (Prime Directive: no silent plunge into solid).
The site is the wall arc's own drop, not the ring-to-ring link #6254
names, and `wall_arc` is the one function both the plain contour and the
avoid contour call. The note reuses the #5730 warning, so the app sees it
with no new warning kind.

**Dropped.** Moving the arc start onto a column the level above cleared:
that changes the lead geometry (a new start, a new chord, a new room
proof) for every later level, a larger change than the issue requires.
A refusal was dropped: the plunge is legal for a centre-cutting tool.

**Output contracts.** The motion is unchanged; only advisory text moves.
The kernel baseline `kernel_contour_outside_arc_lead.cl` gains two
`; note:` lines (the named dive at Z -2 and the stand-in summary) and no
motion line. The app checks of the reported outside contour
(`wall_arc_entry`) now allow the one `StandInDive` advice, with its dive
count equal to the named dives, and still fail on any other warning.

**Cost to change later.** Low: the stand-in is one call in `wall_arc`. An
arc that starts in cleared stock would replace the plunge, and the note
would disappear with it.
