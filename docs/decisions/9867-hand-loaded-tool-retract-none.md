## #9867 - LinuxCNC with Retract None refuses a hand-loaded tool by name

**What was decided.**

- The LinuxCNC option Retract None states no height. A tool that is marked
  "manual load" gets no `M6`, so the control does not move Z for it either.
  The post refuses such a tool by name with None, for the stop to put it in
  and for the stop to take it out, and writes neither stop.
- One refusal for each hand-loaded tool. It names the tool, the operation and
  the choices that work: G53, G28 or G30.
- With None, the program header says that a hand-loaded tool is refused, but
  only in a program that has one. `programTools` gives the script the mark
  (`manual: true`), and only on a marked tool. Each other program keeps its
  bytes.
- With G53 and no stated safe Z, LinuxCNC writes no stop for a hand after its
  refusal.
- Fanuc and Mach4 with G53 and no stated safe Z refuse a setup change, and now
  write neither the name nor the stop, as LinuxCNC and Tormach do (#9835).
- Mach4 names a setup, an operation or a tool with the name `0` or `false`.
  Its comment cleaner read such a name as no name.

**Why.** The order on the issue: refuse by name for the way in and the way
out, and say it in the header. A warning of a post script blocks the file in
the application, thus `msg()` is the refusal and no new mechanism is necessary.

**What was considered and dropped.**

- A lift to the clearance height with None. The user chose that the post
  writes no retract. The post does not guess against that choice.
- Advice to clear the "manual load" mark. For a wired probe that sends the
  probe to the tool changer.
- A header line in each program with None. It changes the bytes of programs
  that have no hand-loaded tool.
- The first load at the program start as an exception. The post does not know
  where Z stands there.

**What it would cost to change later.** Small: one function in
`linuxcnc.cps` decides for the two stops.
