## #7379 - render_stock draws down to the stock the sim holds; get_setup_incoming_stock reads what reaches a setup

**Decided.**
- `ProgramSim` carries `stock_floor`: the bottom of the stock the verdict reads, in its frame. For a carried body it is the body's lowest floor (`Body::bounds`); for a plain grid it is the bottom of the stock of the setup the program ends in (`walked.frame`). `render_stock` clips the surface there, not at the active setup's declared stock box.
- A read-only MCP tool `get_setup_incoming_stock { setup? }` returns `setup_stock::incoming` as JSON: `min`, `max` (mm, the setup's frame), `volume_mm3` and the setup's `stock_source`. These are the numbers the setup sheet prints as its incoming stock.

**Why.** The sim's surface is in the frame of the setup the program ends in, but the floor came from whichever setup was active, and from its declared box. A carried setup's declared box is often the cloned blank, not the material. With the last setup active the walls ran down to the blank's bottom (the picture and `stock_bounds` showed stock the earlier setups had cut); with an earlier setup active the floor could sit above the whole body and the render was refused. An agent had no JSON read of what reaches a setup: only text in a setup-sheet PDF.

**Considered and dropped.**
- A field in `get_job`'s setup entry: `setup_stock::incoming` runs the program sim up to the setup, once per setup. `get_job` is called often and should stay cheap, so the read is its own tool.
- Taking the floor from `setup_stock::incoming` of the last setup in `render_stock`: a second sim run per render; the verdict already holds the body.
- A floor per column (each column's own `floor_at`): the render draws one skirt down to one floor today; the lowest floor fixes the reported fault without changing the renderer.

**Cost to change later.** One field on `ProgramSim` (set in `simulate_document`), one tuple slot in `Held::verdict`, and one tool in `setup_stock_tools.rs`. A per-column floor would replace `scene`'s single floor.

**A setup with no operation yet (follow-up on the PR).** The first real use asked for a new side's incoming stock right after the setup was placed: the vise position and the pilot holes depend on that box, before any operation exists. The walk refused ("the program never enters setup"). Now `setup_stock::not_entered` places such a setup after the program steps of the setups before it in setup order, so the walk reads what they leave, carried or clipped into it: the same box the setup sheet prints once the setup has an operation. With no step before it, the walk starts on the first setup's stock. To keep `stock_sim_carry.rs` from growing, `cuts_nothing_across_setups` moved to `posting_sim.rs`, its only caller.
