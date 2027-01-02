# docs/decisions/10164-real-shape-in-the-bed

## #10164 - The bed of a vise is asked for the shape that is drawn, and it only adds holds

**What was decided.** The rule for the bed of a built-in vise (#9674, #10061) reads the sizes of a
block or of a pair. An import keeps the old sizes, and a soft jaw or a fixture from a file was not
asked at all. A second rule, `seat_check_real_bed`, comes after each other rule of the seat check. It
reads the facets of a piece as it is drawn.

- **It only adds.** It puts findings of its own behind those of the other rules. It changes none and
  takes none away: no hold, no text, no seat step (the decision on #9983,
  https://github.com/NeoTech/Camcraft/pull/9983#issuecomment-8254350793). So a block that `main`
  holds by the old sizes of an import stays held, also where the real shape stands on the floor. The
  user moves the piece, or makes it by its sizes in CamCraft.
- **What is asked**: a block, a pair of parallels, a step block, a soft jaw, and a fixture that is
  a file or a drawn profile. Each one with and without an import.
- **A hold, and no warning.** The issue leaves the choice for a shape whose box is in the bed and
  whose steel can be clear of it. The rule does not use the box. It cuts each facet at the sides of
  the bed, so steel beside the bed is clear, and steel in the bed is there.
- **The touch stays 0.02 mm**, on each axis of the vise. A share of just 0.02 mm is a touch too,
  also after the rounding of the numbers (1e-6 mm).
- **The depth** is the height from the lowest to the highest steel of the piece in the bed.
- **A body that is wider than the bed** has no wall in it. The vertical line through its face, or
  through the middle of the bed, tells where its steel is. The side of a turned body is not upright to
  the last digit, so a facet that shows less than 1e-9 of its area from above is a side.
- **A sheet and an open mesh** can have one height only in the bed. That is a hold too, and the
  depth is how far this height is under the floor.
- **What nothing tells is said**: an open mesh round the whole bed, and bodies of one mesh that go
  into each other round the bed. The post warns that nothing checked the two.
- **A soft jaw is read as it is drawn.** On the machine it stands against the jaw that it is drawn
  in. Part 2 of #9983 has a rule for these places. It waits for a pull request of its own, and it is
  not brought in here. So one job is still not seen: the drawn soft jaw is clear of the bed of a next
  vise, and its place against the jaw is not.
- **A vise with an imported shape has no known bed.** A piece whose drawn shape is in the bed of the
  old sizes is held only where the two real shapes share steel, about 0.02 mm or more, by the mesh test
  of the post gate (`fixture_clash`). The text gives no depth, because the depth in the old bed is
  not true.
- **Steel in an imported vise that is said, and not held**: a soft jaw, which belongs in the vise
  (nobody knows where the jaws of that shape are), and each piece in the real steel away from the
  old bed. `main` posts these jobs without a word. An open mesh that cannot be compared is said too.
- **One fault, one time.** What the sizes put in the bed is named by the rule of the sizes, and this
  rule does not name it there again. The depth is then the one of the sizes.

**Why.** On the machine the piece stands on the floor, higher than it is drawn. The checks then
read the cutter against steel in the wrong place, and the program posts.

**The readings.** 10,000 random jobs with one to three vises, each one through the post,
on part 1 of #9983 and on this rule. A judge in another language, with no code of ours, reads the
drawn facets by separating axes.

| | |
|---|---|
| Refused by part 1, and posted here | 0 |
| A finding of part 1 that is gone, or changed by a letter | 0 |
| Posted on both, with another program | 0 |
| Posted by part 1, and refused here | 3,214 |
| New holds | 7,850: 7,848 with steel in steel, 2 with a share of 0.019 mm at an imported vise |
| More than a touch in the bed of a vise that has its own shape, and not held | 0 of 8,780 |
| More than a touch in an imported vise, and posted | 246 with the warning, 3 without a word (0.021 mm each) |
| A soft jaw that posts, and is in the bed of a next vise at its place against the jaw | 2 of 655 |

The limit of the mesh test at an imported vise is not sharp: it can find a share of 0.019 mm, and pass
one of 0.021 mm.

**Again on `main` with #9983 in it.** 3,000 jobs, 2,000 of those above and 1,000 new ones, on `main`
`459fb71d2a` and on this rule merged with it, by the same judge:

| | |
|---|---|
| Refused by `main`, and posted here | 0 of 1,370 |
| A finding of `main` that is gone, or changed by a letter | 0 |
| Posted on both, with another program | 0 of 659 |
| Posted by `main`, and refused here | 971 |
| New holds | 2,285, each with steel in steel |
| More than a touch in the bed of a vise that has its own shape, and not held | 0 of 2,530 |
| More than a touch in an imported vise, and posted | 78, each with the warning |

**What was considered and dropped.**

- To put the drawn shape in place of the sizes. Dropped: a hold of `main` goes away then, and each
  case where that is wrong posts a job that `main` refuses.
- To write the new words into the hold that the vise has. Dropped: it can take the seat step of that
  hold away. A finding of its own changes nothing.
- To read the box round an imported shape. Dropped: the box is in the bed where a leg stands beside
  the vise.
- A warning for a fixture from a file. Dropped: the program of the issue goes out with a warning.

**What it costs.** A user who draws a clamp or a stop from a file with steel in the bed of a vise
of CamCraft must move it to a touch before the post. "Raise the stock" refuses such a vise by the
same words, as it does for a block since #9674. The seat button of a vise works as before: steel that
is still in the bed after its step is held. A strap clamp, a plate, a rotary subplate, a chuck and a
mod vise are not asked here, as before. One scene of `carried_vise_seat` had a file in the bed of its
vise; the file stands behind the vise now.

**Cost to change later:** low. The rule is `crates/app/src/seat_check_real_bed.rs` with its reader
`seat_check_real_bed_facets.rs`, and it has one call, the last one in `seat_check_kept::in_steel`.
