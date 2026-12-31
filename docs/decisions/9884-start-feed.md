## #9884, #9696 - a new milling operation runs at most the feed of its tool

**Decided.** A new milling operation for which nobody gives a feed takes the rule that a face to size
has since #9636. It stores the numbers that a new operation always stored, 1200 and 300, with the mark
that nobody gave them. What runs is the lower one of the stored feed and the feed of the tool for the
material in force: the row of the material, else the feed of the tool. The plunge feed is at most a
quarter of that. It is worked out each time the operation is read, so a later tool or a later material
needs no new start value (#9696), and nothing runs faster than before.

- **Only a row that names the material gives more than 1200**, as before. Such a row leaves its number
  stored. A tool without a row gives 1200 at most then, also when it states no feed. A Face stays as
  #9636 has it and runs the stored number there. A Slot Undercut stores no row, so it runs 1200 at most.
- **Which kinds:** each milling kind with a cutting and a plunge feed, Slot Undercut too. Not a Drill and
  a Thread, which have a rule of their own (#2598), and not the turning kinds (#9631).
- **Which doors:** the window with its own ways (ribbon, "machine this pocket", guided setup, sheet
  job), `add_operation`, a pocket of `detect_pockets`, a quick op and the Bore of a hole pattern. A feed
  that the caller names is given, each one alone. A test names each place that makes an operation. A
  paste, a duplicate and a recipe take the marks of their operation along. An operation of a saved
  project has none and stays as it is.
- **The operation graph** hands over all parameters as they run. It says which port the user edited, so
  that feed is given, also with the number that stood there, and no other one. For a Face it stays as
  #9636 has it.
- **A tool that states under 10 mm/min** (or the row of it in force) gives no feed to a new operation (#9497).
  The start values would run it at many times its feed. The low feed itself goes wrong in the post: an entry can
  take a tenth of it, and a post rounds it to zero or over a limit of the machine. So the post waits, by name,
  until the user types the feed and the plunge feed; the line names the one that is still open. A tool or a row
  of F10 or more frees it too. Until then the operation shows and simulates what it did before. With both feeds
  typed, each check is as it was. A project keeps this. No released version wrote the mark, so an operation of
  an older project has given feeds.
  Dropped: to run the low feed and to check how each post rounds it. No check foresees what an own post does.
  A Face has no such entry and keeps the rule of #9636, which holds it to at least 1.
- **A tool that states no feed** (none, zero, no number) leaves the start values, and the operation says it. It
  uses the chip load warning (`chip_pair`), as #9631 does for an insert, so the gate, each post, the operation
  row and MCP show it. That note never refuses. The line of a slow tool goes the same way, and it does.
- **A speed that the machine holds** (#7569): the edit of a tool is judged at the stored feed of each new
  operation, 1200, as before. A tool can have more than one operation, and an edit that goes in changes
  all of them, so a lower feed of one frees no edit here. A Face is judged as it runs (#9636); a plunge
  feed over the limit that the user gave keeps the refusal that its stored feed had.
- **A check that reads one feed** of the operation (the spindle power) reads the highest feed that cuts:
  a ramp feed or a finish feed that the user gave can be over the feed of the tool. It never reads more
  than the stored feed.
- **Another kind** keeps the marks where it can have them. A pocket that becomes a contour stays at the
  feed of its tool. Before this, a face to size lost its marks there.
- **Files.** An older build reads a mark on a Face only: it would run the stored F1200. So a project
  with a mark on another kind has version 116, and a library with such a recipe version 4. An older
  build refuses both by the version. A file without such a mark keeps the version that it had. A mark
  that somebody puts in a file of an older version is not taken, and the open says it (for a recipe
  library: a line in the log).

**Why.** Each new operation started with F1200 and a plunge feed of F300, with each tool that has no row
for the material. A tool that states F600 cut at twice its feed, and nothing said it.

**Dropped.** The feed of the tool as a new stored start value: each door, each later tool and each later
material then needs its own rule, and one that has none keeps the feed of before. A feed above 1200 from
a faster tool: it can make a job faster that nobody looked at. The user can type it.

**Cost to change later.** The rule is in `open_feeds.rs`; the stored numbers need no change.
