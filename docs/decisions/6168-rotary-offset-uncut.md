## #6168 - Rotary Offset refuses when stock stands and no level beside the model cut

**What was decided.**

1. *The rule.* Rotary Offset uses the 3D Pocket ladder in the unwrapped
   frame. The run refuses by name only when all four hold: the ladder's
   `NO_LEVEL_ON_MODEL` note is present; the stock's radius is more than
   0.05 mm past the part's max radius; an interior station of the
   part's OUTER skin (not an end cap) sits more than 0.05 mm under that
   max; and no
   developed feed goes below that max, so the recess is not cut. A
   sleeve around a constant-radius bar is stock above the skin. The
   levels above clear it, the note stays, and the run reads ok. The
   sentence is the app arm's: the note, then "so the stock beside the
   model stays standing - use a smaller tool, or pick the area to
   clear". The error is `GenError::Invalid` with the moves as a ghost.
   The wrapped entries ghost the world path. The developed entry ghosts
   the path it returns.
2. *Where.* The check is in `multiaxis::rotary_uncut`, after the ladder
   and after the world exit. The ladder still does not refuse by itself:
   it does not know the stock. The app's 2D `stock_beside` is the wrong
   reading here. The unwrapped stock beside the model is an interior
   recess the developed feed never enters, under a stock radius past
   the part's max.
3. *What stays ok.* No stock, or stock that does not stand past the
   part, keeps the note and returns ok. A constant-radius bar with a
   larger stock sleeve keeps the note and returns ok, also when it is
   a tube whose bore steps (review of PR #6381): a vertex counts as
   outer skin only when no facet that reaches the floor lies past it on
   its own radial ray. The facet's vertices are judged, not the hit
   point, so a coarse outer wall's chord still covers the bore. The ray
   starts 1e-6 of the station span to each side of the vertex, never on
   its station, and the vertex is open when either side is open: a
   square-walled groove's floor vertex sits on the rim station, where
   the outer wall's top edge would graze the ray and cover it (second
   review of PR #6381). Dropped: exclusive edges in the hit test, which
   would also let a ray slip between two facets of a real wall. A recess the
   feed does enter stays ok. A partial skip, where a level beside the
   model still cuts, never carries `NO_LEVEL_ON_MODEL` and stays ok.
4. *Cache.* `operation/stamp_6168.rs` salts a Rotary Offset
   (`rotary-uncut-6168`). No other kind's stamp moves.
   `GENERATOR_OUTPUT_VERSION` stays 6. The old Wrap rough of
   `examples/catalog/multiaxis/wrapped` (stepdown 1.0, leave 0.3) refuses
   by the sentence above: its levels sit at 10.3 and 9.3, and the 9.3
   level is too narrow. The case is rebuilt with new levels (item 5), so
   the three saved caches read Ok, and the ignored heavy `regenerates`
   and `rebuilds` of the case pass.
5. *The case is updated.* Done-means item 2 of #6168 ("refused and its
   case updated") is met in this PR (pre-check of PR #6381). The case
   keeps the tool `BN-0600`, its feeds and `expect = "post"`. Wrap rough
   changes two numbers: the stepdown from 1.0 to 0.25, and the stock to
   leave from 0.3 to 0.1. The levels are then 10.85, 10.6, 10.35, 10.1
   and 9.85. The 9.85 level is in the groove, 0.15 mm under the 10 mm
   skin: its recorded tip radii are 9.842 to 9.851 mm, within 0.4 mm of
   X0. That is a developed feed below the part's max, so the run reads
   ok by the rule of item 1. The rule did not change.
   - *Why both numbers.* The ladder fits a level by the flat law: the
     groove's width at the level less the leave must hold the tool's
     6 mm plus the leave on each side. With a leave of 0.3 the lowest
     level that fits is above the skin, at each stepdown. With 0.1 it
     is near 9.7. A stepdown of 0.25 puts one level on the skin's
     allowance (10.1) and the next in that window (9.85).
   - *Records.* `wrapped.camproj` and `wrapped.nc` come from `cargo
     xtask catalog --case multiaxis/wrapped`. The README has the new
     numbers. `stamp_6168_tests` pins the two sides: the case as
     committed generates, and the same project with the old two numbers
     refuses by name. The case test pins the groove level in the posted
     program.
   - *Cost.* The rough has five levels, not one. `wrapped.nc` grows
     from 10765 to 17366 lines. The plain skin keeps 0.1 mm for the
     finish, not 0.3 mm.
   - Dropped: a smaller rough tool (it needs a tool and feeds from a
     cited source). Dropped: `expect = "refusal"`, because that removes
     the catalog's only posted A-axis program.

6. *Merge with #4967 (refresh of PR #6381, 2026-12-13).* Main's #4967
   made the Rotary Offset words name Rotary Offset, not the 3D Pocket
   ladder, and pinned it with
   `rotary_offset_allowance::the_skipped_levels_note_names_rotary_offset`:
   a grooved bar (groove 2 mm wide) in a larger stock cylinder, leave 0,
   read ok with a note. That case is the case of this issue: every level
   beside the model is too narrow, and the stock stands beside the
   groove. The law of #6124 and #6168 wins: the test now expects the
   refusal. The refusal keeps #4967's naming: its sentence starts
   "Rotary Offset cut no level beside the model", with the ladder's
   words after it (the ladder's own note still says "3D Pocket"; only
   the refusal renames it). `stamp_6168_tests` reads the same words.
   Dropped: keeping the note-and-cut on main's case (it is the silent
   "ok" that #6168 forbids); and a new case for the note (a part whose
   skipped levels leave no stock beside it already reads ok by item 3).

7. *V-groove (review of PR #6381, 2026-12-12).* The radial cover test
   took any hit facet with one vertex at the outer radius as a cover.
   At the single floor station of a V-groove, the ray from the floor
   meets the groove's own sloping wall, whose far vertex is on the
   outer skin, so the groove read covered and the run read ok. A hit
   facet now covers only when its radius AT THE HIT reaches the floor:
   the vertex radii blended by the hit's barycentric weights. A chord
   of a coarse outer wall still reads as that wall (all its vertex
   radii are the wall radius, so no chord sag), and a sloping groove
   wall reads its own depth at the floor station. Pinned:
   `a_narrow_v_groove_is_refused`, `an_asymmetric_or_wider_v_groove_is_refused`
   (asymmetric, 64 segments, wider, off-centre), and
   `a_v_shaped_bore_under_a_plain_outside_is_not_stock_beside_the_model`.
   The catalog `wrapped.nc` output is unchanged by this. Dropped: the
   exact hit-point radius (a 16-segment r5 chord sits at r4.90, under
   the 0.05 mm floor, so a plain covered bore would refuse); a minimum
   hit distance (any distance is tuned to one wall slope); the
   outermost-hit radius alone (same chord sag problem).

8. *Bar length (review of PR #6381, 2026-12-13).* The station offset
   of the cover ray was a fixed fraction of the bar length. On a
   2,400 mm bar it was 0.0024 mm, wider than a 0.001 mm V-groove, so
   both rays started outside the groove, hit the outer wall, and the
   run read ok. The offset of each vertex is now also at most a quarter
   of the smallest station extent of the facets that have that vertex,
   so the ray stays inside the vertex's own feature for each bar
   length. A vertex whose feature is too small for a ray beside it
   (offset under 1e-12 of the station scale) counts as open: the run
   refuses by name, it does not read ok. Pinned:
   `a_v_groove_is_refused_for_each_bar_length_and_groove_width` (bar
   24 mm and 2,400 mm, groove 0.001 mm and 0.1 mm). Dropped: a fixed
   absolute offset (a groove narrower than it reopens the same hole);
   a ray on the vertex station itself (the square-groove rim case of
   item 7's review). Item 9 renames the pin.

9. *Shallow V-groove (review of PR #6381, 2026-12-13).* Inside the
   feature was not enough: a 0.06 mm deep, 0.001 mm wide V-groove on a
   2,400 mm bar read ok, because the steep wall at the ray's offset
   rose over the cover floor. The offset of each vertex is now also at
   most half of its clearance under the floor divided by each own
   facet's rise per station on the vertex's meridian (`|n.axis| /
   |n.dir|`). So a sloping wall at the ray stays under the floor, for
   each depth, width and bar length. A facet that rises with no station
   run gives offset 0, and the vertex refuses. Pinned:
   `rotary_uncut_v::a_v_groove_is_refused_for_each_depth_width_and_bar_length`
   (floor r3.1 and r4.94, groove 0.001 and 0.1 mm, bar 24 and 2,400
   mm); with the clearance bound removed it goes red. The V-groove
   tests moved to `rotary_uncut_v.rs` (400-line files). Dropped: halving
   the offset until the cover fails (many more rays for each covered
   bore vertex); refusing each vertex under a steep facet (refuses the
   covered V-bore).
10. *End-only tessellation (audit and review of PR #6381, 2026-12-13).*
    `recess` checked only interior mesh vertices (`v_lo + inset < v <
    v_hi - inset`), so a full-length V-keyway tessellated with vertices
    only at the end stations read ok with stock standing.
    `rotary_uncut_surface::facet_sample` now also clips each facet that
    reaches under `floor` to `[v_lo + inset, v_hi - inset]` and
    `r_blend <= 0.5 * (r_min + floor)`, and tests its interior centroid
    with the same `point_open` cover-ray rule and station-slope bound
    (`dv_bounds` and `0.5 * clear * across / along`). Using blended
    vertex radii keeps coarse outer cylinder chords (`revolve(16, ...)`)
    above `floor` while catching end-only straight, shallow and oblique
    keyways, and keeping covered end-only bores ok. Pinned:
    `rotary_uncut_v::an_end_vertices_only_v_keyway_is_refused` (floor
    r3.0 and r4.90, both `rotary_offset_in` and
    `rotary_offset_developed`),
    `rotary_uncut_v::an_end_vertices_only_oblique_v_keyway_is_refused`,
    `rotary_uncut_v::an_end_vertices_only_v_bore_tube_stays_ok`, and
    `rotary_uncut_v::a_stepped_shaft_windowed_to_its_smaller_plain_section_stays_ok`.
    `rotary_uncut_surface::window_rho_max` computes `rho_max` inside
    `[v_lo, v_hi]` so a stepped shaft windowed strictly to a smaller
    constant-radius section reads ok rather than comparing against an
    out-of-window shoulder.
    `rotary_dflat::a_d_flat_bar_wraps_in_every_placement` had an r5.8
    through-end flat (`z = ±20`, outside `±12`) whose 0.5 mm stepdown
    skipped every level beside the flat (`5.9 mm` has zero pocket width
    at `5.8 mm`, `5.6 < bottom_z`) and only passed because no vertex sat
    inside `±12`; updated it to wrap with D1.5 and stepdown 0.15 (which
    cuts into the r5.8 flat at `6.00 mm`), and pinned the stepdown 0.5 D2
    refusal by name.
    Dropped: testing raw Cartesian chord-midpoint radii (same 16-segment
    cylinder chord-sag false positive as item 7).
    Item 11 changes three parts of this item: the window interval, the
    place of the D-flat refusal pin, and the offset 0 of item 9.

11. *Flatness by the part's size, the window interior, the D-flat pin
    (safety-floor review of PR #6381, 2026-12-13).*
    - *The false refusals.* A stepped-bore tube under a plain r5 outside
      refused when it was turned (30 deg about X, or laid at 20 deg in
      XY) and when its bore step had a 1e-11 mm bevel. A turn spreads
      the stations of a radial face by about 1e-15 mm. The exact tests
      `e > 0.0` and `q_vmax <= q_vmin` then read the face as a wall that
      rises with no station run, gave the cover ray offset 0, and the
      vertex counted as open with no ray cast.
    - *The rule now.* `rotary_uncut_surface::flat_tol` is 1e-12 of the
      part's size: the largest coordinate, station, radius or window
      span. A facet that can cover (one vertex reaches the floor) is
      axially flat when its station extent is at most that tolerance,
      as the review asked. A facet that cannot cover (each vertex under
      the floor) is flat when the ray bound it would give is at most
      that tolerance: a quarter of its extent in `local_side`, the
      sample's `dv_bounds` in `facet_sample`. Only a facet that can
      cover bounds the ray by its slope. `point_open` uses the same
      tolerance for "too small to cast a ray". So a facet under the
      floor never gives an offset too small to cast, and a bore under a
      plain outside is judged by its ray in each placement.
    - *Why the wider test for a facet that cannot cover.* With the
      extent test alone, a bore-step bevel between 1 and 4 times the
      tolerance (3e-11 mm on the 24 mm tube) still refused: not flat,
      and a quarter of it too small to cast. The reading with that one
      rule for each facet is red on
      `a_bevelled_bore_step_is_not_stock_beside_the_model` at 3e-11.
      Such a facet cannot hide a point: its blended radius is under the
      floor at each hit. Its bound only keeps the ray inside the
      feature. A feature narrower than 1e-12 of the part holds no
      stock that a tool removes.
    - *What stays refused.* A facet that can cover keeps the slope
      bound and the offset 0 of item 9 unless its whole extent is
      rounding noise. The outer grooves stay refused in each placement
      and with each wall bevel.
    - *Window.* `window_rho_max` read the closed interval `[v_lo,
      v_hi]`, and `recess` the interior. A stepped shaft windowed flush
      at its shoulder (r6 on -16..4, r5 on 4..20, window 4..20) read
      r6 from the shoulder face that only touches the window, and
      refused the plain r5 section. Both now read
      `rotary_uncut_surface::interior`: the ends moved in by
      `max(1e-9 * span, 1e-9)`, and a facet with `vmax <= lo` or
      `vmin >= hi` is outside.
    - *400-line files.* The shallow through-flat refusal moved from
      `rotary_dflat::a_d_flat_bar_wraps_in_every_placement` to
      `rotary_uncut_v::a_shallow_through_d_flat_that_no_level_cuts_is_refused`.
      `rotary_dflat.rs` is 411 lines, as on main: this PR adds no line
      to it. Not done here: a split of that file under 400 lines. It
      was 411 before this PR, and a split is a change of its own.
    - *Pinned.* `rotary_uncut_flat` (new file):
      `a_turned_stepped_bore_tube_is_not_stock_beside_the_model` (four
      placements),
      `a_bevelled_bore_step_is_not_stock_beside_the_model` (bevels 1e-14
      to 0.2 mm, standing, tilted and laid),
      `a_bore_groove_up_to_the_floor_is_not_stock_beside_the_model`
      (walls that can cover, and sloped walls 1e-11 mm under the floor),
      and the controls
      `a_turned_outer_groove_on_a_tube_is_still_refused` and
      `an_outer_groove_with_bevelled_walls_is_still_refused`.
      `rotary_uncut_v::a_stepped_shaft_windowed_flush_at_its_shoulder_stays_ok`.
      Mutations, each red: no facet samples (the two end-only keyway
      pins, the D-flat refusal pin, the bevelled-wall control); the
      part's whole `rho_max` in place of the window's (the two stepped
      shaft pins); tolerance 0 (the bore groove pin, turned); the
      extent test for each facet (the bevel pin at 3e-11); the slope
      bound from each facet (the bore groove pin, sloped).
    - *Found, not changed.* A bore-step bevel of 1e-6 to 3e-6 mm on a
      bar tilted 30 deg about X is refused by the wrap's closed-solid
      check ("the mesh is open"), before this refusal is read. That is
      the vertex weld of `rotary_seam`, which this PR does not touch;
      the refusal is by name. The bevel pins do not read that band.
    - Dropped: the extent test for each facet (red, see above); an
      absolute tolerance (a long bar's rounding passes it); skipping
      each facet that cannot cover in `local_side` (its extent keeps
      the ray inside a narrow groove's floor on a long bar, item 8).

**Why.** A result that leaves the stock cylinder standing at every
level beside the model must not read ok (Prime Directive). #6156
refuses that case for 3D Pocket and Multi-Axis Rough and leaves Rotary
Offset as this follow-up.

**Considered and dropped.**

- Calling `open_side::uncut_beside` from the Rotary Offset arm. That
  test is a 2D silhouette. The unwrapped stock is a radius.
- Refusing inside the ladder. The same ladder serves a part whose
  stock is its own skin, and those levels above the model are the cut.
- Refusing on the note plus an outer stock radius alone. That also
  refuses the allowance sleeve around a constant-radius bar, whose
  levels above the skin are the cut.

**Cost of a change.** The 0.05 mm margin is the app's wall margin. A
different margin, or a refusal that also fires when the stock is the
part's own radius, changes which runs read ok.
