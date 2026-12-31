# docs/decisions - gathered at the cut

## #9257 - the ring change gets a scoped salt, not a bump of the generator version

**What was decided.** The path change of #9257 (the ring that a tab fit holds
whole stands whole under the tab top, and a ring of the band above that lies
near its line lines its keeps up away from the wall) gets a scoped salt:
`crates/app/src/operation/stamp_9257.rs` writes `contour-tab-rings-9257` into
the stamp of a 2D Contour with tabs. A cache made before the change reads
Stale once. Every other kind of operation keeps its stamp.

**Why.** The counted review of PR #9944 named the point: paths stored before
the change stay current and post the old cut. The salt marks exactly the
family whose output can change (a Contour with tabs) and nothing else. #8995,
the last tab change, chose the same mechanism, and the review cited it as the
precedent.

**Considered and dropped.** A bump of `GENERATOR_OUTPUT_VERSION` (8 to 9).
It would mark every cached path of every operation stale. The repo moved to
scoped salts with #8995, and the review named that file as the pattern to
follow.

**Cost to change later.** The salt bytes are part of the stamp: a later
change of the salt invalidates the tabbed Contour caches once more. That is
the same cost every scoped salt carries.