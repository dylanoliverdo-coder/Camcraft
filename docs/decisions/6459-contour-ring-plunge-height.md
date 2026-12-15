## #6459 - Honor `approach.plunge_height` on 2D Contour ring-to-ring links in `FeedStart::Auto`

**Decided.** Add `plunge_contour_auto(b, p, xy, z, hop_z, feed)` in
`crates/motion/src/machining2d/axial_entry.rs` (calling
`a.feed_start.rapid_stop(a.plunge_height, p.entry_top(), hop_z)`) and use it in
`contour_link::ring_link` (`crates/motion/src/machining2d/contour_link.rs`).
When `Link::Clearance` is active with a positive Auto `plunge_height`, skip the
redundant intermediate rapid to `hop_z` so the tool drops once from clearance to
the rapid stop (matching ring 1 and stated `feed_start` behavior).

**Why.** On ring 1 of a 2D Contour (`contour_step::graze` ->
`descent_dive::feed_down_over`), `FeedStart::Auto` rapids down to
`(entry_top() + plunge_height).min(hop_z.max(entry_top()))` before plunging at
`plunge_feed`. On ring 2+, `ring_link` previously called `plunge_contour`,
which hardcoded `0.0` for `plunge_height` so `FeedStart::Auto` plunged through
air at crawl `plunge_feed` all the way from `hop_z` (e.g. `15 mm`) down to cut
depth.

**Dropped.**

- Changing `plunge_contour` itself to pass `a.plunge_height` for all callers:
  `contour_chain::plunge_open_chain` has a pinned test asserting open chains in
  Auto feed from the lift plane (`feed_start_open_contour_zero_offset_feeds_from_the_material_top`),
  `contour_peck::push_pecks` already emits its own Auto rapid down to
  `last + plunge_height`, and changing `tab_window_dive` would alter committed
  catalog golden `examples/catalog/2d/contour-tabs/contour-tabs.nc`.

**Cost to change later.** Low. `plunge_contour_auto` is a 15-line sibling
helper in `axial_entry.rs` with zero public API or save-format impact.
