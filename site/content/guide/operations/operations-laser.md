+++
title = "Laser cutting"
description = "The Laser Profile operation: kerf, cut direction, leads, tabs, power, the laser cutter it needs, and the refusals you are most likely to meet."
weight = 8
+++

This page is the reference for **Laser Profile**, the one kind in the
**Laser** group of the [operations](@/guide/operations/_index.md) ribbon.
For the tabs themselves and what a click picks, see that page; for what a
refusal means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min),
times in seconds, power in percent of the laser source's maximum.

Blue shows the operation travel; gray shows the workpiece. The schematic is not a generated NC path and has no scale.

## The machine, the tool and the post

**A laser cutter.** Laser Profile needs a setup whose machine is a laser
cutter (machine kind `laser`, see [Machines](@/guide/check-and-post/machines.md)).

**A laser head.** The tool is a **Laser head**, and its diameter is the
kerf width. The starter catalog has `LZ-KERF-020` (0.2 mm kerf). Another
tool kind is refused ("a laser profile mounts a laser head, not a ... -
its diameter is the kerf width").

**The Grbl 1.1 Laser post.** The shipped machine template
`Grbl laser cutter (template)` (the **Laser cutting** machine mode) names
the post `Grbl 1.1 Laser`, and it is the one post that a laser cutter gets.
For each cut it writes a rapid to the pierce point, a pierce at constant
power (`M3` with a `G4` dwell of the pierce time, none when the pierce
time is 0), then the cut at dynamic power (`M4`), and `M5` before the next
rapid. The S word is the power: full power is S1000 unless you change the
post option `maxPower`. The program header tells you to set `$32=1`
(laser mode) and `$30` to that value on the control before the run.

The post refuses, by name, a section that has no laser power (a milling,
plasma or waterjet path), a machine that is not a laser cutter, a spindle
speed, coolant, **In control** compensation (G41/G42), a cut that changes
Z, a canned cycle and a cut outside the stated travel. A different post on
a laser cutter is refused by name. The stock simulation does not judge
laser removal.

## Laser Profile

{{ <icon name="op-laser-profile" /> }} ![Top view of the beam cutting the hole first from a pierce inside it, then the plate outline from a pierce in the scrap.](../../../operation-paths.svg#LaserProfile)

**For:** cutting parts out of flat
sheet with a laser beam: one through-cut per contour, with the kerf offset
to the waste side, leads that start in the scrap, and holes cut before the
outline that frees the part. The cut follows the same rules as the
[Waterjet Profile](@/guide/operations/operations-waterjet.md).

**Picks:** the closed contours and open runs to cut, on the Geometry tab.
Without picks it cuts the through-silhouette of the model. A whole placed
DXF profile also works as the source: every chain of the sketch is read
through its placement, the kerf stands on the waste side (outside the
outline, inside a hole), and the holes are cut first. A ring that is not
valid is refused by name.

**A drawing with open lines:** a whole DXF profile, or a layer, with an open
line is refused with the place of the gap, because an outline with a gap would
be cut into the part. To cut a slit or to mark a line inside a part without holes,
pick each open run by itself, and pick the outline of the part. The line must not
touch the outline. A hole needs the
outline round it in the picks: the side of the kerf comes from the rings that are
cut.

A picked ring is also refused while its drawing has an open contour, because
the side of the kerf is not sure then. There is one exception: each open run of
the drawing is picked by itself and stands fully inside the ring, as slits in a
part do. A laser profile has no side for one ring. Thus close the gap, or cut the
ring from a drawing without the open lines. This includes a part that has holes
and slits, or holes and bend lines, in one drawing. Take out only lines that are no
part of an outline.

**A closed frame round the part turns the sides round:** a sheet frame, or an
outline that is drawn twice. The outline is then cut inside and the holes outside,
and the part is too small. Take each line of the frame out of the drawing: a border
is often two rectangles. Do not pick it, and
do not cut the whole profile while it is there. With the picks of the outline and
the holes the job is refused, but the whole profile, or the holes alone, is cut
with no word.

A ring in an [outline that is only a hatch](@/guide/operations/operations-2d.md#dxf-profiles)
is refused too, also when the whole profile is cut. Draw each outline of the part
as lines and delete the `HATCH`.

| Tab | Setting | Default |
|---|---|---|
| Geometry | Kerf width | Laser head: the laser head's diameter |
| Geometry | Compensation | In computer (offset path); or In control (G41/G42) |
| Geometry | Direction | Outer CW, holes CCW; or Reversed: outer CCW, holes CW |
| Geometry | Open run side | On the centre line |
| Geometry | Send arcs as lines | off (line tolerance 0.01 when on) |
| Heights | Clearance (beam off) / Top of sheet / Bottom of sheet | from the setup |
| Passes | Hold with tabs | off |
| Lead in / Lead out | Lead shape | Arc |
| Lead in / Lead out | Lead-in length / Lead-out length | 2 / 1 |
| Feeds | Cut feed | 600 |
| Feeds | Power | 50 % |
| Feeds | Pierce time | 0.5 |

**Kerf.** The path is the beam centre: each cutting move stands half the
kerf off the part on the waste side. One through-cut is made at the sheet
top; there are no depth steps.

**Tabs.** **Hold with tabs** leaves uncut gaps of **Tab width** that hold
a part in the sheet. **Automatic tabs** lays a count of tabs, or a tab
each spacing, evenly around each outer contour, clear of sharp corners.
With a spacing, no cut between two tabs is longer than the spacing: if a
tab must move off a corner, CamCraft adds one more tab.
A tab position holds the contour nearest its X, Y. A contour override
gives the contour nearest its point its own automatic tabs, or none.
**Suppress an automatic tab** (Passes tab) leaves out the automatic tab
nearest a point you give, within the tab width plus the kerf radius; the
other tabs keep their places. A point that names no automatic tab, or two
points that name the same one, are refused by name. MCP `edit_operation`
sets the list with `{"tabs": {"suppress": [[x, y]]}}`.
**Automatic tabs start offset** (Passes tab) moves the first automatic
tab of each contour this far along its cut from the middle of its longest
edge; the others follow, the count stays, and the offset wraps around the
contour. 0 (the default) lays the tabs where they always were. MCP
`edit_operation` sets it with `{"tabs": {"start_offset": 10}}`.

**Corner loops and overcut.** As on [Plasma Profile](@/guide/operations/operations-plasma.md),
an outside corner that turns the cut by a stated angle or more can get a
triangle or arc loop in the scrap, and **overcut** cuts each closed contour on
past its start. They are set through MCP (`corner_loops` and `overcut`), are
refused with **In control** compensation, and are judged against the part
and its neighbours with the kerf. A loop with no room is shortened, or
refused by name.

**Power.** The power is a percent of the source's maximum: more than 0
and at most 100. The page names a power out of that range, and the
command refuses it.

**Feeds.** State the power and the feed for the material and the sheet
thickness from the source's cut data. The defaults are only a start.

**Common refusals:** "laser profile: no contour to cut"; "laser profile:
the power must be more than 0 and at most 100 % of the source's maximum
(it is ...)"; "laser profile: the kerf width must be a positive number
(it is ...)"; "laser profile: the sheet's bottom (...) stands above its
top (...)".
