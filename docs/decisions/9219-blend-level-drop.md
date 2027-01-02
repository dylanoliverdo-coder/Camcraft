## #9219 - a blend fillet's level drop feeds through the corner it left

**Chosen.** When offset rings blend the corners, the fillets leave stock
in the corners. A level change can start over that stock. The generator
reads the stock at the start point and does this:
- The rapid stops at the plunge height over the stock that stands there,
  not over the previous floor. This holds for each feed start, not only
  for Auto.
- The descent (helix, ramp, arc or plunge) is planned again from over
  that stock.
- A feed goes straight down only when the tool is centre-cutting. That
  bite can be deeper than the stepdown: 9 mm at a stepdown of 3 mm in the
  job of the issue. On an upright plane the verifier names it
  (`PlungeTooDeep`, a warning) and the job still posts.
- The path names each straight feed that takes more than one stepdown of
  that stock, with its depth in stock and its place. It does not name a
  feed that is in the path also when the stock is not read: the generator
  posts the same descent on a copy without that reading, and compares.
- On a tilted plane the application refuses a job with that note. It asks
  one time, after the arms of all operation kinds: 2D Pocket, 2D Adaptive
  and 2D Offset use this generator. The verifier's plunge laws are silent there (they read world Z only), and a
  feed is not a rapid, so `RapidInStock` does not hold the post. The text
  gives the way out: turn Blend turns off.
- A tool that is not centre-cutting gets the helix or the ramp from over
  the stock top, or the operation is refused by name, on either plane.

A pocket with a "Do not touch" item reads the same stock.

**Why.** The reported move rapided from the hop (Z27) to Z18 at the
fillet point. The corner there still stood to the top, and the verifier
named the rapid. A feed in its place is a new cut, so the centre-cutting
law must see it. The verifier asks that law on an upright plane only
(#9159). On an upright plane the generator keeps the feed and the
warning. On a tilted plane the job is refused, where `RapidInStock` held
it before. The refusal reads the stock under the feed and not the length
of the feed: with a plunge height of zero or a high feed start, most of a
long feed is air, and those jobs post.

**Dropped.**
- To raise every blend plunge to the stock top. A usual load with
  blend already posts, and a column the cuts have cleared can still
  rapid.
- To use the core reading of `plunge_law` for this feed. It misses stock
  that is under the rim only, and the verifier counts that stock.
- To raise the stop that the later-rapid check reads. That throws
  away the fed plan and keeps the rapid.
- To cut the deep bite in steps of the stepdown. The bite is one column,
  and the warning names it.
- To leave the tilted drop as a rapid so `RapidInStock` fires. That
  names a feed as a rapid.
- To make `PlungeTooDeep` block the post. It does not hold a post, and
  blocking it would also hold the upright job.
- To reuse `CenterCutPlunge` for this feed. That says the tool is not
  centre-cutting.
- A tilt field on `PocketParams`. The application already knows the
  frame when the path is done.
- To ask only where the rapid ended before. The rest can end exactly at the
  planned stop, where a slope went down before. The straight feed in its
  place is new, and that question does not find it.
- To refuse a straight feed that is longer than one stepdown plus the
  plunge height. It also refuses jobs with Blend turns off, which have no
  corner rest.

**Not covered.** The corner that the fillet leaves is not cut: the cut
area is not the area with Blend turns off. Rest machining passes read no
blend stock. Where a stated feed start or the plunge height is so high that
the rapid already ended over the corner stock, the feed is the one that was
there before: it has no note, and on a tilted plane its depth stays
unnamed. A tilted job
that enters the corner stock by a helix, a ramp or an arc, or by a feed of
one stepdown or less, posts now; the rapid held it before. A plunge of one
level with only the rim of a tool that is not
centre-cutting over stock is the same with Blend turns off; the verifier
holds it on an upright plane only (#9159).

**Also chosen, when `main` moved `push_lifted` (2026-12-29).** The feeds
keep their name in `ladder_lift.rs`, on top of the vault-ring law (#9269).
That law stays whole: a vault ring is not replanned over blend rest, and
no side of it is dropped. A pocket ladder still starts over the rest and
names a feed the copy without the rest does not have. `lifted_descent.rs`
is not the path. One pin holds both, in
`vault_blend_pin::a_vault_ring_and_a_named_blend_feed`: a vault ring whose
posted opening bite (stock still standing) stays within one stepdown, and
a named blend feed. The blend-only pins stay in `pocket_blend_level`.

**Cost to change later.** Low: `machining2d/blend_rest.rs`
(`tilted_blend_hold` and the rest reading), its calls in
`ladder_lift.rs`, `descent_dive.rs` and `operation/generate.rs`
(after the operation arms), and the pins `machining2d::vault_blend_pin`, `machining2d::pocket_blend_level`
and `operations::blend_level_drop`.
