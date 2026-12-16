## #7026 - a contour seam inside a corner arc cuts on that arc

**Decided.** The warnings were real, and the generator was wrong. On the Y
interface plate, the seam of each outside contour level is on the corner arc
about the sharp model corner at (44, 0). The arc fit walks the ring from the
seam. Thus the last piece of that arc, from the seam to (44, -6), was one
chord, too short to fit. That chord came 0.0050 mm inside the 6 mm cutter
radius at the corner (its sagitta, `seam_arc_tests` and the plate test
`plate_outside_contour_keeps_the_radius_at_its_seam_corner`). The verifier
convicted it at each level where the wall stands (z 13, 11, 9 and 7); the
level at the model top (z 15) gave no warning. The same chord can stand on
the other side of the seam (the seam one chord after a corner arc starts),
or on both sides (a corner of two chords). Now `keep_cut` (`tab_bridge.rs`)
reads the single chords before and after the seam together with the arc
piece next to them (`seam_arc::wrap_seam`). When one circle holds that
window, with the same both-direction test as every fitted arc
(`arcs::arc_over`), the chords on each side of the seam become one arc
each.

**Each new arc ends on its own circle.** Its centre is the point of its
chord's perpendicular bisector nearest the window's circle, held so that
no interior vertex is on the part side (`arc_side::one_sided`). Thus both
ends stand on the arc's circle within 1e-6 mm (`seam_arc::ON_CIRCLE`), and
the control and the verifier read the same arc. The window's centre alone
did not do that: at a coarse tolerance (0.1) its circle missed the seam
vertex by 0.0068 mm (`contour_arc_fit_wall`).

**The leads follow the seam arc.** `keep_cut` plans the leads on the
wrapped walk, so each lead is tangent (or normal) to the seam arc, as the
lead laws ask (`machining2d::arc_lead_enters_as_a_quarter_arc`,
`tangential_lead_enters_parallel_and_lands_g1`). A first branch head
refused the 8 mm linear lead-in of the issue (`contour_tab_lead`); the
cause was the window's centre, whose circle missed the seam vertex, so
the arc's tangent there turned into the legal boundary. With the centre
on the chord's bisector, the tangent line touches the corner circle at
the seam only, and `contour_tab_lead` and the plate test hold with the
8 mm linear lead.

**Why.** The fix is in the generator, not in the check. The verifier read
a real deviation: the path came inside the cutter radius at a sharp corner
of the part. To forgive it would weaken a gouge check. This change does not
touch the verifier, and it does not establish which of its laws fired.
The arc is no new geometry: the polygon's vertices already lie on that
circle, and every other piece of the same corner was already cut as an
arc.

**Dropped.** (1) Move the seam off arcs: it changes the lead placement of
every ring and still leaves a chord where a pick lands on an arc. (2) Offset
the polygon chords outward: a change of the shared offset stage for one
seam piece. (3) Exempt the seam piece in the verifier: that weakens a gouge
check. (4) Plan the leads on the walk as fitted (the seam chord's
tangent): the leads stay as on main, but each lead then meets the seam arc
at a kink of half the chord's sweep, and the two lead tangency tests above
go red.

**Guards.** The wrap applies only to a whole closed ring (a tab window's
open keep is unchanged), and only to single chords that one circle holds
within the fit tolerance in both directions and in the ring's own sense. A
new arc must also keep its centre within the tolerance of the window's
circle, keep each vertex within the fit's vertex share of the tolerance,
and sweep forward less than half a turn (`piece`). A vertex off the circle
(by 0.02 mm, toward the part or the air) or a straight first move stays a
chord (`a_first_vertex_off_the_corner_circle_stays_a_chord`,
`a_seam_at_the_end_of_a_corner_arc_keeps_its_straight_first_move`,
`a_piece_takes_the_short_way_in_the_ring_sense_only`,
`a_piece_keeps_its_centre_on_the_window_circle`). The seeded property test
`no_seam_brings_the_cutter_inside_its_radius_at_any_corner` walks every
seam of 24 convex models (corner turns from 30 degrees, cutter radii from
0.5 to 10 mm) and finds no point of the walk more than 1e-5 mm inside the
cutter radius. Two concave families hold the same assertion: filleted
pockets (`no_seam_of_a_filleted_pocket_brings_the_cutter_past_its_radius`)
and an L part with an inner fillet
(`no_seam_of_an_l_part_brings_the_cutter_inside_its_radius_at_the_inner_fillet`),
each ring walked both ways. A vertex under a seam arc stays on the arc's
air side, or no arc is made
(`a_seam_arc_over_two_chords_keeps_its_middle_vertex_on_the_air_side`,
`a_seam_arc_never_passes_between_a_vertex_and_the_wall`).

**Cost to change.** Low. A scoped salt (`stamp_7026.rs`) makes every saved
2D Contour cache read Stale once. To remove the wrap, remove one call in
`keep_cut` and bump the salt again.

**Examples.** The 2D Contour caches of `contour-tabs.camproj` and
`first-router-part.camproj` regenerate to the same path on main and on this
branch, so only their stamp lines change. The Contour caches of
`guide-workholding.camproj` and of the 810M tester kit `air_cut_vmc200.camproj`
regenerate to a different path on this branch (the seam chord is now an
arc). The kit's posted program `air_cut_vmc200.mpf` takes the arc (`G2 X30
Y-23 Z19 I-0.346 J2.98`, `sinumerik_810m_post`). The two project files are
left alone: they read Stale once and clear on
regenerate, as the #3704 law asks; a new stamp on an old path would hide the
change.

**Goldens.** Nine CL goldens change by the same move: the seam chord from
(40.346, -2.980) to (40, -3) of each level, on the 3 mm cutter circle about
the model corner (40, 0), becomes an arc about (40, 0)
(`contour_disc_hole`, `contour_plate_with_hole`,
`contour_plate_with_hole_blended`, `contour_tangential_lead`, and the
path-kernel baselines `kernel_contour_outside`, `_arc_lead`,
`_conventional` (the reverse arc from (40, -3) to (40.346, -2.980)),
`_helix` and `_ramp`). The lead of each level turns with the arc's
tangent at the seam: its start moves by about 0.3 mm (for example the
plunge of `kernel_contour_outside` from (40.634, -7.972) to
(40.922, -7.947)); a ramp or helix entry moves with it. The old chord came 0.0050 mm inside the cutter
radius (its sagitta, `3 - sqrt(9 - 0.3466^2 / 4)`). The arc ends stand
3.000 mm from the corner, so the new move is clear of the model; the solid
law verifies the four app goldens against the finished part
(`solid_law_goldens`).
