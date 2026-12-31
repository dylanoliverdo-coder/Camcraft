## #9556 - A Plasma Profile refuses a broken outline

**What was decided.** A Plasma Profile on a whole DXF profile, or on a picked
layer, is refused when the drawing has an open chain there, or geometry that
the chainer could not chain. The refusal names the profile, the layer, the
place in drawing coordinates and the gap, in the unit of the drawing and in
millimetres. It says how many short pieces import left out at that place.

- A chain that is picked by itself is an open run on purpose and is still cut
  on its line (#1870). It is refused only when import left out short pieces at
  its ends, because the drawing then has no open run there.
- A line that is drawn twice, and a short piece whose loop import keeps
  (#5610), lose nothing. They are not refused.
- `outline_faults` in `camcraft-geometry` finds the faults. The operation only
  decides which of them its source takes, and writes the text.
- A plasma operation whose source is refused gets one more entry in its stamp.
  A program that was cached before this change reads Stale and does not post.
  The stamp of each other operation stays the same.

**Why.** The torch path of an open chain is the line itself. For an outline,
that is half a kerf into the part, and the gate said ok. An outline that
branches was left out of the program without a word.

**Considered and dropped.**

- A larger join tolerance. It moves the limit and does not remove the fault,
  and it can join ends that the drawing keeps apart.
- A bridge over the gap. The program would then hold geometry that nobody drew.
- A note or a warning in place of the refusal. The program would still post.
- A refusal for each rejected piece. It would refuse good drawings (#5610).
- A refusal of a picked closed chain that lies inside a broken outline. A
  picked hole of such a drawing still reads as an outside on the Auto side. A
  test by position would also refuse a good part inside an open or branched
  drawing frame. The refusal text thus does not advise to pick the closed
  chains.

**What it changes for the user.** A drawing with outlines and an open line on
the same layer generated before. Now the user picks the open line by itself, or
puts it on its own layer.

**Cost to change later.** Small. The rule is one call in `resolve_plan` of
`plasma_sketch.rs` and one stamp entry.
