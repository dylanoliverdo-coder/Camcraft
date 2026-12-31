## #9418 - a leaned contour leaves round the stock over the cut

**Chosen.** At the end of a leaned Multi-Axis Contour chain, the tool
rises straight up in Z where that rise is clear. The rise is clear when
the ball stays off the part, and either stays off the raw stock or the
operations ahead are proved to have taken the metal over the ball.
Where the rise is not clear, the tool first goes back along its own
axis, and then it rises. The slide is the shortest one that clears,
plus 0.01 mm when that still clears.

- The proof is the one that already clears a rapid down (#9581), read
  at the centre of the ball. Metal that is not higher than the centre
  is in the ball before it rises, so the cut took it. Where there is no
  sure grid, as for a carried stock, nothing is proved and the tool
  slides.
- The slide is a feed at the cutting feed, not a rapid. It goes back
  through the slot that the flutes cut, and that slot can be deep in
  stock. A control can run G0 as a dogleg, which leaves the slot. A
  feed stays on its line.
- The posed-contact law reads each leaning feed in air as a cut that
  missed the part. It now passes one: a feed straight back along its
  own axis, in the same pose, out of a cut and before a rapid. The
  gouge law and the solid laws still read that feed.
- Where the part is in the way of each slide, the tool rises at the
  cutting feed and the path has a note. The program is held. The ball
  goes back through the place of its own flutes, so the part can only be
  in its way where the tool is in the part already.
- A declared round counts with its true circle, not only with its mesh.
- The band for the stock is that of the part: 0.01 mm.

A saved Multi-Axis Contour cache from before this leave reads Stale
once (`stamp_9418`).

**Why.** The old leave was a rapid straight up in Z in the lean of the
cut. On the two chamfer edges of the issue, a 3 mm ball entered the
stock box by 0.410 mm, and the program posted. The first form of this
change judged the raw stock only. After a face and an outside profile,
the metal over the edge is gone, but the ball still went back at rapid
into the ring of stock that the profile leaves at the side. The post
then held a correct program (review of #9494).

**Dropped.**
- To teach the rapid law that a slide through the tool's own slot is
  clear. It makes a safety law looser for one kind of operation. A feed
  needs no exemption.
- To use the raw stock only, and to rise as before when a slide goes
  into stock. The rise can then go through metal that stands.
- To read the sampled stock of the operations ahead without the proof.
  A sample at the centre of a cell is no proof of air.
- To slide past every vertex of the part and of the stock. That length
  reads a tower that the rise never meets.
- To drop the hop when the slide ends above it. The link would go back
  down into the work. A test pins that clamp.

**Limits.** The proof does not clear a line where two cuts meet without
an overlap, for example a face over the part only and a profile round
it. Then the tool slides at feed, also where the rise is clear. The
program posts.

**Not covered.** The shank and the holder on the rise and on the slide:
the leave is chosen for the ball, and the laws of the post judge the
rest. The plunge into the cut. Swarf and flowline.

**Cost to change later.** Low: `crates/motion/src/multiaxis/curve_leave.rs`,
`crates/app/src/operation/contour_leave.rs` with `rise_is_open` in
`prior_reread.rs`, `retracts` in `crates/sim/src/verify/contact.rs`,
and the one call in `operation/generate.rs`.
