## #4967 - The rest leg cuts with the tip that the level fit reads

**Decided.** The rest-roughing leg of 3D Pocket subtracts its moves with the corner radius of
`Pocket3DParams` (`links.approach.tool_corner`). The app fills that value from
`verify::Cutter::judged`. A new `Stock::subtract_tip` cuts a ball or a bull nose. A corner of 0 is
the flat call as before, so a flat end keeps its moves.

**Why.** A flat sweep counts as cut the cusps and the round floor corner that a ball leaves. The
rest ladder then does not go to them, and its report reads less rest than there is.

**Effect.** A rest-roughing path with a ball or a bull nose can have more rest moves than before.

**Flute shorter than the corner (#4976).** The sweep takes the whole corner arc. Over the flute
this takes less material than the body of the tool occupies, so the rest read does not go low.
Dropped: a flute-length cut in the sweep.

**The note.** Multi-Axis Rough and Rotary Offset rewrite the first words of the shared ladder's
note after the ladder returns. Dropped: an operation name in `Pocket3DParams`, which each
constructor of the struct would have to set. The UI matches the words after the name
(`SKIPPED_WORDS`).

**Found by the pin.** The 5-axis stamp built a new path without the ladder's notes. Multi-Axis
Rough thus showed no skipped-levels note and no entry note at all. `multiaxis_rough_prev` now keeps
the ladder's notes. Dropped: a change in `stamp_axes`, which other operations use.

**After the merge of main (2026-12-12).** Main fixed the same gap two times: #6181 makes the stamp
keep the base notes, and #6124 prepends them again in `multiaxis_rough_prev`. Thus Multi-Axis
Rough showed each ladder note twice, and the pin read two skipped-levels notes. Chosen: the copy
of the stamp only (#6181), because it covers each operation that stamps. Dropped: the copy in
`multiaxis_rough_prev`. The refusal of #6124 (`open_side::uncut_beside`) finds its note with one
copy too.

**Not changed.** `optimize_feed` and the point of a drill or a taper tool still read a flat end.
The level fit reads no tip cone, so this change does not add one.

**Cost to change.** Small: one parameter of `subtract_upright` and one helper for the note.
