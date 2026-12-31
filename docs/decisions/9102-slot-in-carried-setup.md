## #9102 - A slot in a carried setup is no special case: every placement refuses the real shank graze

**Decided.** No change to the verify laws. The issue reported a 40 mm slot in a
40 mm block that was refused in the carried setup ("shank/holder collides with
the part") and posted in one setup. Measured on main `bdc12406`, all four
placements of the job refuse the program. The geometry gives a real shank graze
in every row, and the graze is deep stock, not an edge sliver: the job cuts the
slot 20 mm deep (to Z 10) but the tool's flutes reach 15 mm, and the 8 mm shank
stands 1 mm wider than the 6 mm cutter on each side. Every slot wall stands at
Z 30, so once the tip drops below Z 14 the shank band meets every wall down to
the bottom. Slot1 and Slot2 graze 0.99 mm into solid wall, touching no edge; up
to 13.1 mm of stock stands at the corners beside Slot3's round end. The 40 mm
width of the block has no part in the graze. Law (c5) (#9000) reads the stock
beside the region in every placement and refuses. This PR pins the one answer:
a four-row test (every placement refuses, by name), four control rows (the same
placements cut 14 mm deep, inside the flutes; all post, with no shank hit) and
the narrow-slot guard (Done means #3).

**Why the issue measured differently.** The report ran on a main before
`a79a03268b` (the #9000 change, 2026-12-25). That commit added law (c5), which reads
the open stock under a band wider than the cutter. Before it, only the carried
row saw the graze: a stock-source op in a normal setup runs law (c) without a
stock footprint (`resolve_stock_context` keeps `SrcRef::Stock` out of
`stock_facets`), while a carried op carries the envelope and samples the stock
edge. Law (c5) closed the verdict gap for every placement; the residual label
gap (the carried row also says "part or an island") is the vocabulary of two
laws that each pin their own design: #7121 (outside the region is part, even
where stock stands) for law (c), and #9000 (the stock beside the channel is
stock) for law (c5).

**Dropped.**

- Relabel law (c)'s out-of-region hits to "uncut stock" when the op carries a
  stock footprint: it would overturn the rule #7121 pins in
  `reach_letter_tests` (`a_shank_over_stock_outside_the_pocket_reads_the_part`,
  with production-equals-reference asserts). A P3 issue does not reopen a
  pinned law design on its own.
- Pass the stock footprint to law (c) for every stock-source op: it would make
  the move lists byte-identical across placements, but it changes verdicts for
  every existing stock op in the catalog and the goldens. The cost is out of
  proportion to the issue.
- Excuse the graze with a tolerance on it. The first draft of this file named a
  0.03 mm sliver and a tolerance for it; the measurement behind the review of
  head `8ab40d0f` shows no sliver: the shank sits 0.99 mm inside stock that
  stands up to 13.1 mm thick. No tolerance clears the job - one wide enough for
  a 0.99 mm graze would excuse a real gouge - and a tolerance loosens a safety
  check anyway. The Prime Directive forbids it: over-report a graze, never hide
  a gouge.

**Cost to change later.** If one day the refusals should name one material in
one move list for every placement, the seam is the two vocabularies above: a
maintainer or council decision on #7121's region-complement rule versus #9000's
stock rule. The four-row pin then catches the drift in either direction.
