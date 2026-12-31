## #9833 - A fixture that stands still beside a lone rotary table is judged at the turned pose

**What was decided.** On a machine with one rotary only, a table, a 3+2
operation takes the line of that table for the steel that stands still (way
A of the issue). The line goes through the stated rotary pivot of the setup,
along the stated direction. `fixture::fixed_rotary_axis_of` gives it, so the
warnings of the generation, the link planner, the clearance report and the
post gate read one line. Steel that turns with the part keeps its reading in
the frame of the part, and a rotary operation keeps the line of #9702.

**What is refused by name** ("a fixture that stands still is not judged:
..."), on a path that leans and with steel that stands still:

- a pose that no turn about the line stands upright. The sweep gives no
  verdict there, and the law then went back to the frame of the part;
- a table line that is vertical or leaning, that has no stated axis, or that
  a stated pivot or offset moves off the WCS origin;
- a rotary that does not state if it turns the part or tilts the head (a job
  saved before #804). It is judged only when the two cases agree: clear in
  both posts, and struck in both reports the strike. The message says to load
  the machine again, which states it. When the setup does not state its WCS
  origin from the rotary pivot either, the job is refused, clear or not: the
  line of the table is not known, and the pivot refusal of the post (#5455)
  does not see a rotary that states nothing.

**From the reviews of #9810** (a table under a tilting head): the line of the
head must stand on +X or +Y, as the line of the table does. Before, a head
line a little off its axis was read as the exact one. The job is refused by
name when the table turns and a fixture stands still.

**Why.** The gate read the clamp as if the table did not turn. On `main`, and
on the shipped "LinuxCNC 4-axis" file, a program that runs the tool into the
clamp posted, and the clearance report said "pass".

**Considered and dropped.**

- Way B of the issue: the path in the frame of the machine, as #9778 does for
  a table under a tilting head. The letters of a tool below the horizontal
  (A45 B180) are not a table angle there, and a line along -X (the microARC)
  would be refused.
- A refusal of each job with a rotary that states nothing. The derived machine
  table stands still too, so each such 3+2 job would stop, clear or not.

**Limits that stay.**

- The derived machine table is steel that stands still, so these refusals can
  also stop a job that has no clamp.
- A machine with two or more rotaries that do not nest and are not an A/B pair
  of a table and a head keeps its reading.
- The clearance report says "not computed" for a rotary that states nothing,
  and for a table whose setup does not state its pivot. The post gate still
  judges the two cases of the first, and refuses the second.

**Cost to change later.** Low: `fixture_lone_table` (app) selects the machine
and says the refusals; `verify::unstated_on_line` (sim) finds the pose.
