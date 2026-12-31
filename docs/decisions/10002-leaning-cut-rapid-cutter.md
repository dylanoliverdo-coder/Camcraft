## #10002 - A rapid after a leaning cut

**Decided.** Laws (d) and (d6) read each earlier cut as an upright disc: all metal over the line of the tip is gone. A leaning tool leaves the metal on the side that it leans away from. A later rapid went through that metal with no finding, and the program posted. #9395 brought the flutes of the **leaning** rapids into law (d7), against the place that each leaning cut really took. This change gives the same law the **upright** rapids after a leaning cut. The flutes are thus read in one place.

**Why.** The order on PR #10055 asks for one law and not a second pass beside it. The first version of this PR was such a pass (`rapid_stack_lean_cutter.rs`), written before #9395 was on `main`.

**Choices.**

1. **One law.** `leaning_stack_suspects` also takes each rapid after the first leaning cut of the path. *Dropped:* the separate pass and its own shapes of the tip.
2. **An upright rapid is read only for the metal that the discs hide** (`Rapid::discs`). A point is left to laws (d) and (d6) in two cases: the discs of the earlier cuts leave metal over the bare height of the tool, or no leaning cut hides metal there, so that the two readings are of the same metal. The first version of the one law read all metal, and it named a clear rapid over a lying bar, far from each leaning cut. The doubt rule of #9812 reads the metal under the discs, so it can find nothing on an upright rapid. It is not run there, to save time.
   - *Repaired after the pre-reads.* The first condition used the height less the model excess. Law (d) uses the bare height. So from the floor of a leaning cut up to the excess no law read an upright rapid, and it went through solid metal with no finding.
   - *Dropped:* the first condition alone. With it, the excess names a right rapid that is close over the floor of an upright cut or over the crown of a lying bar.
   - *Dropped:* the second condition alone. It reads again what law (d) names, and one random job was named at a distance of 0.000 mm.
3. **A long upright rapid is read in pieces of 2000 mm and in parts of 128 bands,** so that its length alone is no reason to name it. At most 16 pieces: 32 m.
4. **The one true solid of a carried stock stands, not the box round it,** when no grid of the program ahead is there. Its mesh error is added to the tool. *Dropped:* two or more solids, and copies of a pattern folder: these keep the box.
5. **Stale stamp `leaning-cut-rapid-cutter-10002`,** with the scope of #9056. Saved leaning operations are checked again one time.

**Known limits, all on the safe side: the post is refused.**

- A cut of an **earlier setup** is not seen in a carried stock, because that stock has no sure grid. A low rapid in the air of such a slot is named (#10114).
- A raw stock whose **chord is not known** (its source model is deleted) stands whole up to the stock top. A low rapid in a channel of it is named.
- A **leaning** rapid that goes back through a turning cut can be named (the limit that #9395 records). The first version of this PR did not name three such cases, and its tests for them are gone.
- Over the metal that a leaning cut left, a rapid is named up to the model excess over that metal. The true stock can stand there. For a round of 100 mm in a carried stock that is 0.24 mm.
- A rapid of more than 2048 mm that **turns** or **leans** on its way is named under the stock top, also in air. The way round is to turn in place and then go upright.

The way round for each one without its own: a Retract over the stock, or, for the first one, the operation in the setup that cut the slot. *Dropped:* no finding where the air is not proved. That brings the silent miss back.

**Not seen.** A sliver between the lines of the lattice, as for all of law (d7).

**Cost to change later.** Low: one filter and one field in law (d7), one branch in `crates/app/src/operation/rapid_stack.rs`, one stamp.
