## #6462 - Rotary Guided (2/5): the operation kind

**What was decided**

1. **Stacked on #6461 and #6091.** The branch starts from the #6461
   kernel head (`3343fa8c6`, itself on #6299) and merges
   `issue/6076-side-chains` (PR #6091) for the multi-edge chain
   grouping (`side_chains.rs`). The one conflict, the module list of
   `crates/motion/src/multiaxis/mod.rs`, keeps both sides. The PR is
   stacked on PR #6576 (the #6461 kernel, which holds #6299) and PR
   #6091; its diff holds their commits.
2. **The kind appends.** `OpType::RotaryGuided` is ordinal and digest
   tag 51, after Center Punch: stored kind ids never move. The params
   are Rotary Flow's (tolerance, stepover or scallop, feed, plunge
   feed, climb, clearance and retract radii, lateral shift, lead, lag,
   max tilt, stated axis) plus `axial_window`, with no link style: the
   kernel links with Lift only. The seed is a ball nose, climb on, no
   window.
3. **No project version step.** The file arm `rotary_guided`
   (`RotaryGuidedDto`) is a new variant, as the laser profile and the
   center punch were: an older reader fails on the unknown variant by
   name (the v43 note in `file.rs`), and no older file names the arm,
   so nothing migrates. Optional keys ride the file only when stated.
4. **The axial window's frame.** `[from, to]` is in mm along the axis
   from the work offset origin, with the axis's dominant component read
   positive, so an X axis reads WCS X whichever way the judged line
   points (`rotary_guided_arm::kernel_window`). The kernel's own window
   is measured from the axis origin; the arm converts. An inverted or
   non-finite window is refused by the sane door (the loader and the
   command), and a window that misses the model by the kernel, by name.
5. **Guides are the op's chain picks, joined end to end.** The arm
   reads the selection through Rotary Flow's slot (`drive_chains_of`)
   and #6091's grouping: picks that share a corner join into one guide.
   Faces and points are refused at the pick (`mcp::pick::kind_door`)
   and at generate. DXF sketch chains are refused, as for Rotary Flow:
   a 2D drawing on the stock top has no azimuth about the rotary axis
   that means what the user drew. 3D curves of the model (on or off its
   surface) are taken.
6. **The same gates as the Rotary Flow arm.** In order: the ball-nose
   refusal; the stated axis through `axis_stated::judged_any_scoped`
   (#2772), else the fit; a lateral shift refused on a fitted axis;
   `rotary_gate::letter_gate`; the kernel; `plunge_solid::audit_posed`;
   `rotary_gate::stamp_spindle_c` with `Unwind::Radial` (the kernel
   links on the retract cylinder with the same emitter as Rotary Flow,
   #2828); `rotary_traverse::judge_about` for the turret's first rapid
   (pinned on a mill-turn's spindle C by a fixed steady on the station
   line, `refusals::a_steady_on_the_turret_station_line_...`).
   Lead and lag stay refused by the kernel (radial pose until #6467).
7. **The kind is on every list Rotary Flow is on** (verify's rest
   scan, the leave law, the rotary lift of the field eye, the material
   region and source, the fidelity and rotary laws, radial heights,
   heights, the setup sheet, posting's heights, WCS rotation and flip
   refusals, section mode, cutting feeds, the recipe and pick-kind
   tables, `rotary_stated`, `fixture::rotary_axis_of`). Picks are
   `NotTaken(PICK_OWED)`: user start and exit picks are #3330.
8. **The glyph and the property page land here, not in #6463.** The UI
   suite holds every kind to its own SVG-mastered glyph
   (`op_icon_table`) and to tab guards that agree with the fields drawn
   (`every_registry_kind_gets_its_tab_bar`), so a kind without them is
   red. The page (`rotary_guided_page.rs`) draws no tilt row and draws
   the lead and lag rows only when a project or MCP has stated them
   non-zero, so the desktop can set back to 0 what generate refuses:
   the pose is radial. The ribbon lists the kind by table order,
   beside Rotary Flow. The site reference section and picture also land
   here (`test_operation_reference` covers every OpType).

9. **The test bar follows its true flats (after #6461 `486509c8d`).**
   The merge of the kernel's fold note took no conflict. The suite's
   `common::twisted_bar` built each flat as one quad per 0.5 mm row;
   at the screw's twist each quad warped 0.56 mm and its two triangles
   folded 77 degrees along the diagonal, a sawtooth the true ruled flat
   does not have. Each flat is now 8 strips across with rows every
   0.25 mm (the #6461 pin's density; warp per quad about 0.03 mm). What
   moved, and why:
   - The golden `rotary_guided_microarc4.nc` (hand-change bar): the
     same 29 passes, the same links and A turns; 1388 cut lines, not
     1827. The passes over the old folds walked 70 to 82 points to
     follow the sawtooth; on the smooth flats every pass walks 46 to
     52. Pass and A words moved by thousandths (A-56.580 is A-56.588).
   - The hand-change note now reads station `-0.000` (the turn found
     between two samples rounds to signed zero). The pin reads the
     station as a number within 0.001 mm of the middle instead of
     matching the text.
   - The standing-screw refusals (C unwind) and the MCP and process-
     lane tests keep their words and counts.
   - New pins (`rotary_guided/screw.rs`), the screw laid on X on the
     microARC 4 at the scallop law's stepover: the BN-0600 (R3) gets
     the kernel's fold note ("tighter than the 3.000 mm ball radius",
     "use a ball of radius at most") and verify's scallop names the
     rest; the BN-0300 (R1.5, set to the mill's 10000 rpm) gets no
     fold note, verify holds nothing and the program posts. The BN-0300
     post is in the heavy lane (~60 s debug: 31 passes on the fine
     mesh). At the suite's own 2 mm stepover the BN-0300 is held by
     verify's ridge rest (0.22 mm), as it should be: 2 mm is wider than
     an R1.5 ball finishes a flat in.

**Found and not fixed here**

- **The C unwind and a limited C travel (#6703, corrected).** The
  guided links already count as clear: the kernel's last move feeds
  out to the clearance cylinder, and #6356's rule reads that last feed
  as at rest (measured on the standing screw bar: cut reach 6.010,
  rapid cylinder 22.0, a clear link start before every pass). A rewind
  shifts C by whole turns only, so a pass of C span S fits at any start
  angle only on a travel of at least S + 360. The screw bar's passes
  span 440.03 degrees: a 720-degree travel (-360..360) holds only the
  passes whose start lands in a 280-degree window, and refuses the
  first that does not by name (the pass from move 1386, -741.5..-301.5,
  needs k >= 2 turns to clear -360 and k <= 1 to stay under 360). The
  control pin `an_840_degree_c_unwinds_each_guided_pass_at_its_links`
  states -420..420 (800.03 rounded up) and passes with no kernel change;
  `a_720_degree_c_refuses_the_guided_pass_its_window_cannot_hold` pins
  the refusal, and the unwind law's own unit pin
  `a_pass_fits_every_start_angle_only_on_a_travel_of_its_span_plus_a_turn`
  states the rule. The earlier reading here (the exit feed counted as
  cut reach until the kernel took #6356's exit) was wrong. Dropped from
  #6703, possible follow-ups: splitting a pass with an extra Lift link
  so a travel under S + 360 can hold it (new motion behaviour), and
  taking Rotary Flow's stock-aware exit (feed to stock + 2r, then
  rapid) for the guided exit, which does not change the unwind.
- **A retract radius below clearance on a C machine.** The unwind law
  takes only the path's largest radius as clear, so Lift links on a
  retract cylinder under the clearance are not rewind points (Rotary
  Flow's law too). Refused by name.

- **Verify does not hold the BN-0600 on the fine screw.** The
  rest it leaves on the twisted flats' floor (0.35 mm at the scallop
  law's stepover) is a `Scallop` finding, which does not hold the
  post; the kernel's note names the fold and the ball that fits
  (#6461 decision 5b: a note, not a refusal). It is material left on,
  never a gouge.

**Considered and dropped**

- A project version step: the additive-variant precedent (laser,
  punch) refuses older readers by name already.
- Refusing lead and lag in the sane door: the door is a yes/no with no
  words; the kernel's refusal names the reason in the panel.

**Cost to change later**

The window frame is one function (`kernel_window`). The arm is one file
(`rotary_guided_arm.rs`, with the seed); `generate.rs` holds a 20-line
call.

**Review fixes (pre-review)**

10. **Whole blocks out of files past 400 lines.** The seed moved from
    `kinds.rs` to `rotary_guided_arm.rs` (as `punch_op` holds its
    seed); the file conversion to `RotaryGuidedDto::from_op` (as
    `punch_dto`); the sane door to `types/sane_rotary_guided.rs` with
    a one-line dispatch; the CLI test to `tests/cli/rotary_guided.rs`.
    Only the exhaustive match arms stay in the big files. No behaviour
    moved: the round trip stays byte-identical (pinned).
11. **An inverted window is refused by its key.** The field refusal
    (`field_refusal.rs`) now names `axial_window` ("From must come
    before To") instead of only the kind (pinned over MCP).
12. **The stepover words follow the kernel**: the largest distance
    between neighbouring passes' ball centres, at every station, the
    passes spaced unevenly (page hint and reference table).
