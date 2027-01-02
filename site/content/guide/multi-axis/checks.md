+++
title = "Checks on multi-axis work"
description = "Reach and travel, the tilt tolerance, tool and holder collision, index swing, and what is refused or only warned."
weight = 5
+++

Anything a check flags as unsafe blocks the post. The checks below run for
multi-axis work. Each says what it covers and what it does not.

## Machine check: reach and travel per axis

Before a program posts, the machine check judges the cached moves of every
operation against the mounted machine's file, one sentence per problem. For
tilted and rotary moves it says:

- the move tilts the tool but the machine states no tilting rotary;
- the move commands a rotary letter the machine states no axis for;
- the move turns the A or the B of a machine that has the two, and the
  machine file states no axis for that rotary, or an axis that is not along X
  (for A) or Y (for B): its joint angle is unknown;
- the commanded angle is outside that rotary's travel (it prints the range);
- a lone rotary about X cannot reach the pose, judged through the tool axis;
- a spindle C turn on a machine with no C axis, or outside its travel.

A machine that states no travel for an axis is not checked for it ("the
unstated-limit law"). Check your machine file's numbers against the machine's
manual. If the problem count passes the report cap, the rest is counted.

A travel refusal on an AC machine names the original move of the
program, so you can find it in the toolpath.

## Tilt tolerance

The reach laws treat a tool as upright when its tilt off +Z is within 1e-9
radians (`UPRIGHT_TILT_RAD`), so a move tilted only by float noise (about
1e-10 degrees, as a rotated setup can produce) is judged as upright and does
not raise a false holder collision. A real tilt larger than that
takes the tilted-tool path.

## Shank, holder and fixture collision

Along tilted moves the verifier reads the tool's shank and holder against the
uncut stock and the part, and the fixture bands against the tool, at the
pose of each move. A hit is reported as a shank hit (once per move). Shank
avoid on the 5-axis operations moves the pose off such a hit within the Max
tilt cone before it is reported.

The spindle nose stands on the top of the tool assembly. **Verify** and the
post read it against the stock that stands after the operations before it, on
each move of an operation with an upright tool, where the machine file states
the diameter and the length of the spindle body. A short tool in a deep channel
that is narrower than the nose is refused: "the spindle nose goes ... mm into
the stock that still stands". The copies of a pattern folder are read too, each
at its own place. This read is not made for an operation whose tool
leans or whose part turns. If the nose of such an operation goes near the stock,
the report says "spindle nose not checked against the stock while the tool
cuts". That line is not a pass.

A Rotary Flow on a turning A axis no longer gets a false "spindle housing
strikes a fixture" refusal when the radial pose crosses the equator of the
A line.

## Playback on a work-turning rotary

On a machine with a work-turning rotary (for example a table A), the
simulation playback draws the real kinematics. The part, the stock and
the workholding turn about the stated rotary axis line. The tool stays
upright. Earlier builds drew the tool swung about its own tip. This is a
display change only: no check reads it. The traced stock that the
playback shows in place of the plain stock box turns with the work too, so
the box, the part and the traced cut stock stand in one frame instead of
the stock staying where it was while the part turns.

## Playback on a tilt-head machine

On a tilt-head machine where one rotary carries the other, the post writes
and the travel check judges the joint angles that the tilt chain solves.
The simulation replay reads the same solve: the rotary band and the leg
times use the joint angles, and the transport readout states those angles,
not the A and B letters of the stream. A machine without a tilt chain is
unchanged. This is a display and time estimate only; the posted words do
not change.

## Index swing

Before a work-turning rotary (a table A or B) indexes, the post retracts the
tool to the machine's safe Z. The post gate then checks that the tool tip at
that height clears the radius the stock, parts and workholding that turn
with the rotary sweep about the rotary's line, by a margin of 5 mm. Too
little clearance refuses the post by name.

- It needs the rotary's `nose_to_axis` (the distance from the spindle
  nose to the centreline at safe Z) in the machine file. An unstated or
  invalid value refuses, because the gate cannot show the turn clears.
- It measures the sweep from the setup's pivot: a point of the rotary's
  line (for two rotaries that turn the work, the point where their lines
  meet). A setup states where its WCS origin is from that pivot: the WCS
  origin less the pivot, in mm along the document axes. `[0, 0, 0]` states
  that the origin is on the pivot.
  - **On the setup page.** Click the setup's **Machine** row. Under the
    rotary centerline rows, **WCS origin from the rotary pivot** shows
    `not stated` until the setup states the figure. Tick
    **This setup states its WCS origin from the rotary pivot**: the figure starts at
    X 0, Y 0, Z 0 (the origin on the pivot), and the page says so. Type
    another X, Y or Z in the fields, in the document unit. Each change is
    one undo step, and clearing the box clears the figure. A field refuses
    text that is not a finite number, and a figure past 100000 mm, and
    says why; the figure stays as it was.
  - **Over MCP.** `set_setup_wcs_from_pivot` takes `[x, y, z]`, and `null`
    clears the figure. A coordinate that is not finite or is past
    100000 mm, and a call that changes nothing, are refused.
    `get_rotary_stack` reads the figure back as `stated_wcs_from_pivot`.

  A post with no tool tip control turns the program about the work offset.
  It refuses by name a tilted operation of a setup whose WCS origin is off
  the rotary's line (`WCS origin off the rotary line`): put the WCS origin
  on the line, or correct the figure. An offset along the line only posts.

  The check of the swept work against the mounting face and fixed fixtures
  (below) uses the same pivot. The post refuses a setup that states
  nothing (`rotary pivot not stated`): a reading about the WCS origin can
  be too high or too low when the work zero is on the stock top or on a
  plate.
- It judges a level rotary line (A about X, B about Y). A vertical one
  (C) keeps every height. A leaning line refuses by name.
- It does not apply to a rotary that carries the head (a tilt-head).

The gate also checks the swept work against the rotary's mounting face
and fixed fixtures. The machine's `axis_to_table` states the distance from
the rotary centreline to its mounting face. A collision refuses the post.
An unstated mounting-face height, or fixed steel the radius check cannot
judge, gives a named "not judged" result. Check those clearances yourself;
"not judged" is not a safety pass.

## Refused or only warned

| Condition | Result |
|---|---|
| Tilt on a machine with no tilting rotary | Refused by the machine check and post |
| Rotary angle outside the machine's travel | Refused |
| Tilt outside the selected post's supported indexed or simultaneous modes | Refused by the post; a counted warning blocks the post |
| Index swing clearance too small, or `nose_to_axis` unstated | Refused by name |
| Shank or holder in the part or stock | Warning that blocks the post |
| Stock simulation of a posed program | "Not judged", by name: the column engine cannot judge a tilted tool, so no pass is claimed |
| Swept work against a stated mounting face or a fixed fixture the gate can judge | A collision refuses the post; unknown geometry gives "not judged" |
| Stated spindle body against fixture geometry | A detected collision blocks the post |
| Stated spindle body against the stock, upright tool | A detected collision blocks the post |
| Stated spindle body against the stock, tool that leans or part that turns | Not checked while the tool cuts: "not checked", by name, where the nose goes near the stock |
| Complete machine body against the part and stock | Not checked |
