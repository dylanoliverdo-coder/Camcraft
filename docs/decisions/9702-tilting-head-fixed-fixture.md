## #9702 - Tilting-head fixed fixtures checked against the leaning tool

**What was decided:** `fixture::fixed_rotary_axis_of` is split from `fixture::rotary_axis_of`. It gives the line of the fixed-fixture checks (`Workholding::axis` in `fixture_struck`, `fixture_clearance`, `operation::job` and `operation::generate`). The line acquits steel that stands still, so only a positive proof gives it: a rotary about the operation's line that states `turns_part: true`. If not, the result is `None`, and the clamp is judged as if the part does not turn.

- **A machine that does not state what a rotary turns** (`turns_part` missing, as in a job saved before #804, or a file of a user) counts as one that does not turn the part (the coordinator's decision: https://github.com/NeoTech/Camcraft/pull/9777#issuecomment-8171654398).
- **A vertical C stays**, as in `rotary_stated::lines_of`. The shipped `millturn.mch` has its head inside the C, so its C states `turns_part: false`. The spindle-C law (`verify::c_steel`) needs that line when C is at rest, and fails closed without it: a clean job was refused. A vertical line stands no leaning tool upright, so it acquits nothing.
- **No machine mounted:** the line stays, as before.
- Path generation and rotary geometry (`rotary_law::rotary_into`, `first_traverse::turned_axis`, stock simulation, the UI work turn) continue to use `fixture::rotary_axis_of`.

**Why:** With `Workholding::axis`, `posed_steel` and `clearance` turn each leaning move upright about the part axis, as a rotary table does. On a tilting head the part and the fixed clamps stand still and the head leans, so that turn hid shank and holder strikes on fixed clamps.

**Limit (#9778):** `None` reads the fixture in the frame of the part. That is the frame of the machine only while no table turns. On a B table under an A head, a full-round pass about X posts B180 on the table: the part turns, the fixed clamp does not, and the strike is not seen. No shipped machine file has this layout. `main` before this change posts the same program. #9778 has the job and the repair.

**The other readers of `turns_part`** were read (not tested) for the same fault. None of them takes a missing value as proof that the part turns and then acquits a fixture or the table, so none changed:

| Reader | A missing value |
|---|---|
| `first_traverse_table::tilting_all`, `work_tilts` | matches neither a table nor a head: the machine table is read, and a rotary kind answers to the two laws |
| `kinematics::turning_chain_geom` | no chain of turning rotaries: the fixed steel is read by the line of this decision |
| `first_traverse_posed` | the law of the turned work does not run; the law of the tilted plane reads the fixtures and the table. If the rotary does turn the part, that sweep is not read. As before |
| `tab_lift_last::turned` | counts as turning, and that only stops the raise of a rapid |
| `first_traverse_entry::ab_trunnion` | the same test as `trunnion()` in the shipped Haas post. It states the order of the posted lines, and only an upright 3-axis operation reads it |
| `cl::tilt_chain::posts_a_turn_short` | used only with a `Workholding::axis`, which a missing value no longer gives |
| `posting::index_swing::verdict` | the swing of the work is not judged; the project load names such a machine and asks for a reload (#813, #818). As before |

**What was considered and dropped:**
- `None` from `fixture::rotary_axis_of` itself on a tilting head: the path generation, the first-traverse law, the stock simulation and the setup alignment read it for the geometric axis.
- `turns_part != Some(false)`, the first form of this change: it took a missing value as proof and acquitted the clamp of an old saved job.
- `turns_part == Some(true)` alone: it dropped the C of `millturn.mch`.
- One yes or no for the whole machine, not a match of each axis with the operation's line: a mixed machine can turn the part about one axis and tilt the head about a different one.

**Cost to change later:** One helper (`fixed_rotary_axis_of` in `crates/app/src/fixture.rs`) and its call sites (`fixture_struck.rs`, `fixture_clearance.rs`, `operation/job.rs`). #9778 replaces the one line with the pose of each rotary.
