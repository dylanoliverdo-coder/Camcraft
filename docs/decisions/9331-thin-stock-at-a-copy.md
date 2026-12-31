## #9331 - Stock that is thinner than a column is read at a copy of a pattern folder

**Decided:** At a copy, a column that any part of the raw stock touches has the height of that part, also where no column has its middle in it (`stock_sim::touched_gaps`). The reading of #9281 at the middle of each column stays, and the new one is added to it. So no hold ends.

- A part of the stock that the first block has at the same place is taken out by its shape, not by comparing two heights. So an edge or a slope that the two blocks have in common makes no column.
- The solid is still read first. A tool that is clear of the stock needs no grid, so a drill 0.1 mm beside a thin rib posts.
- Beside a rib where a cut ahead took the stock, a rapid nearer than about one column can be held. A column is an eighth of the tool radius, 0.375 mm for a 6 mm drill.
- In a column with too many facets to compare, all that the stock has there counts. A first block that is no closed shell takes nothing away.
- The two readings of a column take one shape. A stock that is not surely closed is its solid outer box in the two, as #9293 decided for the reading at the middle. This is stricter than the check for a closed shell: two walls that are less than 0.001 mm apart are one wall there.
- The proof that two copies stand on one part, after a cut of an earlier setup, now reads up to three layers of material in a column, and only what is in the uncut mesh too (`stock_sim::carry_overlap`). Two parts with hollows that fit into each other are two parts. Before, the space between two arms counted as solid, and the second part was not read.
- That proof reads each closed body of the raw stock with its own winding. A mesh can have one body outward and the next one inside out, and one winding for all of them made the air between two arms solid. A height counts where one body alone has it: a body in another one can be the skin of a cavity. A mesh that is not surely closed proves nothing. So a clear job with overlapping bodies or with an open mesh can be held after a cut of an earlier setup.
- After a turn that tips the part, on its side or by an angle, a body that has only the hull of its columns proves nothing. Each turn by an angle leaves such a body. A turn about Z, by each angle, hides no hollow, so the proof stands there.
- The note at a copy names the height that was read, with the mesh error of the stock.

**Why:** The Prime Directive. A drill went 18 mm deep at rapid through a rib of 0.2 mm, and into the edge of a block, and the program posted.

**What is out of date:** Each path in a folder that is posted at more than its own place, one time after the update. The same for each path beside a block that only another folder shows, ahead (#9280), later in the setup (#9299) or in a later setup (#9356): the thin stock of that block is read too. No other stamp moves.

**Considered and dropped:**

- Smaller columns. A thinner rib is then the same fault, and the time grows with the square.
- To mark a column where the highest point of the stock is over the lowest point of the first block. That holds clear jobs at each common edge and slope.
- To change `DeclaredGaps::of`. The laws of #9139 and #9199 use it, and they are not in this issue.
- The same change in the law of the holder at a copy (#9212). The reading of the whole tool runs after it and reads the holder too. A test pins that.

**Limits:** This takes the place of the sentence on thin ribs and edges in the limits of #9281. What a cut ahead leaves is still read by columns, so a wall that is thinner than a column between two cuts is not proved to be seen in each job. A rib of 0.2 mm between two slots is held in the jobs that were run. After a cut and a turn that tips the part by an angle, no copy is proved to stand on the first part, so a clear job can be held there. No test pins that rule with a whole job. Beside a first block that is no closed shell, all of the box round a copy counts, so a copy in a room that an earlier setup cut can be held. The new reading costs time on a fine mesh: a second or more for each copy with 200,000 facets. The first place of a path is read as before.

**Cost to change later:** one module in the simulation, one term in the stamp. No stored field and no file format changes.
