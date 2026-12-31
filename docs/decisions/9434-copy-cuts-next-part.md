## #9434 - Each copy of a pattern folder is read against the parts at the other copies

**Decided.** The post and `verify` read the cached path of each member of a pattern folder against finished parts at a different place
(`operation/copy_parts.rs`, called from `pattern_problems`). The post is held. The message names the operation, the folder, the copy
that cuts, the part and the copy that is hit. For a part that stands apart it also gives the depth.

There are two readings:

1. **The model where it is drawn.** It is really there. The path of each enabled copy is read against it.
2. **The model at each other copy.** It is read only where the boxes of the two parts do not overlap in X and Y. There the folder repeats
   whole parts.

**What is a gouge.** In a part that stands apart, each cut deeper than the tolerance is a gouge. In the plate that the copy itself works
on, a copy may enter only metal that is also there at copy 1 (`verify::SameMetal`). The tool of the copy is moved back to copy 1, and the
metal in it is compared with the metal there. Each facet of the model that is in the tool must lie in the metal at copy 1 or on its
surface, and no facet at copy 1 may lie inside the metal at the copy. Where no facet is in the tool, one point of the tool tells all of it. A
chamfer, a mark and a thread go into the drawn model by design, so no list of kinds is necessary. A copy that stands beside its edge is
held, also where it goes no deeper than copy 1. What cannot be proved in a fixed number of steps is held.

A second finished part in the document gets that grant only where its box is the box of the copy's part, to 0.01 mm: then it is the part
of that copy. In each other part, each cut deeper than the tolerance is a gouge.

**Slack that is left.** In one plate, the surface at the copy can be out of the surface at copy 1 by the tolerance: 0.01 mm, or the larger
floor that the file tolerance of the model gives. In the smallest pieces of a facet it is 1.5 times that. A cut that is no deeper than the
tolerance is not read. The slack does not grow with the depth or with the size of the tool. The tool is read up to 0.12 % of its radius too
wide, which can only hold more.

**Why.** The path is planned one time and the program simulation cuts copy 1 only. No check read a feed of copy 2.

**The depth in the message** is the least distance that frees the tool, along the radius or along the axis. For the boss of the issue it
is about 2 mm (the height of the boss), and not the 4 mm that the wall loses. In solid metal it is about the
radius of the cutter. The message says "or more". Where the tip of the tool is
in the metal with its middle, no depth can be read, and the message gives none.

**Limits.**

- A folder does not say if it repeats a part or a feature. In a row of pockets in one plate, the moved model is solid where the next
  pocket is. So with boxes that overlap, reading 2 is not done. A cut that one copy makes at a place other than copy 1 is then not
  found, unless the mirror pair cuts at copy 1. The not-judged line says this.
- A model that shows only the first pocket of a row is refused: the drawn part is solid where copy 2 cuts. The way out is a model with
  each pocket.
- The compare is of the finished model and not of the stock. Less metal at the copy than at copy 1 is permitted: it is a cut in air.
- One operation gives no more than 12 messages.

**Dropped.**

- To read all pairs of copies in one plate too: it refuses each correct row of pockets.
- To compare how deep a copy and copy 1 go, as steps of a ladder of 1.25 or in mm: the least way out of a chamfer is up, and it is the
  same beside the edge. So a copy beside its boss could post.
- To refuse a spacing below part plus cutter: the box of a part is not its wall, and a correct nested job would be refused.
- To hold at generate: the folder can change after it, and the post reads it each time.

**Two older tests had such a cut and posted.** Their jobs are changed, and what they prove stays:

- `own_block_copies::a_copy_in_the_block_posts`: the slot at X-9 went 1 mm into the casting (top Z14, slot floor Z13). The slot and its
  copy are now on the two sides of the casting.
- `low_hop_copies_9212::a_stock_of_unknown_shape_is_read_as_its_box_at_a_copy`: a copy drilled into the model that gives the stock. The
  model is now marked as raw stock only, and a small finished part is in the document.

**Cost to change.** Small: one file, one call. No file format and no stamp changes.
