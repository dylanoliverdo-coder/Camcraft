## #9342 - The shank and the holder on a feed are read at each copy of a pattern folder

**Decided:** The laws that read the shank and the holder on a feed knew the stock at the first place of a path only. Now each feed of a path in a pattern folder is read at each enabled copy too (`operation::feed_copies`, `sim::verify::feed_there`). A feed that takes the shank or the holder into stock at a copy holds the post. A note and the refusal name the first such copy.

- The questions are those of laws (c4) and (c5), not new ones: a band wider than the cutter over standing stock, and a band as wide as the cutter or thinner in stock over the flutes. Only the source of the stock differs. At a copy the grid of `rapid_copies` (#9281) says where stock is.
- Two readings. The solids that stand at the copy come first, with no grid, so a holder that passes beside a block by less than a grid cell is clear. Only a feed that they do not clear is read on the grid, less what the program cut there before and less the own cuts of the path.
- The reading comes after the acquittals. Those read the solid of the first place and could take a true finding away.
- The block of the first place is not read again. The laws there have done it, on the highest stock of all copies. This holds for a solid of the setup only. The block that really stands and has another size than the declared stock (#9445) is read at each copy, also where it did not move: no law of the first place has read it.
- A copy with the same open feeds over the same grid, to the last bit, as one of the last nine scans is not scanned again. In a row of parts each inner copy has the same neighbours. A Slot of 21505 moves with 24 copies at a pitch of 60 mm went from 293.7 s to 39.5 s with the same 751 findings (release, one run each; 2.8 s with no folder).
- The area of an arc is that of its chords. A full circle starts and ends at one point, so its two ends say nothing about its area. The rapids at a copy use the same area now, which can only be larger.
- A path in no folder is read the same way beside a block that only another folder shows (#9280). Its note says so in place of a copy number.
- On the grid, the column of the stock is asked first and the own cuts of the path only where stock stands. This is for the time: the own cuts are the dear question, and most of a copy is over air. So a part of the path whose own cut cannot be read holds a feed only where stock stands.
- A stop inside a copy proves nothing: each feed that is still open there counts as held.
- Stock that cannot be read (more than 256 copies near the edge of the block, or a mesh of unknown fidelity) holds each feed with the shank or the holder under the top of the stock. It does not hold a feed whose flutes reach over that top.

**Why:** The Prime Directive. A path whose first place was off the block fed its holder 3 mm into the block at copy 2, and the program posted.

**What is out of date:** Each path in a folder that is posted at more than its own place. Also each path in no folder beside a block that another folder shows. Each is made again one time: the two stamps of the copies in `stamp_9001` have one word more each, and each word from before stays. No other stamp moves.

**Considered and dropped:**

- To give the feeds to the law of the rapids. That law reads a move as a straight line at its low end, so a full circle is one point, and it reads the cutter, which cuts on a feed.
- To make the grid of the program ahead larger. The feed laws ask first if the first place has stock, so a larger grid is never read.
- A credit for what an operation of the same folder cut at a neighbour copy. It must follow the order of the folder, and the rapids have the same limit (#9281). It is on the safe side. #9680 keeps it.

**Limits:** A canned cycle, and the modes that laws (c4) and (c5) do not read (undercut, engrave, carve, radial, rotary, turning), are not read at a copy. A path with an index of A0 B0 takes no credit for a cut ahead at a copy, so it can be held there. What the same folder cut at a neighbour copy, and what an earlier setup cut past the first block, count as standing (#9680 for the neighbour). The time still grows with each copy that has other stock round it (#9681).

**Cost to change later:** two modules, one flag in law (c5) and two words in the stamp. No stored field and no file format changes.
