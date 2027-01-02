## #10200 - A cut that ends on the edge of a second block is taken there too

**Decided.** The named limit of #9809 (comment 8231879070) ends. A face that ends flush with the edge of a second block now
takes the columns there, as it does at the first part.

**Why it was held.** The columns of the uncut blocks of the copies are raised one column past each side of a block, so that
a tool that only grazes the side is found (`DeclaredGaps::of`). A cut that ends on the edge covers none of that column, and
no part of a column that reaches past the edge but only that part.

**How.** Only for the rapid reading of the uncut block of a copy (`rest/cuts_there.rs`). That reading covers whole columns.
The feeds and the plunges read columns at their centres or at points, so they keep the grid without the box: with a column
lowered to the edge they could clear a holder that stands a little in the uncut block beside it (review of e366310f95).

- The sure cut takes a column whose part inside the plan box of the block is covered (`simulate_sure_within`). Outside the
  box there is no material. The box grows by the mesh error, as the columns do.
- A column that is wholly outside the box stands for the side. After the cuts it is as high as the highest column of the
  block beside it, and no higher than before. That column has a bound over all of its material, so the side column bounds
  what stands at the side.

**What stays held.** 0.5 mm of block that a face does not reach: its columns are not covered.

**The note of a rapid.** Where an uncut block stands beside a copy, no note of a rapid offers to cut the stock ahead at each
copy. Each note names a height at or over the highest of these blocks.

**Limit (safe side, a job stays held).** Only the rapid reading of the uncut block of an earlier setup's copy takes the box.
The first reading of a rapid, a feed and a plunge, a block that the setup itself declares, and each feed and plunge do not
(#10304).

**Dropped.** A finer grid: it moves the thin column and does not end it. The exact carried body at each copy, as at the first
place: more code for the same answer on a block that is a box.

**Cost to change later.** Low: two functions, no stored field and no file format.
