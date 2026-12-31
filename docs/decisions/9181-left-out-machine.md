## #9181 - A setup that cuts nothing is not a stop

**Decided:** The stock does not stop in a setup that is on another machine than the setup that takes the stock, takes its own stock from the setup before it, and cuts nothing. A probe (`Cut::Nothing`), or a suppressed operation with no path, cuts nothing. A live cut is a stop, with a path or without one, and also when the simulation leaves it out (`Cut::NotCounted`: a torch, a wire, a waterjet, a laser). A suppressed cut with a path on record is a stop. A setup on the same machine is a stop as before, so a turn and an old copy stay as they are.

One module, `setup_stock_stop.rs`, has this rule. The three readers of the stock ask it, so they pass the same setups:
- the stock walk (`setup_stock::carry_refusal`, `walk_carried_origin`) asks `stop_before`;
- the program simulation (`stock_sim::route`, `carry::entry`) and the check of stated stocks ask `entering` for the step and `way` for the setups between;
- the rest chain (`rest/across.rs`) takes out the operations of a setup that the stock passes (`stops_of` in `rest/steps.rs`, by the same `passes`). Then it asks each boundary with every other operation as a stop, as #9143 decided. So a cut on another machine refuses here, whatever credit its tool gets (`rest/credit.rs`).

When the setup that takes the stock is back in the hold of the stop, `entering` says that the stock is carried. The implicit rule between those two setups would call it a clip on the own block.

**Why:** Setup2 on a Tormach 770M holds only a suppressed Face. Setup1, on the first machine, faces the 40 mm block to 39.5. Setup4, back on the first machine, faces to 38.5. On `main` (`5290527ab8`) the generation refuses: the stock cannot be carried from Setup2 into Setup4 because the machines differ. The program never runs on the Tormach. With the refusal lifted the job posts, and the block that Last meets is 39.5 mm. Last to Z 19 from clearance 24 is still held, because it meets the uncut stock.

The first repairs changed the stock walk and the rest chain only. The simulation still went through Setup2, so a job that generated was posted as "not judged". And a live waterjet or laser with no path was passed by the chain, although the walk stopped at it: `Last` was generated on a block that the jet was still to cut.

The next head had two tests for a cut with a path on record. The walk read the path. The chain read the credit of the tool, and a torch, a wire, an electrode, an undercut head, a center drill and a form mill have none. So a suppressed torch cut with a path was passed behind an empty setup in its hold (holds 0, 90, 90, 180), and `Last` was posted where `main` refuses. Now there is one test, `passes`.

**Dropped:**
- Keep the refusal and tell the user to delete the setup or give it the same machine (option 2 on #9181). The end rule on the issue is option 1: only a setup that cuts nothing stops counting.
- A mark for a path on record on each operation of the chain, that keeps it as a stop. On one machine, a cutter in Setup2 in the hold of Setup1, with an old copy of 20, would then start the chain on the 20, where 39.5 stand. The early ask refuses the same jobs on another machine, and leaves one machine as it is on `main`.
- A live cutter that the simulation leaves out as a step of the chain (the head before this one). It had that same fault on one machine: the chain started on the old copy of 20, and the incoming stock said 39.5.
- A second rule for the simulation in `stock_sim_route.rs`. Two copies of the rule are how the readers came to disagree.

**Not covered:**
- A probe in Setup2 in place of the suppressed Face. The issue records that the file for each mount refuses a probe that has no toolpath, so that job was not run.

**Cost / Change later:** To get the old refusal back, make `passes` in `setup_stock_stop.rs` answer `false`.
