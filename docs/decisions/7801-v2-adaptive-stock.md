## #7801 - V2 2D Adaptive: stock to leave and stock above Top of Part

**Decided.** Under DEBUGGING V2 PATHS, 2D Adaptive (Spiral) leaves the stock
to leave on the walls, and plans its levels from the true stock top where the
stock stands over Top of Part. This is the first slice of #7801. Both options
work as they do for 2D Pocket (#7793), so the two kinds of V2 agree.

| Option | V2 | How |
|---|---|---|
| Stock to leave | planned | Each outline is moved in by it (`Region::offset`), and the recipe keeps the tool disc off the moved walls: the tool centre stays the tool radius plus the stock from the true wall, and the finish lap comes to that. `PocketParams::validate` refuses a negative one. |
| Stock above Top of Part | planned | The ladder starts at the stock top of the job (`Approach::stock_top`, the highest stock in the frame of the parameters), so no level takes more than one stepdown of stock. `validate` refuses a clearance or retract plane under that top by name. |

- 2D Adaptive has one stock to leave, on the walls. It has no field for a
  stock on the floor, on either planner.
- **An outline that the stock fills or splits is refused by name**, with its
  number in a job of several outlines (#7800). The move is made for each
  outline alone, so it cannot drop a small pocket without a word. Dropped:
  a move of all outlines at one time, which can.
- **The load is read over the true walls**: the stock to leave is stock, and
  a tool that came into it would read it. Dropped: reading it over the moved
  walls, which hides that stock. The measuring grid lies otherwise over the
  two walls, so the readings differ by grid noise. In the probe both accept
  and refuse the same jobs, and 2 of 75 paths get another spiral step. On a
  small tool the true walls can refuse a job that the moved walls plan: a
  round pocket of radius 1.875 with a D1.5 tool, a load of 25 % and 0.05 mm
  to leave reads 27.7 % against a bound of 27.5 %. On a grid of half the cell
  the same path reads under the bound, so no stock in the wall is cut there.
  V2 keeps the stricter reading (pinned with both grids:
  `the_load_is_read_over_the_true_walls_where_that_is_stricter`). A finer
  grid changes the load check of each Adaptive, so it is not in this slice.
- The recipe gets the moved walls with no stock to leave, so the levels and
  the finish laps are those of that job (one job is pinned move for move).
- The authored cut window (Top of Part over Bottom of Part) is checked before
  the ladder is raised, as #7957 decided for 2D Pocket.
- The refusal of stock above Top of Part stays in `v2/pocket.rs` as the
  backstop of the raise: a ladder that does not start at the stock top is
  refused, never planned through the stock. The raise (`ladder_top`) has no
  condition, so the backstop cannot fire today, and no test can reach it.
- **Stock under Top of Part does not lower the ladder** (pinned): the levels
  step from Top of Part, as the operation sets them.
- **The raise has no tolerance**, as for 2D Pocket and 2D Offset, which use
  the same line. Stock a hair over Top of Part (5e-7 mm) on a depth of whole
  stepdowns thus adds one level at the floor that cuts almost nothing. It is
  safe and slow; a tolerance would change the three kinds, so it is not here.
- **The raise reads the stock of the setup, not the cuts of an earlier
  operation**, as for 2D Pocket. After a Face, the first levels can run in
  the air that the Face left, and a clearance or retract plane under the raw
  stock top is refused. No level is deeper than one stepdown.
- **No "Top below stock" note on a raised ladder.** The note says that
  approach rapids may enter uncut stock. No rapid of this ladder comes under
  the stock top, so the note is judged against the top that the ladder
  started from (`noted_top`): 2D Adaptive, 2D Pocket and 2D Offset under V2.
  The old planner keeps the note.
- Where the tool does not fit in the outline that the stock to leave moved
  in, the refusal also says to lower the stock to leave.
- The old planner keeps a level at Top of Part under raised stock; V2 steps
  from the stock top by the stepdown, as 2D Pocket does. So the first level
  of the old planner takes all the stock over Top of Part in one cut
  (`cut_levels_under`), and no level of V2 takes more than one stepdown.

**Still refused by name, under #7801.**

| Option | Why it is not in this slice |
|---|---|
| Conventional milling | The finish laps need the direction of the shared finish stage, which #7795 adds for 2D Pocket. A recipe PR changes no shared stage. |
| Helix pitch, pass start Inside | #7794 plans them for 2D Pocket first. |
| Plunge, Ramp, pre-drilled entry, the approach settings | The spiral recipe takes only a helix that is centred on its entry point (`RECIPE_ENTRY_OFF_SEED`). |
| Start picks | The entry choice of the kernel can hold a picked point; the pick is not wired and has no law yet. |
| Exit picks, pass start Outside, turning-point blends, corner relief, rest machining | Not studied for the spiral yet. |

**Stamp.** No salt. `settings_planned` now reads an Adaptive that leaves stock
as planned by V2, so its stamp gets the digest of the V2 choice
(`planner-v2-8181`): a path of the old planner that stayed current under V2
reads Stale there one time (pinned). Under the old planner no stamp changes.

**Laws.**

- motion `adaptive_v2::stock_tests`:
  `the_stock_to_leave_stays_on_the_wall_of_each_outline`,
  `the_stock_to_leave_is_the_job_of_the_walls_moved_in_by_it`,
  `the_load_is_read_over_the_true_walls_where_that_is_stricter`,
  `the_stock_to_leave_hides_no_pocket`.
- app `planner_compare::adaptive::stock`:
  `v2_adaptive_leaves_the_stock_to_leave_on_the_wall`,
  `v2_adaptive_plans_its_levels_from_the_true_stock_top` (with both
  options), `v2_adaptive_keeps_its_levels_from_top_of_part_over_lower_stock`,
  `v2_adaptive_refuses_a_window_upside_down_and_a_plane_under_the_stock_top`,
  `v2_adaptive_refuses_a_stock_to_leave_that_fills_the_pocket`,
  `an_adaptive_with_stock_to_leave_reads_stale_under_the_other_planner`.
- app `generate::v2::pocket::tests`:
  `the_top_of_the_note_is_raised_only_where_this_ladder_is`.

The mutations and the numbers of the probe are in the PR.

**File sizes.** `adaptive_v2.rs` was at 400 lines. The outlines and their
place in a refusal move to `adaptive_v2_outlines.rs`.

**Cost to change later.** Low: one function of the motion module and two small
functions of the adapter.
