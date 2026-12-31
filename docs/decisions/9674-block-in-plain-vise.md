# docs/decisions/9674-block-in-plain-vise

## #9674 - A block in the jaws of a plain vise gives a named hold finding

**What was decided.** A block that stands in the steel of a jaw of a plain
vise is a hold finding: "the block 'B' stands 2.000 mm in a jaw", and the
post is refused. Its place is read by its footprint — the four corners of
the box, turned with it, only for an upright block — as the bars of a pair
of parallels are read (#9447). The reading is bounded by `jaw_body_depth`:
the steel of a jaw goes that far behind its face, and a block past that
stands beyond the vise, so no finding of the vise names it.

`Shim` gains a `carries` flag. Bars always carry; a block carries only when
stock stands over its footprint. `highest()` filters on `carries`, so a
block that only stands in a jaw says nothing of the height at which the part
lies (#9536 fault, kept out for blocks). The in-jaw finding text uses the
`word()` of the shim, so it names a block and a pair with the right verb.

**Why.** On main the seat check reads a block by its centre only, and drops
a block with no stock over it before any finding (`heights?`). A block that
stands wholly in a jaw therefore gives no finding at all: the post passes
silently with the block in the vise steel. That is the Prime Directive
failure the issue reports. The footprint reading reuses the pattern the
reviewer of #9447 settled for pairs, and the `carries` filter keeps the
height reading of the part clean, as the issue table demands.

**What was considered and dropped.**

- Reading the place by the centre of the block (`across` between the jaws).
  Dropped: it misses a row that straddles a jaw face and a row that stands
  wholly inside a jaw with no stock over it.
- Dropping a no-stock block before the finding, as main does. Dropped: that
  is the bug.
- A seat-move step for a block in a jaw (`steps()` stays Bars-only).
  Dropped as out of scope: the hold names the block, and moving a fixture
  into or out of a jaw is #9461 territory.
- A `carries` filter for bars too (#9536: a taller pair of parallels says
  how high the part lies). Dropped: bars keep their current reading, and
  #9536 stays open for them.

**What it would cost to change later.** `Shim` is built in one place
(`between`), and both readers of `highest` (the plain judge and the soft
judge) take the filter unchanged. The tuple of `between` grew one element.

**Re-fit note for #9669, landed.** #9669 and #9499 merged: the soft path
reads a block by its footprint too, and the plain path of this branch keeps
its reading inside `between`, before any filter. The whole contact class of
the block reading - the finite jaw bands, the height gate, the across span
cut to the vise, and the seat rules of the rework - is decided in
`docs/decisions/9721-block-contact-class.md`.