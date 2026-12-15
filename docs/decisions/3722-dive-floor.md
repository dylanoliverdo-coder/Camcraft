## #3722 - a named over-deep dive stands as a proven floor

**Question.** Law (d3) (#3679, `crates/sim/src/verify/plunge_depth.rs`) names a feed dive that takes more than one stepdown of uncut stock (`PlungeTooDeep`). The rest model (`verify::rest`) records the chord of every non-rapid move, that dive included. So a later move in the dive's column reads it as cleared to the dive's bottom, and the later laws judge it against that floor. Should a named dive count as removed material, or be left out of the clearing set so the later laws judge against the stock that should still stand?

**Decided: keep the current reading.** A named dive stands as a proven floor for the cuts after it.

**Why:**
- **The rest model is the material, not the plan.** The dive did remove that material, unsafely but really. A verifier that judged the later moves against stock that is gone would name cuts that take no material, for a load that the machine never sees. Law (d3) is advisory, so this would not hold a post, but it would be noise.
- **The unsafe move is not hidden.** The dive is named once, at its own index, with its depth and the limit. That finding is where the repair belongs (a pecked or ramped entry, or one stepdown per level), and it stays on the job until the dive is fixed.
- **One finding per fault.** Leaving the dive out would name the dive and then every later move through its column, all for the one cause. The user would fix the dive and see the rest vanish.
- **It only reaches hand-built or imported programs.** Since #3678 no generator makes an over-deep tab-window dive, so the case is an NC file or a hand-edited path, where the dive itself is what the user must see.

**Pinned by** `crates/sim/tests/reach_laws/plunge_depth.rs`:
- `a_feed_plunge_deeper_than_one_stepdown_below_uncut_stock_is_named`: in #3453's tabbed program only the dive is named (exact list).
- `a_named_dive_stands_as_the_floor_for_a_later_re_entry` (new): the mid-level re-entry through the dive's column is clean after the dive. A control shows the same re-entry with no dive before it is named. A rest model that drops the dive's column turns both red.

**Dropped:**
- **Leave named dives out of the clearing set.** The reasons are above. It would also need the rest model to know the verdicts of the laws that read it, a cycle between law (d3) and the rest it judges against.
- **Name the later moves as "after an over-deep dive".** This adds findings for no new fault. The dive's own finding already says it.

**Cost to change.** If the maintainer chooses the other reading, the rest model takes a set of excluded move indices from law (d3). The new pin's first assertion then flips, and its control stays. No other law reads the dive differently.
