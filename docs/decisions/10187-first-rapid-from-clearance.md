## #10187 - The first rapid is judged as the post sends it

**Decided.** The laws of the stock read the first rapid of a path from the clearance height down to its end. A path can open with a rapid of no length at its Retract height. The post writes the end of a move alone, so the machine comes down to that point from the clearance height, at rapid. The laws read a move of no length and found nothing: law (d) saw no way down, and law (d7) saw a way out along the tool. Now `verify::posted_start` gives the laws a copy of the path with that way down in it.

**Why.** The wrong part was the input, not a law. With the true motion, each law that already exists names the rapid. One copy goes to the verifier and to each re-read after it (the dive proof, the solids of the stock, the clearance re-read, the copies of a pattern folder, the skin on a wall). So a finding and its proof of air read the same motion.

**Choices.**

1. **The motion is corrected, not the laws.** *Dropped:* the two changes of one line in the issue (`h > 0.0` in `withdraws`, `|| i == 0` in law (d)). They name the rapid, but the laws then still read a move of no length: metal between the clearance height and the tip is not looked at.
2. **The path does not change.** No stored path, no picture and no posted block moves. *Dropped:* to start the path of the Multi-Axis Contour at its clearance. Then only this operation is repaired, and each cached path of it changes. #9585 dropped the same thing for a Drill.
3. **One place for each operation** whose post goes to the clearance height first (`first_traverse::answers`), upright and on a 3+2 plane.
4. **A leaning first rapid is left to the law of the leaning tool.** Law (d) reads a rapid down as an upright disc under the highest point of the stock, and the re-read against the true shape of the raw stock is for an upright tool only. So a right job in a channel of the raw stock was held. Law (d7) reads the tool as it leans, against the raw stock, the program ahead and a carried stock, and it has the last word on move 0. A stock of unknown shape stands whole for it, so nothing is dropped without a second reading. *Dropped:* the same for each leaning rapid down. That changes findings that `main` gives today.
5. **A first rapid that goes across under the clearance height stays as the path states it.** The laws read it at its lowest height along its whole length, which is stricter.
6. **Stale stamp `first-rapid-from-the-clearance-10187`** for a Multi-Axis Contour with a Retract and for a cross drill, which stands beside the work at the height of its hole. Such a saved operation is checked again one time. The other milling and hole operations that were run open at their clearance.
7. **A first rapid with a coordinate that is not finite stays as the path states it**, at its start and at its end. The copy writes a new start height. With a start height of NaN or minus infinity it wrote a good number over a bad one, and the finding "non-finite coordinate" of `main` was lost. *Dropped:* the comparison turned round (`!(z < height)`). It stops NaN and not minus infinity. *Dropped:* a guard on the whole move. The non-finite law does not read the feed or the C angle, so a way down into stock with a bad one of these would then not be judged.

**Known limits.**

- The rotary operations (`Mode::Rotary`) also open under their clearance height. They are not in this change: their stock turns, and laws of their own read their opening (#2965, #9914, #9993).
- The laws of the fixtures read the path as it is stated. The end of the first rapid is judged there, the way down to it is not. The review of this change ran it: a clamp over the tip of the leaning tool is hit with no finding, before and after this change (#10260).
- A leaning first pose at the clearance height itself, on the stock top, goes into stock with no finding, before and after this change (#10261).
- On a 3+2 plane the change has no effect today: the two operations of choice 6 have no plane tilt. It is a guard for a later operation.
- The way down is read along Z of the part, as the post with tool centre control sends it. On a machine whose table alone turns, the last part of the way is along the tool. The place at its end is the same.
- A cross drill whose first rapid goes across is read as its path states it, as before (choice 5).
- The way down of a Slot Undercut is in its path, so this change does not touch it. No law names it in uncut stock: #10218.
- A slot of an **earlier setup** is not seen in a carried stock (#10114), so a first rapid in the air of such a slot is held. The way round is a Retract over the stock.

**Cost to change later.** Low: one function in `camcraft-sim`, one gate in `first_traverse.rs`, the calls in `generate.rs`, one stamp.
