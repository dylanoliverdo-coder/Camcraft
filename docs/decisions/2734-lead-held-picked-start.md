## #2734 - A picked start's lead law holds only where the first cut starts at the pick

**What was decided.** On a tabbed level, the picked start's lead law
(`contour_start::lead_held`, which refuses a pick where no lead-in fits) is
applied to the first cut only when that cut starts on the ring's seat, the
pick. When the first tab grew back over the pick (`tab_bridge::moved_start`,
#2561), the first cut starts after that tab and takes the after-tab lead law,
like each later cut: no refusal in the name of a point that the user did not
pick. The `tabs:` note that names the move stays. One test for "starts on
the seat" (`tab_bridge::at_seat`) is shared by `moved_start` and both callers
of `lead_held` (`contour.rs`, `contour_avoid_emit.rs`), so the note and the
law cannot disagree.

**Why.** The issue's expected behaviour, first branch. The pick is inside a
tab at that level, so no lead-in runs at the pick there; the cut that runs
starts at a point the tab law chose, as every after-tab cut does. A level
that does start at the pick (an untabbed level above the tab top, or a tabbed
level whose first tab did not move it) keeps the refusal, with the pick's
own coordinates.

**Dropped.** (1) Pass the pick, not `poly[0]`, to `lead_held` (the scout's
first idea): the refusal would name the right point but still refuse a cut
that never starts there. (2) Refuse with both points and the tab as the
cause: the issue allows it, but it refuses a legal program.

**Cost to change.** Small: one condition at two call sites and one helper.

**Bundle.** #4667 bundles this issue with #2768. This PR fixes #2734 only
(one issue per session). #2768 is review notes (acute corner clearance, a
NaN span, missing tests, wording) of a different size, and stays open for
its own PR, so the umbrella stays open.
