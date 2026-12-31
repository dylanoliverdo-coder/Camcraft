+++
title = "Machines, kinematics and TCP"
description = "Table-table, head-head and tilt-head machines, which axis limits apply, and what each post does with tilted moves."
weight = 1
+++

## What a machine file tells CamCraft

The machine file's `parts` tree states every axis in the order it moves. A
rotary part carries an `axis` direction (the line it turns about), a
`travel` in degrees, and the parts below it. Three things follow from it:

- **Does the machine tilt the tool?** CamCraft answers this geometrically. A
  machine can tilt if some rotary states a direction that is not the Z
  column. A C table (axis along Z) tilts nothing. A rotary with no stated
  direction counts as tilting nothing: capability is claimed, never assumed.
- **Does the rotary turn the work or the tool?** A rotary with the head
  below it in the tree turns the tool; one without turns the work. The
  [index-swing check](@/guide/multi-axis/checks.md) applies only to work-turning
  rotaries.
- **Which limits apply?** Each rotary's travel is judged per move, and the
  linear axes are judged against their own strokes.

## Table, head and tilt-head machines

- **Table-table or table-only (a trunnion or a 4th-axis table).** The rotary
  turns the work. The shipped `doosan-dnm.mch`,
  `tormach-770mx-microarc4.mch` and `haas-vf2-hrt210.mch` each have
  one A table about X. The example trunnion `ac-trunnion-mach4.mch`
  has A about X carrying a C platter; its numbers are invented.
  The part sits on the rotary, so the work offset must lie on the rotary's
  centreline (see [Indexed work](@/guide/multi-axis/indexed.md)).
- **Head-head or tilt-head.** The rotaries carry the spindle, so the part
  stays still. `tilthead.mch` is this: A about X, then B about Y, then the
  head, each limited to -120..120 degrees.
- **Mill-turn (live tooling).** `millturn.mch` has a C axis about Z. It is a spindle
  rotary for live-tool and rotary work, not a tilt.

Why it matters:

- **Reach.** The machine check judges the resolved rotary angles against
  their travels and the linear moves against their strokes.
- **Which limits apply.** A machine whose only rotary is about X is judged
  through the tool axis: a stated pose such as A0 B180 reads as its A180.
  For a supported A-about-X and B-about-Y chain, CamCraft solves the joint
  angles in the order the machine file states. The post, travel check and
  playback use that same solution.
- **Singularities and branch changes.** The supported A/B solver keeps the
  previous joint state and refuses a cutting move that requires a branch
  flip. This is not a model of every control's rotary dynamics. Prove the
  program in the control's simulation and check the actual machine limits.

## TCP, RTCP and no TCP

TCP (also called RTCP or TCPM) is the control's mode where the programmed
point is the tool tip, and the control moves the linear axes to keep the tip
on the path while the rotaries turn. Without it, the program has to contain
the compensating linear moves. `tormach.cps` and `haas.cps` compute those
for an A table about X. `mach4.cps` supports indexed AC trunnion work;
it refuses simultaneous rotary motion.

The post reads `machine.rtcp` from the machine file (true when a rotary
states a direction off Z) and does the following:

| Post | Tilted moves |
|---|---|
| `fanuc.cps` | With `machine.rtcp` true, arms `G43.4 H<tool>` once per tool and writes the rotary words, modally. Refuses (counted warning, post blocked) a tilt on a machine with no tilting rotary, a letter the machine states no rotary for, a tilt inside a canned-cycle group, and a lone rotary stated along -X. |
| `doosan-dnm.cps` | The same `G43.4` path when `machine.rtcp` is true. When it is false, the post refuses each tilted move by name: it does not turn the positions with the part. An upright operation posts, and needs rotary clamp and unclamp codes declared by the machine or post options when it states its A0. |
| `tormach.cps` | No TCP. A table about X is indexed between operations; an A that turns inside an operation is written in `G93` with the X Y Z moves that the post computes. See [Indexed work](@/guide/multi-axis/indexed.md) and [Continuous 4-axis](@/guide/multi-axis/continuous-4-axis.md). |
| `haas.cps` | No TCP. An A table about X is indexed between operations; an A that turns inside an operation is written in `G93` with the X Y Z moves that the post computes; any other tilt is refused. See [Indexed work](@/guide/multi-axis/indexed.md) and [Continuous 4-axis](@/guide/multi-axis/continuous-4-axis.md). |
| `mach4.cps` | No TCP. Indexes an AC table-table trunnion with measured pivot data. Refuses simultaneous rotary motion. |
| `heidenhain.cps`, `mazak.cps`, `sinumerik.cps` | Refuse every tilted move: these posts have no RTCP output. |
| `carvera.cps` | Refuses every tilted move: the post is 3-axis. |
| `fanuc-lathe.cps`, `tormach-lathe.cps` | Lathe posts; `fanuc-lathe.cps` handles C-axis live-tool sections, and refuses A/B words. |

A refused tilt is a counted warning that blocks the post, so it cannot slip
into a file silently.

The posts that write for a rotary table (`haas.cps`, `tormach.cps`,
`linuxcnc.cps`, `grbl.cps`, `fluidnc.cps`, `grblhal.cps`, `mach4.cps`) refuse
a tilt that the head makes: the part stands still there, and these posts
write the positions of a part that turned. The refusal names the axis and
the posts for a tilting head, `fanuc.cps` and `doosan-dnm.cps`. These two
need a control with tool tip control (RTCP). An operation with no tilt posts
as before.

A project from an older version can hold a machine that does not state if a
rotary turns the part or tilts the head. The same posts refuse a tilt on that
machine, because the two cases need different positions. Load the machine
again, or state it on the machine page.

### When your control has no TCP

Use a post that supports the machine's actual configuration. Without TCP,
`tormach.cps` and `haas.cps` support continuous A-about-X work, while
`mach4.cps` supports indexed AC work only. Do not extend those modes to
another rotary layout.

`doosan-dnm.cps` and `fanuc.cps` tilt under `G43.4` only. On a machine
whose file states `controller.rtcp` as `false`, they refuse the operation
by name and write no program. Set `controller.rtcp` to `true` only when
the control has that function. Check the selected post's requirements
before using its output.
