## #9402 - A pitch that is the width of the block, rounded, is two blocks

**Decided:** Two places of a pattern folder are on one block only when they are still on one block with each pitch 0.0127 mm longer. 0.0127 mm is half a thousandth of an inch, the most that a pitch loses when it is typed in inches with three decimals. The loss of each pitch counts: 1.5748 in is 40 mm, and two pitches of 0.787 in are 40 mm too.

The longer shift is a factor on the shift (`rest::plate::stretch_of`), from the shortest pitch of all the pattern folders that are not suppressed. A folder with no member and a direction with one copy have no pitch. A factor is the same in each frame, so the rule is the same for a tilted tool. Each reader that takes a short shift as the proof of one block has the same factor:

- `in_one_block` in `rest/plate.rs`: the stock that a copy inside the edge sees, and the places of a folder that the program ahead does not have (`rest::others::shown_outside`). A folder of a turned later setup can go along the height of the block, so the height has the factor too: two pitches of 0.5905 in are 30 mm;
- `share_a_point` in `operation/rapid_stack.rs`: the law of the shank and the holder, and the rapids of the whole tool at each copy. It needs a point that is in the two solids with the shift as it is, and one with the longer shift. The first traverse over a block of another folder (`blocks_beside::points`, #9377) asks it too;
- `BehindClip::one_block` in `rest/behind_clip.rs` and `ClippedBlocks::shared` in `operation/rapid_clip.rs`: the block that stands where a later setup in the same hold declares a stock of another size (#9445). There the pitch can be the width of the block that stands, and not the one of the declared stock.

So 1.5748 in and 1.574803 in for 40 mm are two blocks, and 39.9 mm is one plate as before.

The second reader also had a gap that has nothing to do with rounding. Along a tool that is tilted by 45 degrees, two blocks that only touch could share a point by the noise of a sum, also at a pitch of 40 mm exactly. With the longer shift they are clear of each other at each angle.

One reader keeps the shift as it is (`OnePart::is_met_in_its_cut`): can another block stand where an earlier setup cut the first part? A yes holds more there, so a longer shift would hold less than before. The question about the block that stands is asked with the shift as it is there too (`BehindClip::one_block_as_it_is`).

The proof after a cut in an earlier setup (`Solid::meets_itself`) does not change. It asks for a patch that is some millimetres wide in the two parts, so a shift near the width was never one part there.

**Stamp:** a path gets one word more, with the factor, where the factor can change its verdict:

- an upright path (`write_ahead`): where two of its places are on one block with the shift as it is, and on two with the longer one. The question is asked of the box of the setup, and of each block that stands there from an earlier setup (#9445). Only a box of the setup's own has that proof. On a round stock, a stock from a model or a carried stock, each operation that a pattern folder concerns reads Stale one time, and again when the shortest pitch changes. The stamp does not ask the height, so an operation beside a block that stands along the height of the first one reads Stale one time too, at each pitch;
- a path of a tilted tool beside a copy or beside a block of another folder (`stamp_9001::write_shown`): always.

The digest of the program ahead (`rest::prior_digest`) has the first of the two words too, for the stock that a copy reads depends on the factor.

**Why:** the Prime Directive. The drill went at rapid 18 mm under the top of the second block, and the program posted.

**Considered and dropped:**

- 0.01 mm, the example of the issue. A width in inches with three decimals can lose more than that.
- One step of 0.0127 mm for each shift, however many pitches it has. That was the first version of this change, and two pitches of 0.787 in still posted.
- A step for the largest count of a folder. With 1000 copies it is 12.7 mm, and no plate would be one plate.
- A ball of half a step round the shared point, for the tilted tool. A thin sheet has no room for the ball when there are many pitches, and each copy on it would be held.
- A warning and not a refusal. The rapid is in solid stock if two blocks stand there.
- A salt for each operation in a folder. It makes programs out of date whose verdict cannot change.

**Limits:**

- One plate with copies that are nearer than the plate is wide by a step for each pitch, or less, is read as two blocks. A low rapid past its edge is then held. This is on the safe side. The way round is a pitch that is not the width of the plate.
- A second folder with a short pitch makes the factor larger for each folder. That holds more, and never less.
- The comparison of the finished models at two places (`operation/copy_parts.rs`) reads the models and not the stock. It has no factor.
- A pitch that is short by more than that is one plate, also when the user means two blocks. The program cannot know it.
- A grid whose two directions are not along the sides of the block: the longer shift is along the shift itself. Where the two directions cancel each other along one side, the rounding of the two pitches can be larger there than the factor gives.

**Cost to change later:** one number and two words of the stamp. No stored field and no file format changes.
