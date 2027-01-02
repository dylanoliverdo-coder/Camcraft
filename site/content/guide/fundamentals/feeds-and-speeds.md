+++
title = "Feeds and speeds"
description = "Surface speed, chip load, engagement and chip thinning, and where CamCraft stores and limits them."
weight = 1
+++

Feeds and speeds are the two numbers that decide whether a cut is fast,
clean and survivable: how fast the tool spins, and how fast it moves.

## The principles

**Surface speed** is how fast the cutting edge travels through the material
at the tool's outer diameter. It depends on the work material and the tool
material, not on the tool size. **Chip load** (feed per tooth, `fz`) is how
much material each flute takes per revolution. Too little rubs instead of
cutting and wears the edge; too much overloads it.

The two formulas that turn them into machine settings:

- spindle speed: `n = Vc x 1000 / (pi x D)`, with `Vc` in m/min, `D` in mm and
  `n` in rpm (in inch units, `n = Vc x 12 / (pi x D)` with `Vc` in feet per
  minute and `D` in inches);
- feed rate: `vf = fz x z x n`, with `z` the number of flutes.

**Engagement.** Radial engagement (`ae`, the stepover) is how much of the
diameter is in the cut sideways; axial engagement (`ap`, the stepdown) is how
deep. Heavy axial depth with light radial engagement is the usual way to use
the full flute length.

**Chip thinning.** When the radial engagement is less than half the
diameter, each flute leaves the cut before it has taken a full-thickness
chip. The real chip is thinner than `fz`. For a square-shouldered cut the
ratio is `2 x sqrt(r - r^2)`, with `r = ae / D`. To keep the intended chip
thickness at light stepovers, raise the programmed feed by the inverse of that
ratio. The compensation has a limit: at very light stepovers the factor runs
away, so it is held.

**Plunge and ramp feeds.** Plunging loads the tool axially, where an end mill
is weakest and chips cannot escape, so plunge feed is much lower than cutting
feed. A ramp or helix entry spreads the descent over a longer path.

**Reading the cut.** A steady, even sound is right. A scream or chatter means
speed or engagement is wrong. Chips should come off as clean, uniformly
coloured curls. Blue or dark chips in steel, or melted, welded chips in
aluminium, mean too much heat for the feed. These are cues for the first
cuts, not numbers.

**A less rigid machine** needs less engagement and a lower feed before it
needs a lower speed. Lighter radial engagement is usually the first change.

## What CamCraft does

On an operation's **Feeds** tab:

- **Spindle speed** is the speed that the program gets. "(tool)" behind the
  number says that it is the one of the tool for the material of the stock. A
  number that you type is for this operation only, and its feed stays as it
  is; **Clear** goes back to the speed of the tool. To change that one, use
  the tool library. Click **rpm** beside the number to type a surface speed: m/min
  in a millimetre document, surface feet per minute (SFM) in an inch one.
- **Feed** and **Plunge feed** are separate numbers on the operation.
- A new milling operation takes its feed from its tool: the cutting-data row for
  the material of the stock, else the feed that the tool states, 1200 mm/min at
  most. The plunge feed is a quarter of the feed, 300 mm/min at most. When the
  tool or the material changes, the two change too. A feed that you type stays,
  unless the new tool has a row for the material: then the feed is that of the
  row. A feed that a row has lowered does not go up again until the tool has a row
  for the new material. When the tool states no feed, the operation runs 1200 and 300
  and a warning says it. When the tool (or its row for the material) states less than
  10 mm/min, the program does not post until you type the feed and the plunge feed of
  the operation; until then the page shows the start values. A Face runs a feed of less
  than 10 too. A Slot Undercut runs 1200 at most, also with a row. A Drill and a Thread take
  the full feed of the tool. One line in **Cutting data** says where the values
  come from; click it to see the stock, which states the material.
- When a tool has no values for the material, the operation page and
  **Issues** say it.
- **Climb milling** is a check box (see
  [Toolpath strategy](@/guide/fundamentals/toolpath-strategy.md)).
- The **Cutting data** group shows the tool's edge material (HSS or carbide)
  and flute count. With these and the material of the stock stated,
  **Suggested** shows a starting rpm and feed from the formulas above.
  **Use suggestion** gives them to this operation only. **Save in the tool**
  writes them in the row of the tool for the material of the stock, as you can
  do in the tool library: each operation on it in that material that has no
  speed of its own runs the speed. Each click is one undoable step. A Drill, a
  Thread and a turning operation have the one button **Apply suggestion**.
- `camcraft-tools speeds` refuses a tool diameter that is zero, negative,
  not finite or above 1000 mm, and a diameter so small that the spindle
  speed or the feed overflows. It prints no figure then. The refusal names
  the tool material and the diameter. The command takes a diameter above 0
  and up to 1000 mm. The tool library's **Suggest feeds and speeds** also
  refuses a diameter that is not above zero.
- The suggestion's numbers come from a small built-in table of workpiece
  groups, including metals, plastics and wood-based router materials, with
  conservative starting values. They are a starting point, not a limit.
  The suggestion keeps to the spindle limit of the setup's machine. With
  no machine mounted, it keeps to the limit of the default machine file,
  which is the one the post checks the setup against, so the suggested
  rpm posts. The notes then say so ("no machine is mounted on this setup:
  the post checks it against the default machine file").
  The table does not speak for every tool kind: it says so by name when it
  cannot suggest.
- Chip thinning compensation is applied only where the operation states an
  optimal engagement load. Adaptive clearing does.
- Lathe tools can state a constant surface speed and a feed per revolution;
  the post then writes constant surface speed with a maximum-rpm clamp.

**Limits CamCraft enforces.** The suggestion is clamped to the mounted
machine's stated spindle range and feed ceiling, and each clamp is named
in the suggestion. Independently, the program gate refuses to post an
operation whose tool runs above or below the machine's stated rpm, and one
whose estimated spindle power exceeds the machine's stated power (only when
the machine, material, flutes and engagement are all stated; CamCraft makes no
claim from an unstated number).

A setup that turns the workpiece can also state a **workholding rpm limit**
(the chuck or collet rating). Under constant surface speed the rpm ceiling
becomes the lowest of the machine's, the tool's and the workholding's.
Under constant rpm, an operation over that limit is refused by name, not
capped, because the cut was planned at that speed. This includes
part-in-spindle turning on a mill, which requires the collet rating.
Ordinary milling does not turn the workpiece. See
[Setups](@/guide/set-up/setups.md) and
[Workholding](@/guide/set-up/workholding.md).

CamCraft does not measure sound or chip colour and does not model machine
rigidity. The first cut is where you learn whether the numbers fit.
