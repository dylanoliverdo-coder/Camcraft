## #3685 - The low tab hop is proved along the whole chord

**Decided.** A tab-to-tab hop uses the low plane `tab_top + 1` only when
two things hold. (1) The low plane is not below the plane the dive starts
from (`lead_top`) or the tool's own height. (2) Earlier straight, flat
feeds at or below the low plane, with the tool centre on the chord's own
axis-aligned line, cover the whole closed chord with no gap. Otherwise the
hop stays at the level's `hop_z`, which is the behaviour of `main`.

**Why.** The review of head `9409a9d4d` found two gouge classes. Eight
sample points on the chord let a narrow part feature between two samples
pass, and a rapid at `tab_top + 1` then went through the part. A low plane
under `lead_top` made the dive post a plunge that moves up. A covered
chord is a proof: the tool disc already swept the whole band that the
rapid passes through. The test oracle now uses the exact distance from
each chord to the part outline, not samples.

**Dropped.** A denser sampling (any finite sample can miss a narrower
feature). An exact distance from the chord to the part outline inside the
kernel (the contour kernel does not carry the part outline into the link
code; the cut history is already there and is what `disc_floor` reads).
Coverage by diagonal or arc feeds (the same rule as `disc_floor`: only
axis-aligned straight feeds are certified; the others keep the high hop,
which is safe).

**Cost to change.** Local to `contour_tab_hop.rs`; a wider proof (diagonal
feeds) can replace `chord_covered` later without a change to its callers.
