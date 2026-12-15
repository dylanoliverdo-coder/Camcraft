## #3372 - The post, the tool tables and the tip-formed tools

**Decided** (by the issue worker; no maintainer ruling was asked for):

- The control compensation refusal is a separate door in
  `tool_gate::tool_problem`, read before the kind fit and before the
  #3368 / #3369 "tip not read yet" refusal. A Control op with a flat or
  ball tipped chamfer mill or a form mill names the compensation reason.
  The text is in `camcraft_tools::tip_post::control_comp_refusal`.
- The #3368 / #3369 refusal stays as it is. It still refuses these tools
  for every operation in every compensation mode, Wear included. "Wear
  stays" therefore means: Wear has no compensation refusal. A Wear op
  with these tools still posts nothing until an operation reads the tip.
- The tool comment writes `<FORM> TIP [D<tip diameter>]` before the
  corner radius, and `FORM <preset>` after it, from three optional PARAMs
  (`ToolTipForm`, `ToolTipDiameter`, `ToolFormPreset`). The tip radius is
  the corner radius that the comment already writes.
- Heidenhain Klartext refuses the three PARAMs by name. Its TOOL DEF
  states only a diameter and a corner radius, and its PARAM list is a
  positive list.
- PathPilot refuses a flat or ball tipped chamfer mill by name. The
  table has no tool type and no tip radius, and the reader rebuilds the
  tool from the description. Its round-trip check now compares the tip
  form too.
- Hurco writes a flat or ball tipped chamfer mill as type 2 (the chamfer
  mill), with `TipRadius` = the corner radius when it is above 0. The
  Hurco reader takes it back as a sharp chamfer mill.
- A form mill stays refused by name in both exports, as before.

**Why:** Lifting the tip refusal for Wear would loosen a safety rule:
no generator reads the tip, so the toolpath of such a tool is the path
of a smaller cutter. The issue text does not order that. Each export
keeps its round-trip rule; where the format holds no place for the tip,
the tool is refused by name and never written as a different cutter.

**Dropped:** Lift the tip refusal for Wear. Write the tip into the
PathPilot description (a change to the reader). Teach the Hurco reader
to take `TipRadius` back on a type 2 tool (this would change the import
of existing files).

**Cost to change:** One condition in `tool_gate::tool_problem`, when an
operation reads the tip. One branch in each export.
