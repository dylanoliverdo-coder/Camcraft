## #2032 - Prove the full cutter on a 2D rest entry

**What was decided:** A 2D rest pass that still has cleared stock plunges
only where the whole cutter disc, inset by the rest margin, lies in stock
the previous cut proved clear, then feeds in a straight line into the rest
pass. The line stays in the pocket's legal cutter-center area, so a wall
or an island blocks it. The nearest such point to each pass is the plunge.
A clear tool axis is not accepted. Unknown, missing, and stale stock stay
occupied, and a cut depth no floor proves is refused by name. No entry
hole is assumed.

The entered previous tool's opening is that proof at every depth of this
operation: the tool is still trusted to have cut the pocket to the same
floor. Previous-operations rest reads the proved floors, one depth at a
time, and refuses an unreadable grid before it cuts. When the previous
tool fits nowhere, or no earlier operation cut, the whole pocket is still
cut by the ordinary pocket entry. That path is not a cleared-space entry
and is not changed.

**Why:** PR #1817 measured corner plunges whose axis stood on cleared
floor while the rim met the cusp. Issue #1490 is that gouge. The rest
rings (#1816) stay as they are; only the plunge that starts them moves.

**Considered and dropped:** Reusing the adaptive rest entry module would
couple waterline rest to a planner it does not run. Treating `cleared_links`
as the entry would change pass links, not the plunge. Prepending the
cleared point onto every ring of a corner would put the cutting leg back
over cleared floor, which #1816 removed. A plunge anywhere the axis is
clear leaves the rim in the cusp.

**Cost to change:** The plunge point is the nearest proved center, not a
search over curved approaches. A closed ring rotates its seam so that
feed cuts neither the ring nor a neighbour. A pass that does not start
in proved clear stock and has no such feed is refused by name, with its
start point: keeping its own dive would plunge with no proof (review of
PR #6024). The pocket is also refused by name when no cleared room exists
at all (missing, stale, unproved, or smaller than the cutter). Dropped:
keeping that dive, and narrowing the PR to part of #2032. The ladder certifies a cleared plunge against the legal
centers, widened by the dive's wall margin, so a plunge on that
boundary is accepted. The plunge stays inside the legal centers. The
approach is posted as a straight feed, because folding it into the
ring's arc fit bows that arc across the ring. A feed shorter than the
rest reach and outside that reach is not posted: it would be a
cleared-floor lap (#1816). It is posted after all when the pass start
is not itself proved clear, because a dive there could meet the rest
material by up to that short distance. A helix or a ramp needs a radius of floor
the cleared band beside a corner ring does not have, and swinging one
there cuts the wall, so those entries keep the rest center's own dive.
Replacing the straight feed with a path inside the clear region would
be a new planner.

**Rework after the refusal (review of PR #6024):** The refusal stopped
rest passes that a proved feed can enter. Two narrow changes and one
test change, no looser proof:

- An open pass whose start is a tip behind its own path (the corner
  of a rest ring) is fed at a later vertex. It walks back to its start
  over the same segments, then runs as planned. The feed obeys the
  same checks as before, and a feed past the start also crosses no
  other pass. Cost: the walked prefix is cut twice, the first time in
  the other direction. The seat with the least feed plus twice the
  prefix wins. Fixes `the_rest_path_cuts_what_was_left_and_keeps_the_walls`
  (bull nose, X41.400 Y31.400) and `fig8_rest_pocket_says_pass_start_is_not_used`
  (X34.042 Y0.211). Dropped: a cap on the prefix (a refusal is worse
  than a longer walk back).
- A feed that stays in the rest's reach wins over a shorter one across
  cleared floor. The shortest feed was often 0.02 to 0.06 mm along a
  wall, over cleared floor, and the lead the refusal posts there was a
  cleared-floor lap (#1816). Fixes
  `deep_corner_and_filleted_turns_clear_residue_without_cleared_floor_laps`
  (0.13 mm). Where no such feed exists, the shortest proved feed is kept.
- `previous_stock_to_leave_drops_cleared_floor_hole_lap` with 5.8 mm
  left: the refusal is correct, so the test now expects it with the
  plunge entry. The 5.8 mm band is wider than the 4 mm tool. Its inner
  rest ring encloses all the cleared stock, so each straight feed to the
  outer pass crosses that ring (the verifier's Crossing law), and the
  outer pass starts in the band (X55.000 Y35.000). A dive there meets
  0.8 mm of stock. The test still checks the 5.8 mm case with the helix
  entry, which keeps its own dive, and the 0.3 mm case with the plunge.
  Dropped: reordering the passes so that a pass already cut proves the
  feed. That is a new planner, and a feed across a cut ring still
  breaks the Crossing law.
