## #9585 - A Drill's first rapid is judged at its Clearance, on each post

**Decided.** The issue permits two fixes: hold the post, or write no first
rapid under the start of the path. This is the first one. The check of the
first rapid reads a Drill at the lower of the start of its path and its
Clearance. `first_traverse::posted_height` gives that height to the law of the
stock top, to the posed law and to the law of the standing stock. The refusal
names the Clearance that the user set.

**Why.** The path of a Drill starts at the higher of the Clearance and the R
plane. With the R plane higher, the section opens with the cycle, and a post
writes the Clearance as it is: LinuxCNC and Tormach before the first X/Y,
Fanuc and Doosan in the `G43` block. The check read the R plane. A held post
is also what the warning at creation says, and what a 2D Contour with the same
Clearance gets.

**The same verdict for each post.** Some posts go to the R plane or to the top
of the machine first (Haas, Mazak, Mach3). Their first rapid is not low, and
they are held too. Generate gives one verdict for an operation, before a post
is known, and the 2D kinds have the same rule. The user raises the Clearance
one time, and the program is good for each post.

**Dropped.**

- To write the higher of the two heights in the posts, or in `ClearancePlane`.
  It changes a height that the user set without a word, and the warning at
  creation stays wrong.
- To start the path at the Clearance. Then the path itself has a rapid from the
  Clearance up to the R plane, and each cached path of a Drill changes.
- To read the cycles of the path in place of the kind. The laws get a path of
  one move with no cycles in it for a tilted plane and for the standing stock.

**No stamp moves.** The post and the verify tool judge the first rapid again on
each read (`first_traverse_live`), so a saved document with no finding in its
cache is held without a new generation.

**Cost to change.** One function and its tests.
