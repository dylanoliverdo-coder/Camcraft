## #9835 - A setup change lifts Z, names the next setup and stops, or it is refused

**What was decided.**

- The LinuxCNC option Retract None states no height. A stop between two
  setups with it is refused, and the message names the choices that work.
- LinuxCNC and Tormach write the name of the next setup and the stop only
  after a Z lift. With no safe Z they write neither.
- A setup name that the comment cannot hold, for example `()`, is still a
  setup change: `UNNAMED SETUP`. LinuxCNC, Tormach, Fanuc and Mach4 read such
  a name as no setup change, and stopped with no lift at default settings.
- In these four posts `PARAM SetupChange` alone stops the program with M0.
- One application test walks the built-in list: each shipped mill post lifts,
  names and stops, or refuses by name.

**Why.** The orders on the issue: a stop with the tool in the part is a safety
defect. A warning of a post script blocks the file in the application, thus
`msg()` is the refusal and no new mechanism is necessary.

**What was considered and dropped.**

- A lift to the clearance height for LinuxCNC with None. The user chose that
  the post writes no retract. The post does not guess against that choice.
- The same rule for the marker alone in the ten other mill posts. The
  application always writes `AfterOperation` beside `SetupChange`, and the
  scope on the issue is small. Only a stream made by hand shows the gap.
- `centroid-mill.cps` and `sinumerik-810m.cps` belong to #9798. The walk names
  them as an exception. The PR that merges second takes them out of that list.
- The lathe, wire, plasma, laser and sinker posts. The order is for the mill
  posts.

**What it would cost to change later.** Small: each of the four posts has the
rule in its own section-end function.
