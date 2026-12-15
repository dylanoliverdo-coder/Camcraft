## #2562 - Whole-model contour tabs line up across a band boundary

**Decided.** The windows line up; no short tab is left with a note. Before
the bands of a whole-model contour are emitted, each band gets the tab cores
of the bands below it (`tab_band::line_up`). A core is a window between two
keeps of a lower ring, less a tool radius at each end, on the tool-centre
ring. Each ring of a band above that is cut at tabbed levels keeps its own
windows, and its keeps also lose every arc whose cut (walk and both leads)
comes nearer than a tool diameter to a core. The window grows until no cut
does (64 rounds). A ring that then keeps nothing, or never keeps off, cuts
nothing at the tabbed levels and says so with a `tabs:` note. A picked
start that falls in such a window is moved past it, with a `tabs:` note.

**Why.** Reading on `main` at `04b481e25`: a 40 x 20 block on a plate that
grows 1 mm on three sides and 4 mm on +X, the shoulder 1 mm over the
bottom, 2.5 mm tabs. The block's ring cuts the tabbed levels above the
shoulder through the plate ring's tab near (20, -4): the tab was 1.0 mm
tall there, not 2.5. The same holds for a uniform 1 mm shoulder. Thus the
defect of the review is real whenever the outline grows less than one tool
diameter at a boundary inside the tab height. A lower band's ring is the
outer one (its outline is the overhead silhouette of all above it), so its
tabs are the ones that hold the part: the upper ring must keep off them. A
tool diameter from the core keeps the cutter disc a tool radius off it,
which is the tab's own width of material, as `tab_clear` reads a cut into a
tab.

**Dropped.** A `tabs:` note on the short tab (the issue's second option):
lining up is possible in every case, and the fallback (the upper ring cuts
nothing at the tabbed levels) keeps the full tab height too. Lower rings
keeping off the upper rings' tabs: those tabs hold nothing (the lower
ring's kerf surrounds them), and it would add tabs past the asked count.
Dropping the upper ring's own windows: a change to output where no lower
tab is near, out of scope.

**Cost to change.** Local to `tab_band.rs` and the two emit loops of
`contour_whole_fence.rs`. The cores come from every lower band, also from
an intermediate band whose tabs hold nothing; that is conservative (more
uncut stubs on the upper ring), never short.
