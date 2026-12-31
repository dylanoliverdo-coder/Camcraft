## #9809 - At a copy, the part that an earlier setup cut is the proof, also behind an own stock

**Decided:** Two readings ask if a copy of a pattern folder stands on the first part: the program ahead (#9212, `rest/copies.rs`) and the rapids and the feeds at a copy (#9319, `operation/rapid_copies.rs`). The two now take the proof of the first traverse (#9377, `rest/on_the_table.rs`).

- A setup with its own stock in the same hold starts a chain without the cuts of the setups before it. The uncut shape of that stock was the proof. A bar that Setup1 had cut from 60 mm to 40 mm thus counted as one bar with a copy 45 mm beside it, and a low rapid through the second bar posted with no warning. Now the proof goes back through those cuts, to the block that was put on the table.
- Where each cut of those setups stays 0.1 mm or more over the bottom of an upright box, the bottom still has the whole size of the box, so the uncut box is the proof as before, if each place is on the level of the first one. Such a job keeps its verdict and its stamp. Without this rule a 4 mm slot in Setup1 held right jobs and made paths out of date.
- The cut part is one more proof, and takes the place of none. The stock that the setup declares, and the own chain of the operation, must agree as before: that stock can be smaller than the block of the setup before. So no place that was held gets free.
- Only a cut on the list of `rest/cut_reading.rs` counts, also for a carried stock. After each other one there is no proof, and a copy counts as a block of its own. In a carried stock the reach of a tool is a proof only where these two readings had one before: so for a reamer or a tap, and not for a tilted tool or a T-slot cutter. A job that they held stays held. The moves of such a cut stay in the count of all moves: with more than 1,000,000 together there is no proof.
- A place that another folder shows on the declared box was known as "on the first block". It is asked now, if a setup before the chain cut the part.
- A place that the cut part does not prove has the block that was put on the table, uncut and with its full height. It does not matter what made the stock of the setup lower: an own stock, a carried one, a face, a probe, or a stock of another folder. One function answers what stands there and how high (`operation/stands_there.rs`, `uncut_blocks`). Its readers are:

  | Reader | Where |
  |---|---|
  | The rapids of the whole tool at each copy | `rapid_copies.rs`, `stands_there.rs` |
  | The feeds straight down of a tool that does not cut at its centre | `plunge_copies.rs` |
  | The shank and the holder on a feed | `feed_copies.rs` |
  | The first traverse of an operation | `blocks_beside.rs` |

- Behind a carried stock the four had that block, and only the first traverse had its height too. The other three took the stock top of the first part. After a face from Z30 to Z10 a rapid at Z12 was thus over the stock, and nothing read it.
- Only a cut that the program made at that place makes the block lower: one of an operation ahead in the same setup, and, in a carried stock, one of an earlier setup whose own folder made it at that same place. For the last one all copies of that folder are on, its path is not out of date, its tool is one that the columns follow, the tool is upright and the work does not turn in it, and no turn is between. So a row of parts that Setup1 faces and Setup2 drills posts, but for the limit below.
- **Named limit (#10200, decision of the coordinator, comment 8231879070):** a clear rapid beside the edge of a faced second part is held, where the cut of the face ends on the edge of the block (8000 random jobs of review 8231845603: 28 clear jobs held, 25 of them after a face). `main` posts them, but it also posts a rapid through an uncut block. The way round is a retract over the uncut block; a cut ahead at each copy does not help, and the note does not offer it. #10200 repairs the edge before 0.35.0 is cut.
- The size of that block goes into the stamp if an earlier setup cut the part. A path with a second place after such a cut has one more word in its stamp, so each path that was judged with a lower block, or with another proof, reads Stale one time.
- The stamp of such a path has what the proof reads: the cuts of the setups before, their places, how each one is read, and the size of its tool with the holder. A path with no second place, or with no cut in an earlier setup, keeps its stamp.

**Why:** the Prime Directive. The job needs no turned bar and no rare tool: two flats by an end mill are enough. With the same stock carried, the program was held.

**Considered and dropped:**

- Only the list, as the title of the issue says. It does not close the job: the chain does not have the cuts at all.
- To give no copy a proof behind an own stock when the part was cut. That holds each plate with one hole and a row of copies.
- One more case for a carried stock in each reader. Three reviews found the same strike by three ways to a lower stock.

**Replaces:** the limit in the decision of #9377 that these two readings have a proof of their own.

**Limits:**

- After a turning operation, a jet, a torch, a wire, an electrode or a cut that turns the work, each copy counts as a block of its own. A clear low rapid can be refused there. The way out is a rapid over the stock, or the places without a pattern folder.
- A path beside a second place, with a cut in an earlier setup, reads Stale one time.
- Behind an own stock, what an earlier setup cut from the second block counts as standing, also where its folder has a copy there. Those jobs were held before, and to free them needs a change of its own. The same holds in a carried stock for a copy that is off, another pitch, a turn between, and for an operation in no folder.
- The way out is an R plane or a Retract over the uncut block, or a cut of it ahead at each copy. The refusal names them.
- A stock for one copy alone cannot be stated today: a stock belongs to a setup.
- One box goes round all that an operation with a reamer, a tap or a thread tool reaches. With holes near each corner through the block, nothing is left for a proof, and a clear job can be held.
- Two places that share only a narrow strip of the part can be held, also behind an own stock: so a copy 18 mm beside, on a part that is 20 mm wide.
- A feed whose holder is over the faced second block, and a feed straight down over it, are held in a carried stock, where a rapid posts. `main` holds them too: these two readings of a copy take the uncut block with the cuts of the setup alone. To free them is a part of #10160.
- A copy that is switched off counts as cut, also behind an own stock. So a clear job can be held there; that is the safe side.

**Cost to change later:** one function and one part of the stamp. No stored field and no file format changes.
