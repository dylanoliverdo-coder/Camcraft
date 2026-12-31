## #9377 - The first traverse goes over a block that only another folder shows

**Decided:** The first rapid of an operation comes from an unknown X/Y at the clearance height. Its law (`first_traverse`) now also counts the blocks that the operations of the other folders show: those ahead, the later ones of the same setup, those of a later setup that carries the stock on, and those of a setup with its own stock in the same hold (#9431) (`operation/blocks_beside.rs`). The clearance must be over the highest of them along the tool.

- The places come from the list of #9280, #9299 and #9356 (`rest/others.rs`), so the two laws know the same blocks.
- A place that is proved to be on the first block has no block of its own: one plate that holds each slot asks for no higher clearance. For a place that is not proved, the block counts.
- A copy of the operation itself counts in the same way. That the operation cuts at a place is no proof that the place is on the first block. So each place past the first one needs a proof, whoever shows it (`rest::blocks_past_the_first`).
- One plate stays one plate after a cut in an earlier setup. A setup with its own stock in the same hold starts a chain that does not have those cuts. So the proof goes back through it, to the block that was put on the table, and it is the part that each of those cuts left (`rest/on_the_table.rs`). The uncut block is no proof there: a cut can leave parts that are narrower. The declared stock must reach the place too. A place of the setup that the chain starts in is read in that setup, because in a turned one the copies can be above each other. It does not go to the block of an empty setup before the first operation, because the program does not start there.
- Only a cut on a list counts for that proof (`rest/cut_reading.rs`). The columns are read for an upright cut of a tool whose sweep in them is its whole outline. A new kind of operation or of tool is no proof until its author puts it on the list. This list is for this proof only: the other readers of the program ahead need what a cut surely took, which is the other side (`rest/credit.rs`).
- The columns follow no tilted tool and no cutter with a head wider than its neck, and they take a thread tool, a reamer and a counterbore smaller than it is. Such a cut takes off the part all that it can reach: the box round its moves with the tool and the holder, and all over it (`rest/reach_box.rs`). The proof stays for what is left. Without this rule one such cut held a job on one plate at each clearance. A turning tool, a jet, a torch, a wire, an electrode and a cut that turns the work have no such box, and leave no proof. The columns take a turning cut as one strip, so a bar that was turned thin looked like one part. The box is used for this proof only.
- Where only such a cut takes the proof away, and the start is clear without it, the refusal of the post names it, and a way out: the places without a pattern folder. A higher clearance can be past the travel of the machine.
- Where two setups show the same place, each one shows a block of its own, so the strictest of the proofs counts.
- An operation in no folder cuts the first block only. After a cut in an earlier setup, a block of another folder thus has at least the height of the uncut stock that the chain of setups starts with. Where the shape of that stock is not known, the box round it counts.
- A setup in the same hold can declare a stock of another size than the block that stands (#9445). The height of the block of another folder is then the higher of the two: the declared stock and the block that stands. Two places are one block only if the two agree. When the block that stands cannot be read, Generate refuses the operation with the reason.
- A declared round bar of another folder is read at its true round, not at its mesh (#9400), also in a setup that takes the bar from the setup before. The bar of an earlier setup that still stands beside an own stock is read at its mesh plus the error of that mesh, so it is never read too low.
- This is so for an operation in a folder and for one in no folder, for a tilted tool, for a table that can stand at each angle, and for a rotary kind.
- The post holds a start at the exact top of such a block too, or less than 0.002 mm over it, as #9272 and #9330 do for a stock that an earlier setup left. A block on the level of the setup's own stock does not add this step: that height is a choice of the user. Where the work turns, each block has the step.
- Generate and the post read the same function. The post reads it again without a new Generate.
- The places are in the stamp of each kind but a turning one. A copy of the other folder that goes on or off makes the operation out of date. An operation behind such a folder reads Stale one time.
- A block that only a copy of the operation itself shows is in no stamp. Generate and the post read it live, so a saved project does not read Stale for it, and an old path under such a block does not post.
- When the program ahead cannot be read, Generate refuses the operation with the reason.
- Above 400 000 facets for all blocks together, and for a stock of unknown shape, the corners of the box of the stock stand for it. The box is never lower than the stock, so a clear start can be refused there.

**Why:** the Prime Directive. In a setup that is turned a quarter about X, the second block of a row stands 40 mm higher. The program posted with the clearance 30 mm under its top.

**Considered and dropped:**

- To give no place a proof after a cut before an own stock in the same hold. That was the first form of this change. A plate of 600 mm with one hole then asked a tilted tool for a clearance over a plate at each copy, which no machine reaches, and `main` posts that job.
- To count each block only where the path of the operation goes near it. The first rapid can start at each X/Y, so the path does not say where it goes.
- To leave out the places where the operation has a copy of its own, as the rapid law does. That law reads those copies one by one along the path. The first rapid has no path that is known, so a second block was not read there, and the program posted under it.
- To count the box of the blocks always. A tilted block then reads higher than it is.

**Limits:**

- After a turning operation or a rotary one of an earlier setup, no place has a proof, also where the parts are one. The text of the refusal names the way out.
- The rapid law at a copy (#9319) and the program ahead of a copy (#9212) have their own proof of one part, and this change does not touch it. They take a turning cut as one strip too.
- Where a setup before the chain cut the part and its cuts cannot be read back (a carry that is refused, a setup on the way with a new block, an operation with no path), no place has a proof: each copy counts as a block. A clear start can be refused there. A place on the declared box is in no stamp: the post reads it live.
- After an earlier setup, a copy that is higher along the tool has no proof that it is on the first block. It counts as a block, so a clear start can be refused there.
- What was cut from such a block counts as standing.
- An own stock that is declared larger than the block that stands makes each block of another folder as large as that stock. A clear start can be refused there.

**Cost to change later:** one module and one part of the stamp. No stored field and no file format changes.
