## #1531 - 3D Finish Waterline takes flat end mills and bull-noses

**Decided.** 3D Finish accepts a flat end mill or a bull-nose in its
Waterline pattern only, at a stated `stepdown` (a new optional field; absent
in every older file). The levels are planned with the cutter's own shape
(`finishing3d::shaped_waterline`, the `shaped` module): each level is the
outline of where the cutter's axis may not go, cut as whole closed loops
with straight moves. Every other pattern refuses those tools by name and
says to pick Waterline (`operation::finish3d_tool`), at creation, at a
pattern edit or re-tool, in the tool problem the tree and the post read,
and again at generation. A ball's behaviour does not change: its arm is
untouched, and a ball refuses a stated stepdown by name.

**Mesh.** The levels are planned on the mesh the operation reads, and the
verdict judges the path against that mesh, as ball Waterline does. A
default STEP import may stand up to 0.005 mm inside the true surface, so
a path clear of the mesh may stand up to that far into the CAD. On the
coarse meshes of our pilot this was 0.0035 to 0.0046 mm: that is this
limit, not a planner fault. Changing the shared mesh or fidelity code was
considered and dropped for this PR.

**Verify.** Law (f) judges a flat end mill as it already judged a straight,
upright bull-nose cut (#3808): the solid sweep of the real cutter against
the model for gouge, any arc or tilted cut held as a gouge. The sphere
envelope scan would have judged a flat tool as a ball, which can miss a
gouge.

**Rest (`verify::shaped_rest`).** A gouge-free flat or bull-nose Waterline
at a stated stepdown has its rest measured; every other upright flat or
bull-nose path still reports it unmeasured (`rest_unjudged`, holds the
post), as before. The model is sampled on every facet in the band the
levels cut, from the lowest level to one stepdown over the highest. For
each sample, the distance along its outward normal to the swept cutter
(exact sections: a level move's sweep, a vertical move's stretched
flutes, an oblique move in poses) is the rest there. A ray that leaves
the band through its top ends there: over the highest level, the floor of
a next level one stepdown up bounds the step as it does between two
levels. Without that, a convex fillet running into a top over the highest
level read as stock the levels missed (3.6 mm on the convex pin) and held
the post of a clean path. Where the rest is
over the tolerance, the cutter is posed to touch the sample and backed off
along the normal until the solid sweep finds it clear of the model; how
far it had to back off is what that cutter cannot form there. The verdicts:

- within the tolerance: clean;
- within what the cutter cannot form: `rest_unformed`, named as a corner
  tighter than the cutter, and it holds the post;
- within the stepdown plus the corner radius: a step mark between levels
  (a bull-nose's corner stands up to that off near-flat ground between two
  levels a stepdown apart), shown as a scallop note; it does not hold the
  post, as for every scallop. With a corner radius at or over the stepdown,
  one missing level also fits this bound, and so does a missing highest
  level on a slope (a wall still shows it);
- more: an envelope finding, which holds the post.

Not judged, and said so: a sample farther than the cutter radius plus the
stepdown from every cut (a floor no level reaches, a face over the top
level) and a sample the cutter could touch only with its tip below the
lowest level. More than 2,000,000 samples, or a face looking down inside
the band, report the rest unmeasured (`rest_unjudged`) rather than guess.

The rest is read on the mesh, so a bull-nose reports the mesh's own
creases in a concave fillet as rest it cannot form: an R1 corner in an R3
fillet of 6 chords (15 degree creases) leaves 0.019 mm. At the default
STEP chord (0.005 mm) such creases leave about 0.002 mm, under a 0.01 mm
tolerance. The cutting moves are held in a bounding-volume tree searched
nearest first, so each distance reads a few moves however finely the
planner splits its round joins.

Why `rest_unformed` holds the post: the material is there by geometry,
not by choice of stepdown, and a later operation or a smaller cutter has
to take it; holding matches how an unmeasured rest is held today. If the
maintainers want it as a note, it is one line in `blocks_post`.

**Links.** Rapids stay at or above a rapid floor 1 mm (`TRAVEL_MARGIN`)
over the top of the model and stock; below it the tool feeds down and up
in the column of its entry. The retract plane is raised to that floor when
it is lower, with a note. A clearance inside the margin is refused by name.

**Not read yet, refused by name.** Fill openings, ramped entries, straight
gap links, a stated chord tolerance, area controls, picked faces, 'Do not
touch' items and picked start or exit points. A tool that is not
centre-cutting is refused when an entry plunges into the solid.

**Cost to change.** The planner is its own module; arc fitting or ramped
entries replace pieces of it without touching the ball rings. The rest law
is its own module read only when the context carries the Waterline's
stepdown (`level_stepdown`, absent for every other path). Planning time
grows with facets times levels, and the rest check with samples times the
cuts near each; neither is bounded beyond the sample cap.
