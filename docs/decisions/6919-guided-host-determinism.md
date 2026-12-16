## #6919 - The Rotary Guided kernel turns by host-independent trig

**What was decided.**
1. A new module `crates/motion/src/det_trig.rs` holds the trig that gives
   the same bits on every host: `sin_cos` (Cody-Waite reduction
   by a split pi/2, then the Taylor series on the quarter turn), `atan`
   (five argument halvings and a series), `atan2` (the half-angle law, the
   axes and signed zeros as `libm` reads them) and `acos` (through
   `atan2`). The #4604 kernels `det_asin` and `det_sin_cos` move into it
   from `finishing3d/scan.rs` unchanged, so the wrapped case keeps its
   bits.
2. The turn and azimuth reads (`sin`, `cos`, `atan`, `atan2`, `acos`)
   that the Rotary Guided kernel steers by take it (the `hypot` of a
   shifted frame is a known limit, below): the radial
   of the radial drop (`RadialDrop::radial`), the station frame
   (`station`, `station_radial`, `cyl_of`), the guide unwrap
   (`rotary_flow_unwrap::unwrap`), the cut-sense turn
   (`SenseCtx::uncut`), the index chord cap of the emitter, the twist's
   helix angle, the steep-lead limit and the wall walk's arc length.
3. The committed `guided.nc` stays as it is: the construction gives the
   same 90,075 bytes on this host. `guided.camproj` is rebuilt
   (`cargo xtask catalog --case multiaxis/guided`): its saved moves move
   by at most 4e-9 mm and 3e-10 in the pose, and the hand-change note
   reads `0.000` where it read `-0.000`.

**Why.**
- The source: one `sin` result in `RadialDrop::radial`, at the angle
  `-2.1035708656687455`, which glibc reads as `-0x1.b909919f5566cp-1`.
  Read one unit in the last place higher (a shim over glibc that changes
  that one result and nothing else), it gives byte for byte the program of
  the macOS and Windows hosts (90,087 bytes, SHA-256 `a8cd7ed2...`). That
  value sits in no rounding tie: the pass family's offset search (scan,
  secant, the ridge read) amplifies a difference of 1e-16 rad to 1.6e-6
  rad by pass 14, and the post's three decimals then show it.
- The kernel is a search, so no rounding of its output can absorb a
  difference in its inputs: the only cure is inputs with the same bits on
  every host. #4604 found the same class in the wrapped case and took the
  same remedy (pure IEEE-754 arithmetic).
- With the change, a shim that moves each result of each of 23 `libm`
  functions one unit up, then down (all calls at once, an exact 0 or 1
  kept) leaves the posted program byte-identical in all 46 runs, and the
  saved moves too. Before it, 7 of the 46 runs changed the program.

**Considered and dropped.**
- *Rounding the pass offsets (or the posted words) to a coarser grid:*
  a grid has edges; a value near one flips with the last bit as before.
  It moves the problem, it does not remove it.
- *Reusing the #4604 `det_sin_cos` (angle doublings) for the whole turn:*
  it works, but stands 7 units off where the series stands about 1. That
  variant gives the macOS and Windows program (90,087 bytes) on this host;
  the series gives the committed one. Both are host-independent; the
  family is bistable under such differences, so which program it lands on
  says nothing about which `libm` was "right".
- *A guided-only copy of the station frame and the radial drop:* two laws
  for one frame. Rotary Flow reads the same frame; its catalog cases and
  goldens are unchanged by the switch, and only the sign of two
  sub-micron zeros moved in the Rotary Guided digests of `one_way.rs`.
- *A software `libm` crate:* a new dependency for five functions.
- *Moving the remaining reads off `libm` too* (the lean law `tilt`, the
  axis reports in `linalg` and `axis_point`, the CL pose `axis_to_angles`
  in the post, the post scripts' `Math`): they do not steer a search;
  they are posted after a rounding to 0.001, where only a value within a
  unit of a tie can flip. The shim shows none of them moves this program.
  Each other 4-axis output has the same exposure; that is the #4604 class
  for posts, not this issue.
- *Known limits, not fixed here:* reads that still go through `libm` and
  do feed a search. Rotary Guided with a lateral shift reads the turn
  radius by `hypot` (`turn_radius` in `rotary_flow_frame.rs`,
  `rho.hypot(b.shift)`), and that radius feeds the guided scan and the
  pass family. The catalog case has no shift, so its program is not
  affected. Rotary Flow still steers by `libm` in the pair unwrap
  (`atan2` in `rotary_flow_pair.rs`), the closure (`acos`, `atan2` in
  `rotary_flow_closure.rs`), the helix (`atan2`, `acos`, `sin`, `cos`
  in `rotary_flow_helix.rs`) and the band width `cross_width` (`hypot`
  in `rotary_flow_unwrap.rs`). So this change makes the Rotary Guided
  turn and azimuth reads host-independent, and with them the guided
  example; it does not make Rotary Flow, or Guided with a shift,
  host-independent.

**Cost to change later.** Local: `det_trig.rs` and the call sites above.
Any change to the functions moves the guided case's saved moves and the
pinned bits in `det_trig_tests.rs` and `catalog_multiaxis_guided::
regenerates_the_saved_moves_bit_for_bit`, on every host alike.
