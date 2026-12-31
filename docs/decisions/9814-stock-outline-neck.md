## #9814 - A Trace or an Engrave of the outline of the stock is judged against the standing stock

**Decided:** The centre of the tool rides on the outline of the stock, and the cutter goes into the block as in a slot. The laws (c), (c4) and (c5) now read such an operation (`Mode::Engrave`). They did not read it before, and no other law did.

- A new mode, `Mode::Mark`, keeps the old behaviour. `generate.rs` gives it to a Trace or an Engrave of a drawn sketch, and to one of a part in a setup with no stock. The mark law (`mark_law.rs`) alone judges the tool there, and its answers do not change. For a part with a stock, see the entry of #9822 below.
- `Mode::Engrave` is the strict one. A caller that does not know the new mode gets the stricter answer.
- In `Mode::Engrave`, law (c) reads all material outside the region as stock and not as the part. The region is only the line that the tool follows. Without this, a clear mark beside a wall of a cast stock was refused: a finding on the part is not read again against the solids. The parts that stand in the stock keep the mark law.

**Why:** The Prime Directive. A Trace 22 mm deep on 8 mm of flute posted with 14 mm of the neck in the block.

**What is out of date:** A Trace or an Engrave of the stock, or of a pick on the stock, whose shank or holder can go under the top of that stock (`stamp_9814.rs`, the heights of #9000). An operation that is read at the copies of a pattern folder, or beside a block of another folder, is always made again: that block can stand higher along the tool (#9342). It is made again one time. No other stamp moves. An operation with a clear path is made again too, because the stamp does not know the path.

- Where the setup takes a round from the setup before, no height is asked: each such operation with a shank, a neck or a holder is made again one time. The height test reads the top of the mesh, and that is up to 0.72 mm under the true top of a 300 mm bar that lies on its side (#9412). The laws read the true top, so an old path with the neck between the two read `Ok` and posted. The order is https://github.com/NeoTech/Camcraft/pull/9831#issuecomment-8194509502.

**Considered and dropped:**

- A flag in `VerifyContext` beside the mode. The mode is already the place that says which laws a path answers to, and a flag that a caller forgets is silent.
- To judge a Trace or an Engrave of a sketch too. It mixes this change with #9148, where a clear mark is refused.
- To compare with the true top of a carried round in the stamp. It keeps the stamp of a few clear paths, and it is a second reader of the round that must stay equal to the one of `generate`.
- To run the mark law against the outline of the stock. Its budget is never more than the cutter radius, so it would refuse each deeper cut round the block that posts today and is clear.

**Limits:** The laws read a stock mesh again only if each of its shells is closed and turned outward. In another mesh a finding stays, on the safe side.

**Cost to change later:** one enum value, one line in `generate.rs` and one word in the stamp. No stored field and no file format changes.

## #9822 - A Trace or an Engrave of a part is judged against the raw stock over the part

**Decided:** The laws (c), (c4) and (c5) read the neck, the shank and the holder of a Trace or an Engrave of a face or an edge of a part against the standing stock, as they do for a 2D Chamfer. The mark law stays beside them: it judges the depth of the mark and the tool against the part.

- `generate.rs` gives `Mode::Engrave` to such an operation when its setup has a stock, and `Mode::Mark` when it has none. A sketch keeps `Mode::Mark`: #9148 is the open question there.
- The rule is that of the coordinator: https://github.com/NeoTech/Camcraft/issues/9822#issuecomment-8178620709.
- The re-read of a finding against the stock solids now takes a stock of more than one shell. Each shell must be closed and turned outward (`closed_shells`). Without this, a clear mark beside a wall of a finished part of two bodies was refused. The change removes only findings that the solids disprove, and it holds for each operation that the kerf law reads.

**Why:** The Prime Directive. A Trace 23 mm deep on 8 mm of flute posted with the neck in 15 mm of raw stock.

**What is out of date:** A Trace or an Engrave of a part in a setup with a stock, whose shank or holder can go under the top of that stock. An edge follow takes its depth from its edge and not from Bottom, so each one is made again. It is made again one time, also if its path is clear.

**Considered and dropped:**

- To run the mark law against the raw stock over a part. It does not read what the levels before cut away, so it refuses levels of 5 mm that are clear.
- To salt each Trace and each Engrave. A part with no stock, a sketch, and a mark whose flutes reach over the stock would be made again for nothing.

**Limits:** On a tilted plane no operation reads what the program ahead cut, so a neck is held there after a Face too, as that of a 2D Chamfer is. A tilted Trace or Engrave of the stock outline is judged on the declared stock, so a Face that faced the side away does not clear the neck and such a job is held even after that Face - it is lost on a tilted plane; the path note names this limit, and a longer flute or running the outline upright is the way through (#10008).

**Cost to change later:** one condition in `generate.rs` and one in the stamp. No stored field and no file format changes.
