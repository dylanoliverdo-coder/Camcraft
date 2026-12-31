## #10211 - A fixture that rides the part, on a record that leaves open which rotary turns the part

**What was decided.** A machine has an A and a B rotary, and its record does not
state for one of them, or for the two, whether it turns the part (`turnsPart`).
A job with a fixture that rides the part is then refused by name when the
reading of the fixture depends on what is missing:

- **A move uses the two letters**, at one end or from one end to the other. The
  letters have B outside. If the real machine has A outside, the turn goes a
  different way.
- **A rotary that can be a table turns 180 degrees or more**, and its control
  can take it round the other way (the rule of #9841 and #9929).

The text is that of a fixture that stands still: "states for one rotary of its
A/B pair whether it turns the part, and not for A - load the machine again".

**A turn of one rotary alone keeps its verdict.** This is the second test of the
issue. The tool goes the same way round the part on each chain that the record can
be, so the letters are right. A jaw on that way is found, and a job with a jaw
beside it posts, as before. A fixture that stands still is refused for each lean:
its place does depend on what the rotary turns. So the two refusals are not
equal, and the reason is not the same.

**A record that states nothing for the two** (a project saved before #804) gets
the same rule. A 3+2 job that holds one tilt of one letter posts as before.

**The rule for the class.** Each law for riding steel that gets nothing from
`table_and_head`, and what it does now:

| Law | Before | Now |
|---|---|---|
| `fixture_posted_turn::readable`, the pose and the turn of the two rotaries | asked only for an A table under a B head | asked for each A/B pair: an open record as above |
| the same, for two tables or two heads whose lines the solver cannot read | the letters, no message | refused where the two letters are used and the record does not state B outside. For a post that writes A alone, each pair, with the test of #9934 |
| `fixture_table_head::riding_hits`, the other way round of a table (#9929) | nothing read, no message | the same function. `readable` refuses an open record before it |
| `pole_swing::of`, the way of the joints | the letters where the nest is not stated | no change. An open record is refused before the reading counts. Two tables or two heads with their lines and no stated order are #10157 (PR #10204) |
| the clearance report | a distance along the letters, and it can pass | the row says that the jaw is not judged, with the text of the gate. This is so for the refusals of #9934 too |
| `other_way_note` | no note | no change: an open record has no strike of the other way to explain |
| `up_at_end`, the way out of a tilt | refuses a half stated pair; reads a pair that states nothing as a head (#9847) | no change |
| `a_head_over_b_table` | steel that stands still only | no change |
| the warnings at generation | the letters, for each machine | no change: the post gate decides |

**No stamp changes.** The post gate, the pattern copies, the clearance report and
`get_fixture_findings` calculate this verdict each time from the machine and the
path. No saved verdict has it. An operation that is saved with no warning is
refused at the next post.

**Random run.** A judge with its own kinematics, 60,000 open records (full
records with fields taken out): 18,318 strikes named, 38,575 jobs refused by
name (7,235 of them have no strike), 3,107 clear, and 0 strikes that pass with
no message. 60,000 full records and 60,000 records with one rotary: 0 refused, 0
strikes that pass. The tests keep 3,000 jobs of each kind. With the laws before
this change, those 3,000 open records let 98 strikes pass.

**Considered and dropped.**

- To refuse each lean, as for a fixture that stands still. It is one line, and it
  holds right jobs: each 3+2 job on an old record with a vice on the table.
- To judge the job on each chain that the record can be, and to refuse only when
  the verdicts differ (as #9833 does for a lone rotary). With a rotary that states
  no line, the program itself is wrong on one of the chains (#10196). A clear jaw
  would let it pass.
- To take the chain from `parent` when `turnsPart` is missing. The solver of the
  post does not do it, and to load the machine again gives the two.

**Limits that stay.**

- Two tables that turn the part and can wrap are not read on their other way, also
  with a full record (#9929 reads a table under a head only).
- A turn of one rotary about a line that is not X or Y is not refused here (#9934).
- The index swing law does not judge a rotary that does not state `turnsPart`. The
  note at the load of the project says so (#813).
- The laws of the part itself (`part_pole_b`) read an open record by the letters.

**Cost to change later.** Low: `fixture_posted_turn` (app), and one call in
`fixture_clearance_gate`. No stored field and no file format changes.

### A rotary that is held, on a line that leans out of level

Added in the second round, for the finding of the two reviews of #9964
([5103420811](https://github.com/NeoTech/Camcraft/pull/9964#discussion_r5103420811),
[5103411813](https://github.com/NeoTech/Camcraft/pull/9964#discussion_r5103411813)).

**What was decided.** The solver takes a line up to about 2.6 degrees off X or Y
as if it were exact. #9934 read a head that is held at B180 as "not used", for
each such line. That is right for a level line only. Now one rule decides it, and
there is no list of angles: **a rotary is not used on a turn or a held pose only
when its stated line and the exact line put the tool on the same axis, at each
angle that the rotary goes through** (`fixture_lean_line::stands`, 33 angles from
the start to the end).

- Zero and a whole turn follow for each line. Half a turn follows only for a level
  line, and only for the rotary that carries the upright tool itself (the head
  under the table). The table carries a tool that leans, so there half a turn is not
  nothing.
- **How far the two may lie apart** is `SAME_WAY` of `swing_pieces`, 0.001 degrees:
  the step of an angle in a program. The laws already call two ways that stay that
  close one way (#9863, #9846). No new number was made.

**A line that leans out of level is asked on each pose** (`poses_read`), not only on
a move with a way of its own. The index swing law refuses such a line for a rotary
that turns the part. Nothing read it for a head. So these places read the letters as
the pose of the machine, and now they ask first:

| Place | What it took as nothing |
|---|---|
| `lines_in_use`, the turn of an A table and its head | the head held at B180 |
| `readable`, a path with no turn of its own | each held tilt. With a limited travel of A, the machine holds the tilt A-60 at A120 B180 |
| `readable` for a B table under an A head, for two tables and for two heads | the line was not read |
| `readable` on an open record (the first part of this file) | the same, where the letters are right on each chain |
| `fixture_table_head::read`, steel that stands still | a table that stays at zero: the line of the head was not read |
| the clearance report | the two kinds of steel: the row now has the text of the gate |

These places were read and did not change: `riding_turns` and `level` (they need the
two exact lines for each turn), `machine_path` (only after `level`), and `up_at_end` (a
table at zero gives straight up for each head line; a table at a whole turn on a line
that is off is refused there, which holds a right job and passes no wrong one).

**Checked.** A judge with its own inverse of the chain, its own choice inside the travel
and a rotation about each stated line, on random machines with lines up to 2.5
degrees off, held poses and limited travels of A. 20,000 jobs of each kind; the same
jobs on each version. In about 6 of 100 the travel permits no program.

| Lines, steel | `main` | first round | Now |
|---|---|---|---|
| lean, rides: strikes that pass with no message | 40 | 38 | **0** |
| lean, stands still: the same | 8 | 8 | **0** |
| level and off X or Y, or exact | - | - | each verdict is that of the first round |

**Right jobs that are held now.** The tool does not touch the steel, and the laws of
`main` pass the job. New in this round, of the 20,000 with steel that rides the part:

| Kind | Rides | Stands still |
|---|---|---|
| a table leans: the index swing law refuses the whole post on `main` too | 1,532 | 385 |
| a head leans, and it alone is tilted | 318 | 195 |
| a head leans, and it is tilted with the other rotary | 375 | - |
| a head leans, and it is held at half a turn, alone | 249 | 173 |
| a head leans, and it is held at half a turn with the other rotary | 52 | - |

They are held because the tool really stands up to 5 degrees off the pose that is
read. No machine file in `assets/machines` states such a line. A line that leans by 0.0005 degrees
or less at B180 is inside the step and holds nothing.

**One verdict of a level line can change:** a rotary that is held within about 0.02
degrees of zero, on a line that is 2.5 degrees off. The tool is then right to the step
of the program, and the job is no longer refused.

**Considered and dropped.**

- The repair of the reviews (B180 counts only when the line is level). It closes the
  turn. It does not close a held tilt at A120 B180, a B table under an A head, or steel
  that stands still.
- To read the tool about the stated lines and to judge the job. The program itself has
  the wrong tool axis then, and a clear jaw would let it pass.

**Limits that stay.**

- **The case of the note on #9964**
  ([5103411819](https://github.com/NeoTech/Camcraft/pull/9964#discussion_r5103411819)): a
  machine with a solver pair, a head held at B180 and a head line that is a little off
  level. #9964 alone passes it with no message. This change refuses it. If #9964 is
  in a release without this change, the case is open there.
- A level line that is a little off X or Y, up to 2.6 degrees: one rotary that tilts
  alone, and a held tilt of the two letters, are read about the exact line, as on
  `main`. In the random run 4 (rides) and 3 (stands still) of 20,000 strikes pass by
  this (#10231).
- A rotary kind that holds the tool on its head (A0 B180) on an A table under a B head:
  a clamp that stands still is read with the table at A180. The lines are exact, and the
  laws of `main` have the same (#10232).
