## #9847 - the posted way out of a tilted head holds the post

**What was decided** (the order is in the comment of `sarge-coordinator` on
#9847: hold first, by name)

- After an operation the posts send Z home while the head still has the angle
  of the operation. The law `operation::tilted_retract` moves the whole tool
  straight up from the last position of each operation that leans, against the
  part, the stock that stands and the fixtures. What it meets is a
  `Warning::TiltedRetract`, which holds the post.
- **Each operation is read, not only the last one.** The Fanuc post writes the
  retract between each two operations.
- **The law reads the way up, not the words of one post.** Fanuc and Doosan DNM
  go straight up in Z with `G28` and with `G53`, and so does each other shipped
  post that turns a head back. The one exception is the shipped Heidenhain
  Klartext post, which goes back along the tool. It is known by its digest, as
  the first traverse law knows it.
- **The finding is live.** It is never kept with the path. So an undo, a loaded
  file and a path from before this law are read as a new path is.
- **Only a stated table clears a machine.** A machine whose tilting rotaries all
  turn the part is not read: Z goes along the tool there. A rotary that states
  nothing is read as a head (as in #9702). With a table and a head together, up
  is turned by the last posted angle of the table
  (`fixture_table_head::up_at_end`).
- **With #9841.** A table that can wrap comes to the last pose of an operation on two
  ways, and the pose is the same. So up at the end is one direction, read from the
  posted angles. The turn itself is judged on each way by the fixture law, as #9841
  says. The way up against a fixture goes through the same reading, on each way.
  `the_other_way_round_and_the_way_up_are_each_judged` has a job for each of the two
  laws alone and one job where the two speak.
- **The stock is first the uncut stock.** If the way up meets it, the stock grid
  of the program ahead can clear it. A grid that cannot be read clears nothing.
- **A cut that is not in the program clears nothing.** `rest::prior_plan` keeps the
  cut of a suppressed operation, because a path was planned with it. That is safe
  only where the post gate names the suppressed cut
  (`active_program::suppressed_dependencies`, #9475), and the gate does not name it
  for a usual tilted operation. So each reader that judges at the post, and not at
  Generate, asks `rest::posted_plan`. It refuses the plan by name while an operation
  ahead with a cut on record is suppressed. A deleted, a moved and a not generated
  operation is not in the chain, which is read live. The readers of the program
  ahead, as they were read for this rule:

  | Reader | A suppressed cut ahead |
  |---|---|
  | `tilted_retract::cut_away` (this law) | was credited; now `posted_plan` |
  | `cutting_bite::bitten` (the spindle power estimate of the post) | was credited, and the gate does not name it for a 3+2 operation; now `posted_plan` |
  | `rest::standing_stock` (`standing_clear`, `standing_top`, `standing_way`, the setup probe) | left out by its own walk |
  | The body that is carried into a setup (`carried_stock`, `entered_body`) | named by the gate for each operation (#9143) |
  | The readers at Generate (`drill_prior`, the rest grids, `CutsThere`, `SharedCuts`, `DrillsAhead`) | named by the gate where the operation is not tilted, and for a tilted 3D Pocket and Drill; another tilted operation does not get these cuts |
  | `rest::opened`, `wall_passes`, `prior_cuts` | left out by their own walk |

- **The text names a repair that can work.** On a hit the law reads the way up again
  from further out along the tool, by a quarter, a half and the whole size of the
  work. Only if one of these is clear does the text ask for a larger clearance
  height. Near 180 degrees the tool then only goes further down, so the text asks for
  a smaller head angle at the end, or for a table that turns the part. A rotary that
  states nothing is still read as a head, and the text then asks for the machine
  file.
- **A tool that points down or to the side and stands in the uncut stock already**
  is not held for the stock by this law. It stands where the program cut before,
  and the laws of the path judge that place. They also hold it where stock stands
  **over** the tool, so that the way up goes through a roof. Two such jobs were
  run, and this law alone lets each of them go:

  | Job | Last position | Held by |
  |---|---|---|
  | 3+2 slot at B90 in the floor of a side slot, stock over it, clearance inside of the first slot | in the slot, 90 degrees | `first_traverse_low` and `rapid_in_stock` |
  | The same, clearance out of the stock | beside the stock, the way up is clear | `rapid_in_stock` |
  | Rotary Parallel over the upper side of a bar in a wide block, clearance in Z and no clearance radius | beside the bar in the block, under its top, 67 degrees | `rapid_in_stock` |

  `first_traverse_low` reads the clearance of a 3+2 plane against the highest
  point of the stock along the tool. `rapid_in_stock` reads the rapids that go to
  and from the clearance. A rotary clearance radius inside of the stock is refused
  when it is set. The tests `stock_over_a_side_slot_is_held_by_the_laws_of_the_path`
  and `a_rotary_pass_that_ends_in_a_wide_block_is_held_by_the_laws_of_the_path` pin
  the laws by name, so a change that takes one of them away is seen.
- What cannot be read holds the post as "cannot be judged". The text does not ask
  for a larger clearance height, which does not help. It has three forms: what the
  rotaries of the machine turn is not known (load the machine again, or correct
  its file), the machine says it and this law does not read the line of its table,
  for example along -X or -Y (use a direction that needs no turn of the table), and
  the tool or a shape cannot be read (check them).

**Why.** The retract is written by the post, so no law of the path saw it. In
the job of the issue the tool goes 4.7 mm into the part, and `verify` said ok.

**Considered and dropped**

- A change of the posts (first out along the tool, then up). It changes posted
  programs, so it is a second step with its own issue.
- A read of the angle alone ("past 90 degrees is refused"). It refuses jobs that
  are clear, for example the job of the issue with a clearance 15 mm over the
  stock.
- The stock grid of the program ahead also for a tool at 90 degrees or less that
  stands in the uncut stock. The grid keeps the stock over a side slot, so it holds
  these jobs too, but no job was found that needs it, and it is one more way to
  hold a job that is clear.
- A plan that leaves the suppressed operations out and keeps the others. It holds
  fewer right jobs, but it is a second reading of the chain with its own stock keys.
  An operation that is not tilted is refused by the gate in the same case.
- An angle over which the text does not ask for a larger clearance height. The angle
  depends on the size of the work, so the way round itself is read.
- A finding that is made at Generate and kept with the path. A saved path would
  then go round it.

**Limits**

- A mill-turn machine is not read.
- The cut of the operation itself does not clear its stock, and a member of a
  pattern folder is read against the uncut stock. The two can hold a job that is
  clear. A larger clearance height posts it.
- A leaning operation ahead in the same setup makes the stock grid unreadable, so
  nothing clears the uncut stock then. This held 1 right job of 700 random ones in
  the review of PR #9885: an upright cut takes the side away, then two equal leaning
  slots follow, and the second one is held. 5 mm more clearance posts it.
- A suppressed operation with a cut ahead stops the credit of each cut ahead, also of
  the ones that are in the program. A larger clearance height posts the job, and so
  does a deleted operation in place of a suppressed one. The text of the hold does not
  name the suppressed operation.
  `a_second_suppressed_operation_stops_the_credit_only_with_a_cut` pins this.
- A tool at 90 degrees or less that stands in the space of a suppressed cut is held by
  the laws of the path, not by this law.
  `a_tool_that_stands_in_the_space_of_a_suppressed_cut_is_held_by_the_laws_of_the_path`
  pins this for one job.
- In a setup that takes its stock from the setup before it, no cut of the same setup
  clears the stock: a carried stock has no sure grid.
- Whether a larger clearance height is a way round is read for the size of the work
  only. A still larger one can be clear where the text does not ask for it.
- The way up is read as a straight move of Z only, as the posted words say.

**Cost to change later:** low. The law is one module and one call. A post with a
safe way out needs one more exemption beside the Klartext one.
