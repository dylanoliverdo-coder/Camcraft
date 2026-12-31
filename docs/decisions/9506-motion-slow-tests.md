## #9506 - The slow motion tests of the V2 slot and the V2 adaptive (part 2)

**Decided.** The slow tests of `trochoid_v2` and `adaptive_v2` keep each check and get faster in two ways.

- The second reader of the contact angle (`true_angle`) keeps the cuts in a grid of 0.25 mm. A cell that one chord clears whole needs no more reading, and a point asks only the chords that can reach its cell. The reading is the same to the last bit on five paths (slots of 7.5, 8, 9.5 and 12 mm). It has its own file, because of the 400-line law.
- The adaptive tests take a wider helix, a larger load and smaller outlines. The time goes into the load reading of the path, and it follows the count of the spiral turns and of the plans that are over the load.

**Why.** The four tests of the issue and the two others over 60 s cost most of the time of the `motion lib` step. No product code changes.

**Considered and dropped.**

- A shorter slot for `the_search_goes_on_where_the_angle_rises_at_one_step`: the rise of the angle is not there in a slot of 5 or 10 mm.
- A larger first step for the 20 mm slot of `the_slots_that_read_low_hold_their_limit_or_are_refused`: the search must end at the bound on the strokes to give the pinned text. This row stays the slowest one.
- A faster reader in the planner itself (`v2_contact`): it is the judge of a posted path, and this issue changes tests only.

**Cost to change later.** Low: test inputs and one test file.
