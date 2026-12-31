## #9519 - camcraft-sim check: the end of a cutter in the T map

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **The T map states the end of a cutter**: `flat`, `ball` (as before),
  `corner=<radius>` for a bull nose and `point=<angle>` for a drill. These
  are the ends that the stock check has cut for a sim job since #2588. The
  stock engine does not change.
- **One place holds the end.** The bull corner and the drill point are in
  the tool record (`ToolSpec`), for a T map and for a sim job. Before, a job
  kept them in two maps beside the record, and a T map had no place for
  them.
- **A tool with no end word is cut as a flat end, as before, and a note
  names it.** The exit code does not change. A NOT JUDGED line was the other
  choice. It changes the exit code of each run whose T map states no end,
  and a sim job with a tool of no kind has a note also
  (`docs/decisions/2588-check-from-job.md`). The note names the tools that
  the program uses. It does not name a touch probe, which cuts nothing.
- **Why the note is there.** A flat end removes the most stock. A drill
  point or a bull corner leaves material, and a later move into that
  material is read as a move in air when the tool is cut as a flat end.
- **A drill has an edge at its centre**, as a `ball` tool has. The word
  `no-center-cut` of the caller stands.
- **The values that are refused:** a corner radius that is not under half
  the diameter (a ball end has the word `ball`), a point angle that is not
  over 0 and under 180 degrees, and more than one end on one tool. A point
  angle that draws no cone is refused also, for a T map and for a sim job:
  the length of the cone on the tool is not a finite number (an angle of
  `1e-306` degrees or less on a 10 mm drill). The stock engine refuses such
  a cone, and the run then had a NOT JUDGED line of the stock check with the
  words of the engine. One function makes this decision for the T map and
  for the job.
- **A spot drill and a chamfer mill with a sharp point are `point=` tools.**
  Their cone is the cone of a drill, and the tool has its full diameter over
  it.
- **Not done here:** another tool that is not a cylinder (a chamfer mill
  with a flat tip, a tapered mill, a T-slot cutter). The T map has no word
  for it. It is cut as a flat end of its diameter, and the note names it
  when it states no end. What the stock check does with the cuts of such a
  tool needs a decision of its own.
- **The words.** `point=` is the word of the report for the drill point ("a
  drill with a 118 degree point"). `corner=` is the corner radius of the
  tool records. `flat` is the opposite of `ball`.
