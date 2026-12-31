## #9447 - A pair whose bar stands in a jaw holds the post

**Decided:** A pair of parallels whose bar reaches past a jaw face by more than the tolerance is a hold (`Level::Hold`, kind "fixture_off_the_stock") that names the pair in its text; the hang word never covers it. The seat step moves the pair to the middle of the jaws, also when the jaws already touch the stock, and re-creates an over-wide pair so the seat button ends the hold. The rule reads the span of the pair: a pair counts while any of its span stands between the jaws, so a pair whose middle is on or past a jaw face is read too.

**Why:** The checks put the bars of a fitted pair at the jaw faces without reading where the bars stand. A pair saved at the old place — its middle on the jaw face, or one micron inside — posts a drill beside the real parallel. The scope of the fix (issue comment 8121425860, section 3, and the decision of the coordinator in comment 8122280131) asks for a hold on the safe side, with the text naming the pair, and a way out: the seat step moves the pair to the middle.

**Considered and dropped:**

- The unfinished outside try of qsmits (fork branch `cand/9447-pair-hold`, commits eaf15376 and 11b396e3): a new file `seat_check_pair.rs` with the rule "right is one of two: each bar against its jaw, or both bars between the jaws and under the stock with top at it". Its rule answers a different question: it would hold a narrow pair in the middle of the vise that carries nothing, and the decided scope lets those pass (row R6). Nothing of it is taken; the scope formulation is implemented in `seat_check_vise.rs` and `seat_check_shims.rs`.
- A note instead of a hold: the scope decides a hold on the safe side; a note does not block the post.
- Requiring the pair to touch both jaws: the scope says a pair need not touch both jaws, and a narrow pair in the middle is normal shop practice (row R6).

**Cost to change later:** The hold reads one field (`jaw`) that `between` computes; the seat step reads the same field. No stored field and no project format changes.

## #9447 rework - the seat refuses two pieces that would stand in one place, and a pair in a jaw holds behind soft jaws too

**Decided:** The seat no longer counts the pairs it must move: it reads the feet of every piece after the seat, and it refuses when two pieces would stand in one place and the seat moves one of the two. The word names the two pieces, and a block is named as a block. The soft-jaw judge holds a pair whose bar stands in the steel of a vise jaw, also behind soft jaws, and names the pair.

**Why:** Two BLOCKERs on the review of the fix: the count of movers refused two short pairs that stand one behind the other along the jaws with the wrong word, and it let a pair move onto a pair that stands right; and the widened read of #9447 lets the soft-jaw judge see a pair whose middle stands past a jaw face, but the judge zeroed the height without reading the `jaw` field, so a pair that the main branch refused posted with no word.

**Considered and dropped:**

- The count of movers: it counts pieces, not places. Two pieces that never meet are refused with the wrong word, and a mover onto a piece that stands right passes.
- Naming only the kind in the refusal: the review asks for the names of the two pieces, and a block must read as a block.

**Cost to change later:** The clash check reads the feet that each piece already computes for its step, and the soft-jaw hold reads the `jaw` field that `between` computes. No stored field and no project format changes.
