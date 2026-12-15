## #6238 - The Issues card shows the post gate's stock-sim refusal before Post

**Decided:** a new row source, `issues_card/sim_rows.rs`, reads the post
gate's stock-sim clause (`posting::sim_clause`) and adds a Failed row with
the gate's own text for its refusal (a gouge only the sim finds, a cut into
a kept part, a program nothing judged) and a Note row for a line the sim
did not judge. The sim runs only where the collision check would pass on
the stored warnings (every operation judged, no stored hit), the same rule
as the Checks tab's collision row (#6259). One reading, cached under the
Checks rows' key (`checks_cache::Key`), serves the Issues card, the pill
and the Checks tab, so a still frame runs no sim and the Checks tab no
longer runs a second one. The rows' fix is a new `Fix::ShowChecks`
("Show checks"), which opens the Checks tab.

**Why:** the Checks tab already stopped saying "passed" for such a gouge,
but the Issues card and its pill had no row: a user who reads only the
pill saw no issue while the post would refuse (Prime Directive: a verdict
display with a missing input). The gate stays the one binding verdict; the
rows only report it, and the gate never reads this cache.

**Dropped:**
- Running the sim on a background job: a larger change (a job, its result
  slot and a "checking" state for the row). The sim runs on the UI thread
  once for each change of the key, as the Checks tab already did while the
  card was open; it is named `issues_sim` for the frame-cost probe.
- Reading the sim only when the card is open: the pill would then count no
  failed row while the card is folded, the same fault this issue reports.
- A fix that opens an operation page: the sim's refusal is about the
  program, and an operation page shows no warning for it.

**Cost to change later:** small. The row source is one file; moving the sim
to a background job changes only `sim_rows::clause`.
