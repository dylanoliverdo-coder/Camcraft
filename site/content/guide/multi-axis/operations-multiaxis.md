+++
title = "Multi-axis operations"
description = "One section per multi-axis kind: what it is for, its key settings and defaults, what it picks, the reach and collision checks, and the refusals you are most likely to meet."
weight = 6
aliases = ["guide/operations-multiaxis/"]
+++

This page is the reference for the kinds in the **Multi-axis** group of
the [operations](@/guide/operations/_index.md) ribbon: 5-Axis Contour, 5-Axis
Parallel, 5-Axis Flow, Multi-Axis Contour, Swarf, Advanced Swarf, Rotary
Contour, Rotary Parallel, Rotary Offset, Rotary Flow, Rotary Guided,
Multi-Axis Rough and
Multi-Axis Deburr. For the
tabs themselves and what a click picks, see that page; for what a refusal
means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min),
angles in degrees. The defaults below are what a freshly created operation
starts with: feed 1200, plunge feed 300, climb milling on, clearance 25
above the stock top, top at the model top, bottom at the model bottom,
stepdown 5, stepover 3 and tolerance 0.05. A retyped operation keeps the
numbers it already had; a retype from an indexed (3+2) operation drops
its tilt.

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## What every multi-axis kind shares

**The tool.** The finishing and roughing kinds below use a ball-nose tool.
Multi-Axis Deburr uses a chamfer mill instead. A wrong tool is refused by name.

**The pose: lead, lag and max tilt.** Each kind carries the same three
angles on its Passes tab. The defaults are 0 / 0 / 90, except Multi-Axis
Deburr, whose max tilt starts at 30 degrees:

| Setting | What it does |
|---|---|
| Tool lead angle | leans the tool with the feed, off the surface normal (off the radial for the rotary kinds) |
| Tool lag angle | leans it across the feed (side tilt) |
| Max tilt | the cone the spindle may open from the normal; where the surface asks for more, the lean folds onto the cone's edge |

The ball's centre does not move when the tool leans: the pose decides
which way the spindle points, not where the cut lands. The ball-tool kinds
verify their cuts against the model as a swept ball, within the kind's
tolerance. Multi-Axis Deburr instead checks its cone, shank and holder.

**Notes of the base plan.** 5-Axis Contour, 5-Axis Parallel, 5-Axis Flow,
Swarf and Multi-Axis Rough first plan the cut points, then pose the tool
on them. The posed path keeps the notes of that plan, first and in order,
so a note such as a refused sample or an uncut steep flank shows on the
status line and on the operation, and is not lost when the tool is posed.

**Avoid shank collisions** (5-Axis Contour, 5-Axis Parallel, 5-Axis Flow,
Multi-Axis Contour and Multi-Axis Rough; off by default). Where the posed
tool's shank would touch the part, the spindle tilts to the nearest clear
angle inside the max-tilt cone; positions never move. Where no angle in
the cone clears, generation stops: "the shank of the tool touches the part
at move ... of the posed path, and no pose inside the max-tilt cone (...
deg) clears it - widen the cone, shorten the tool, or turn shank avoidance
off". With the switch off, a shank that touches is still caught by the
verification at the post gate.

**Pose swings happen in air.** A pose change of more than 30 degrees
between moves below the clearance plane is refused ("... pose swing ...
deg at move ... - refused: a pose turn past 30 deg happens in air, never
on a cut"); the links retract, swing and plunge instead.

**The machine must reach the pose.** A leaning move needs a machine with
tilting rotaries. The machine check refuses each move the mounted machine
cannot hold, by name: "move ... tilts the tool; <machine> states no
tilting rotary", "move ... commands B ... deg; <machine> states no B
axis", "move ... commands A ... deg, the travel is ...". A machine whose
only rotary turns about X (a 4th-axis table) is judged through that one
axis: "<machine>'s only rotary, A about X, cannot reach that pose". The
built-in **Tilt-head 5-axis** machine can hold the poses; the plain VMC
cannot, so post multi-axis work with a machine that states its rotaries.

## 5-Axis Contour

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-contour5d" /> }} ![View of waterline passes with a leaning tool axis.](../../../operation-paths.svg#Contour5D)

**For:** finishing steep walls with waterline rings, with the tool leaning
off the wall. Choose it over 3D Finish's waterline when the holder or
shank would rub a deep wall at a vertical pose.

**Picks:** none; it rings the whole model.

It rides the outside of the model only. Where its Z band meets an inside
wall that is open from above (a through window, a hole or a pocket), it
would leave that wall uncut, so it refuses the level by name with the Z
and the X Y of the opening: "5-Axis Contour rides the outside of the model
only: at Z ... its band meets an inside wall ...". Move the band (Top Z and
Bottom Z) out of the opening, or machine the inside wall with a 2D Contour
or 2D Pocket. An opening that the tool cannot enter from above (a pocket
open only from below) is not refused.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | Top is the first ring's plane, Bottom the last level's |
| Heights | Hop below clearance (Retract Z) | off |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Cusp height | 0.05: levels drop by 2 x sqrt(tool radius x cusp height) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

## 5-Axis Parallel

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-parallel5d" /> }} ![View of parallel surface passes with a leaning tool axis.](../../../operation-paths.svg#Parallel5D)

**For:** raster finishing of open, shallow-to-moderate ground with a
leaning tool. Choose it over 3D Finish's parallel when a lead angle keeps
the ball off its dead centre on flat-ish ground.

**Picks:** none; it covers the whole model.

| Tab | Setting | Default |
|---|---|---|
| Passes | Stepover | Auto: from Cusp height and tool by the scallop law, times the slope's cosine |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Cusp height | 0.05 |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

A stated stepover is the flat-ground spacing; on a slope it follows the
terrain's cosine.

5-Axis Parallel takes a start point and an exit point. The cut starts at
the raster corner nearest the start point. The last pass ends at the
corner nearest the exit point. A pick that no corner is near is refused
by name.

## 5-Axis Flow

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-flow5d" /> }} ![View of curved surface passes following the surface direction.](../../../operation-paths.svg#Flow5D)

**For:** the 5-Axis Parallel's lines, but following the surface's own
least-curving direction instead of a straight raster. Choose it on
blended, sweeping ground where straight lines cross the flow; flat ground
is cut in straight passes. The settings and defaults are 5-Axis
Parallel's; the direction is read from the model, not set.

## Multi-Axis Contour

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-contour" /> }} ![View of a leaning tool following a picked spatial chain.](../../../operation-paths.svg#MultiAxisContour)

**For:** riding the ball along picked model edges wherever they stand,
with a leaning tool: a chamfer or trace along a 3D edge. Choose it over
the 2D Trace when the edge is not in one plane.

**Picks:** one or more edge chains on the Geometry tab. A new one cuts
nothing until chains are picked: "multi-axis contour needs at least one
picked edge chain of two distinct points".

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | the machining window; a chain outside it is refused, never clipped |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Tolerance | 0.05 (the verify budget only; it authors nothing) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**Common refusals:** "Multi-Axis Contour needs a ball-nose tool, '...' is
a ..."; "picked chain ... stands at z ..., outside the window [..., ...]
- widen Top/Bottom of Part Z or re-pick"; "multi-axis contour found no
model to ride".

## Swarf

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-swarf" /> }} ![View of passes along a ruled flank with a leaning tool.](../../../operation-paths.svg#Swarf)

**For:** finishing ruled flanks (surfaces straight in one direction, such
as a drafted wall) with passes along the ruling. Choose it on ruled
walls; doubly-curved ground is 5-Axis Parallel work.

**Picks:** none; the ruling is read off the model.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | Top is the first line's plane, Bottom the last one's |
| Passes | Stepover | Auto: by the scallop law, across the ruling |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Cusp height | 0.05 |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

![Unsafe CamCraft five-axis swarf example with red collision paths along a cylindrical blade](../../../images/guide/op-multiaxis-swarf.png)

**Unsafe example — do not post or machine.** In
`examples/guide-multiaxis.camproj`, `Swarf1` has **884 shank-hit warnings**
(the shank or holder intersects material), **9 rapid-in-stock warnings**
(rapid moves enter remaining material), and **2 sweep-hit warnings**
(the tool assembly intersects material during a pose change). The red paths
show this unsafe state; this is not a verified swarf recipe.
Before using this setup, rough away interfering stock and select a tool
assembly with enough reach to clear the part. Correct the lead/lag or split
and reorient the passes where the assembly cannot clear the flank. Set
clearance and retract heights so rapid moves and pose changes happen clear
of the remaining stock, part and fixtures. Regenerate the toolpath and verify
the corrected operation with no shank-hit, rapid-in-stock, sweep-hit or gouge
warnings before posting or machining. A posed program reported as "not judged"
by stock simulation is not a safety pass; see
[Checks](@/guide/multi-axis/checks.md).

**Common refusals:** "swarf found no ruling to follow - this surface
curves about the same in every direction; doubly-curved ground is 5-Axis
Parallel or Scallop work"; "this model's ruling runs along Z (vertical
walls): its flanks belong to the waterline rings, which is 5-Axis Contour
work"; "the ruling turns across the region - no single straight pass
direction follows it; split the ruled faces or finish with 5-Axis
Parallel"; "the mesh is too coarse for the ruling to be seen anywhere:
refine it or finish with 5-Axis Parallel".

Each exit rise under a lying tool is proved with an exact swept-tool
distance. A retract rapid that cannot rise straight up first leaves along
the contact normal.

## Advanced Swarf

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-advanced-swarf" /> }} ![View of successive coarse and fine passes along a ruled flank.](../../../operation-paths.svg#AdvancedSwarf)

**For:** Swarf run coarse to fine. Each rough pass relaxes the Cusp height
fourfold and doubles the spacing; the last pass cuts to the stated
Cusp height. Choose it over Swarf when one pass would take too much at
once.

Settings as Swarf, plus **Pass count** on the Passes tab: 2 on a new
operation, 1 to 4 (the panel clamps it). Refusals as Swarf.

## Rotary Contour

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-contour" /> }} ![View of ring passes around the fitted rotation axis.](../../../operation-paths.svg#RotaryContour)

**For:** finishing a turned workpiece in rings around its axis, the tool
posed off the radial. The axis follows the operation's **Rotation axis**,
else the mounted machine, else a fit to the model. Choose it
for a part standing on its axis; a bar lying flat is Rotary Parallel work.
The Rotary Contour and Rotary Parallel toolbar icons show this difference:
an upright Z part axis and a horizontal X part axis.

**Picks:** none.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | mapped onto stations along the fitted axis: Top where the run starts, Bottom where it ends |
| Passes | Lead / lag / max tilt | 0 / 0 / 90, off the radial |
| Passes | Cusp height | 0.05: stations drop by the scallop law |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**Resolved rotation axis.** On the **Passes** tab, Rotary Contour, Rotary
Parallel, Rotary Offset, Rotary Flow and Rotary Guided show **Resolved rotation axis**
with its source (**Stated by operation**, **Stated by machine** or **Fitted
from model**), the **Axis point (setup frame)** and the **Axis direction**.
The rows read the current draft and use the same resolver as generation. They
read **Unavailable** when the resolver cannot give a line.

**Common refusals:** "the model's normals share no rotation axis - a
turned workpiece is rotary work; finish a freeform with the 5-Axis
kinds"; "every axis fits this model equally - it curves the same the
world around; domed ground is 5-Axis Contour or Parallel work"; "the
work's axis lies flat on the table - a laid bar is finished with passes
along it: Rotary Parallel".

## Rotary Parallel

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrap-right-inch](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrap-right-inch)
- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-parallel" /> }} ![View of passes along a bar at successive rotary positions.](../../../operation-paths.svg#RotaryParallel)

**For:** finishing a turned bar with passes along its fitted axis, spaced
around the turn. Choose it for a bar lying on the table.

Settings as Rotary Contour, plus **Stepover** (Auto: by the scallop law,
around the turn; a stated value is the spacing around the turn). Its
heights are read as radii about the bar's axis.

**Common refusals:** "the work stands on its axis - passes along a
standing bar are its rings: Rotary Contour"; "Rotary Parallel reads its
... height as a radius about the bar's axis: ... mm does not clear the
work's ... mm radius - raise it".

## Rotary Offset

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-offset" /> }} ![View of roughing passes wrapping around a turned workpiece.](../../../operation-paths.svg#RotaryOffset)

**For:** roughing a turned bar by wrapping: each level peels a radial
infeed off the skin, the passes spaced around the bar. Choose it to rough
before Rotary Contour or Rotary Parallel.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | stations along the fitted axis; the ladder roughs only between them |
| Heights | Stepdown (radial) | 5 |
| Passes | Stepover | 3, in developed arc length around the bar |
| Passes | Stock to leave | 0 |
| Passes | Strategy | Auto (Zigzag, Waterline, Adaptive, Offset rings) |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Tolerance | 0.05 (the verify budget) |
| Lead in / Lead out | Entry | Plunge, down the radial |

With **Strategy** set to **Zigzag**, each level finishes its walls with a closing
ring. This removes the cusps between row ends on flats and other walls
perpendicular to the rows. A ring that wraps the full turn skips the seam's
duplicate edges, so it does not cut the same seam line twice. A boundary
that does not wrap the seam closes normally. Inspect the generated path;
this does not change the Adaptive seam refusals below.

The wrap opens the part along one seam. Where no seam angle passes clear
of the part's features, for example on a stepped drum from a STEP file
with a pocket wrapped into its skin, the wrap cuts its seam straight
through a plain band of the outer skin or an end cap, in the middle of the
widest such band, away from every feature. Only where a feature goes all
the way round, so that every angle meets it, is the part refused.

**Common refusals:** "the rotary wrap needs a closed solid, but the mesh
is open: ... edges bound one facet only (a hole in the skin)"; "at every
angle the seam could take (a feature all the way round), ..."; "a feature
that is not turned (a flat, a keyway, a cross hole) crosses the rotary
wrap's seam ..."; "the wrapped work has no radial extent to rough"; "the
height window leaves no station of the work to rough".

## Rotary Flow

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-flow" /> }} ![View of flow passes that blend between two picked helical edges on a turned rotor.](../../../operation-paths.svg#RotaryFlow)

**For:** finishing a helical band on a turned part, such as the flank of
a screw rotor or a spiral groove, on a continuous 4-axis rotary. The
passes blend from one picked guide edge to the next, so each pass follows
the helix. Choose it when rings (Rotary Contour) or straight passes
(Rotary Parallel) cross the band at a bad angle.

**Picks:** one or more edge chains on the Geometry tab: the edges of the
band. There is no Top Z or Bottom Z: the picked chains bound the band.
The picked chains read as one ordered set:

- Two chains machine one band between them.
- Three or more chains machine one band for each adjacent pair. A shared
  boundary chain is cut once, not twice.
- A single helical chain machines the full revolution: its second edge is
  the next lap of the same chain.
- A chain that runs against its pair is walked backwards, and the notes
  say so. You do not have to reverse a pick.

Rotary Flow refuses a guide set where any two guide chains meet or cross,
not only adjacent ones. The refusal names the two guides and the crossing
point.

**Rotation axis.** The axis is stated, not only fitted: the operation's
own axis, else the machine's rotary axis through the work offset. With
neither, the axis is fitted to the model as for Rotary Contour.

A stated axis does not need a shape of revolution. A miter-cut cylinder (one
end square, the other cut at an angle), a screw rotor, an oval or lobed part
and a D-flat take the stated line, whether it is the operation's own axis or
the machine's rotary line. The judge reads the stated line itself and never a
refit. When a trusted fit of the part lies on the same line, the stated line
is accepted. When a trusted fit lies on a different line, the operation is
refused with words that name the part's own fitted axis and ask you to align
the part, and the stated line is never silently overridden. A part with no
trusted revolution (a freeform) takes the first stated line. On a part that
is a revolution with a few end features, such as the angled end plane, the
gate tolerates the minority of faces that disagree. The ball reaches the
valleys of a lobed part, and the swept-ball check still proves every emitted
move against every facet. The other rotary kinds still refuse a part that is
not a shape of revolution.

**Lateral shift.** The ball can stand beside the axis instead of over it,
so that its side cuts and not its tip. **Lateral shift** on the Passes tab
moves it that far across the axis: a positive value is the front (machine
-Y, on an A axis about +X), a negative value the back. The heights stay
the radial part. 0, the default, keeps the ball over the axis. A shift
needs a stated axis (the operation's own, or the machine's rotary); with a
fitted axis it is refused, because a fitted axis has no front or back. A
shift that is too large for the ball to reach the part is refused by name.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance radius | 25 above the stock top, read as a ball-center radius about the axis |
| Heights | Retract radius | off: links at the clearance radius |
| Passes | Rotation axis | follows the machine |
| Passes | Lateral shift | 0: the ball stands over the axis |
| Passes | Stepover | Auto: by the scallop law; a stated value is the spacing at the outermost radius of the band |
| Passes | Link style | Lift |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Cusp height | 0.05: the scallop budget between passes |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**Link style.** **Lift**, the default, retracts every pass onto the link
cylinder and steps over. **Spiral** keeps the tool in the cut. On a full
band, where both edges are closed loops that meet within the stepover,
the band is one continuous spiral: it enters on the first edge, turns one
way only, advances one stepover each revolution, and leaves on the second
edge. There is no seam, no link move and no wrap the long way round, so no
sliver is left uncut at a seam. On an open pair, **Spiral** ramps across
the band surface by one stepover each lap; where the surface cannot prove
that crossing safe, the **Lift** hop stands there. **Spiral lap** keeps
that lap-and-ramp pattern, also on a full band. When the band turns on a C
axis whose travel is limited, both spiral styles are refused by name: they
have no retract link at which to unwind the C axis. Use **Lift** there, or
a machine whose C turns without limit.

**Common refusals:** "Rotary Flow needs at least one picked guide chain;
got 0 - pick one helical edge for a full revolution, or the two edges that
bound the band"; "Rotary Flow: the bands between chains ... advance in
opposite directions - pick the guide chains in band order along the
surface";
"Rotary Flow reads its clearance height as a ball-center radius about the
stated ... - raise it"; "Rotary Flow needs a ball-nose tool, ...".

## Rotary Guided

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/guided](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/guided)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-guided" /> }} ![View of passes that run the length of a turned bar, each bent like the picked guide edge that steers it.](../../../operation-paths.svg#RotaryGuided)

**For:** finishing a twisted or fluted part on a continuous 4-axis
rotary, such as a twist drill blank, a twisted bar or a screw whose lead
changes, with passes that run the length of the part. Each pass follows
the twist of the picked guides, so the tool cuts along the flutes, not
across them. Choose it when Rotary Parallel's straight passes cross the
twist at a bad angle, or when the twist changes hand along the part.

**Picks:** one or more edge chains on the Geometry tab: the guides.
Chains that share an end join into one guide, and the Geometry tab names
them **Guide 1**, **Guide 2**, and so on. A face or a point is refused.

**The guides steer; they do not bound.** Unlike Rotary Flow, the guides
do not mark the edges of the area. The passes cover the whole part all
the way round and from end to end along the axis. Between two guides the
twist of each pass blends from one guide to the next. To machine only
part of the length, state an **Axial window**.

- Every pass runs one way along the axis and cuts climb (or
  conventional) the same way. Between passes the tool lifts to the
  retract radius (or the clearance radius) and returns to the start
  side.
- Where the twist changes hand, the passes follow it and the A axis
  reverses there; the notes say at which station.
- A guide that turns back along the axis is refused by name: a pass
  cannot follow it end to end.

**Rotation axis.** As for Rotary Flow: the operation's own stated axis,
else the machine's rotary axis through the work offset, else the axis
fitted to the model. A **Lateral shift** needs a stated axis.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance radius | 25 above the stock top, read as a ball-center radius about the axis |
| Heights | Retract radius | off: links at the clearance radius |
| Passes | Rotation axis | follows the machine |
| Passes | Lateral shift | 0: the ball stands over the axis |
| Passes | Stepover | Auto: by the scallop law; a stated value is the largest distance between neighbouring passes' ball centres, at every station (the passes are spaced unevenly) |
| Passes | Cusp height | 0.05: the scallop budget between passes |
| Passes | Axial window | off: the whole part along the axis; from and to in mm along the axis from the work offset origin |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

The tool stands on the radial from the axis. Lead and lag are not
available on this kind yet; a project that states them is refused by
name, and the Passes tab then shows the two angles so you can set them
to 0.

**Common refusals:** "Rotary Guided machines picked edge chains - pick
them in the Geometry section, ..."; "Rotary Guided needs a ball-nose tool,
..."; "Rotary Guided:
guide chain N turns back along the axis at point ... - pick a guide that
advances one way along the axis"; "Rotary Guided: guide chains N and M
disagree at axial station ... - pick guides that follow one flute, or
guides at different stations"; "Rotary Guided: the ball would cross the
rotation axis at axial station ... - use a smaller ball"; "Rotary Guided:
a lateral shift needs a stated rotation axis ...". On a machine with a
limited rotary travel, a pass that turns past the travel is refused, and
the post is blocked by name.

## Multi-Axis Rough

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-rough" /> }} ![View of roughing levels with tool axes that lean near walls.](../../../operation-paths.svg#MultiAxisRough)

**For:** the 3D Pocket's level-by-level roughing, move for move, with the
spindle posed where a wall or corner needs it and vertical where a floor
does not ask. Choose it over 3D Pocket when the shank or holder would
reach a deep wall at a vertical pose.

**Picks:** none; it roughs around the whole model. Like a whole-model
[3D Pocket](@/guide/operations/operations-3d.md#3d-pocket), it clears
out to the stock outline, including stock far from the silhouette, and
extends across open notch mouths without leaving a tool-radius ridge.
Other parts remain protected by the same checks.

| Tab | Setting | Default |
|---|---|---|
| Heights | Stepdown | 5 |
| Passes | Stepover / Stock to leave | 3 / 0 |
| Passes | Strategy | Auto (Zigzag, Waterline, Adaptive, Offset rings) |
| Passes | Lead / lag / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Tolerance | 0.05 (the verify budget) |
| Lead in / Lead out | Entry | Plunge |

Its refusals are the 3D Pocket's, plus the pose checks above.

## Multi-Axis Deburr

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-deburr" /> }} ![Section of a chamfer tool tilted onto an edge break, with one flank on the chamfer plane.](../../../operation-paths.svg#MultiAxisDeburr)

**For:** the [Deburr](@/guide/operations/operations-3d.md#deburr) edge
break with the tool axis tilted onto each break. One flank of the cone
lies on the chamfer plane, so edges that a vertical cone cannot reach get
the same break.

**Picks:** none; like the Deburr it finds the exposed edges of the model,
with the same edge filters and break size. The stock must be the source
model itself, and the setup can hold no other part: the tilted tool is
checked against this model only.

A closed edge loop that turns toward the tool, such as the mouth of a
window or the rim of a pocket, is cut all the way round in one piece. At
each corner the tool turns where the tip lines of the two edges meet (the
mitre), not at the vertex, so the corner and both ends of each straight
edge get the break.

**Tool:** a chamfer mill. Another tool kind is refused ("Multi-Axis Deburr
lays a cone flank on the break - it needs a chamfer mill, ...").

| Tab | Setting | Default |
|---|---|---|
| Geometry | Break width | 0.5 |
| Geometry | Minimum edge angle | 40 |
| Geometry | Unreachable edges | Skip with note (or Refuse) |
| Passes | Axis mode | 5-axis tilt (or 4-axis rotary, A about X) |
| Passes | Lead / lag / max tilt | 0 / 0 / 30 |
| Passes | Shank and holder guard | Always on |

The tilt cap, the lead and the lag are each limited to 0 to 85 degrees,
and 0 is allowed. A value outside the range is refused by field name,
range and value, for example "max_tilt_deg must be from 0 to 85 degrees
(got 86)". A lean, the difference between lead and lag, above the tilt cap
is refused with the three values. MCP `list_operation_types` states the
range of the three fields.

**Reach.** Here the max tilt is measured from the natural pose of the
edge, and lead minus lag must stay inside it. An edge with no clear pose
inside the max tilt is out of reach: **Skip with note** leaves it and
breaks the others, **Refuse** stops the operation. The cone, shank and
holder are checked against the part on every pose. When edges are exposed
but no pose reaches any of them, the operation is refused with "no pose
reaches the picked edges" (or the exposed edges inside the programmed
window). The message gives the max tilt, the number of segments outside it
and the number blocked by the shank, holder or cone, each with its first
place. Raise **Max tilt**, use Axis5, use a tool that reaches further from
its holder, or break those edges in another setup.
