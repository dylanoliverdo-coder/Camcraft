# Simulation, verification and workholding checks
**Paths:** `crates/sim/**`, `crates/simview/**`, `crates/gpu/**`, `crates/app/src/stock_*.rs`, `crates/app/src/stock_state/**`, `crates/app/src/held_stock*.rs`,
`crates/app/src/setup_stock*.rs`, `crates/app/src/rest.rs`, `crates/app/src/rest/**`, `crates/app/src/sim_job/**`, `crates/app/src/nc_sim/**`,
`crates/app/src/fixture*.rs`, `crates/app/src/seat_check*.rs`, `crates/app/src/operation/carried_*.rs`, `crates/app/src/operation/first_traverse*.rs`,
`crates/app/src/operation/rapid_*.rs`, `crates/app/src/operation/standing_*.rs`, `crates/app/tests/carried_*.rs`, `crates/app/tests/first_traverse*.rs`
**Overlap:** these globs win against the 2D card. The clauses of the post gate (`posting_sim.rs`) are in the post card.
**Promise:** a gouge, a collision or a rapid through stock holds the post. "Not judged" is said by name and is never a pass.
**Flow:** at generation: `verify::verify_bodies` on one path, with the stock that the program ahead left (`rest.rs`) -> warnings in `schema::Toolpath`.
At the post: `posting::verification_report` -> `stock_sim::simulate_document` over all of `posting::program_ops`, and `fixture_struck::op_hits`.
**Who reads its result:** the post gate, `operation_state::Word` and the Issues card, 3D rest roughing, setup probe heights, setup sheet, playback.
**Came back more than once:**
- Thin metal between cell centers was read as air: #5873, #6224, #9331, #9373, #9460. Ask: what is the thinnest wall that this read sees?
- An open or two-sided mesh was read as closed, or as empty: #9252, #9286, #9414, #9433, #9477. Ask: what does the law answer for a mesh that is not closed?
- Copy 2 of a pattern folder met stock that copy 1 did not: #9212, #9281, #9299, #9347, #9434. Ask: is each enabled copy read, with a cut only at copy 1?
- A later setup read an old or raw block: #7741, #8078, #8681, #8770. Ask: which setups does the stock pass, also one with no operation?
- Round or lying stock was read too small: #9289, #9335, #9336, #9400, #9404. Ask: is the true round used, or its facets or cells?
- Only end points or samples were judged: #4696, #5698, #1313. Ask: what is between the samples?
- A check that did not run said PASS: #9516, #9517, #6238, #7058. Ask: what does each early return print?
- An exception removed a true finding: reviews of PRs #6307, #8459. Ask: what proves that the reason of each exception is true?
**Laws:** the suites `fixture_laws`, `gouge_laws`, `reach_laws`, `rest_credit`, `stock_carry`, `stock_engines` in `crates/sim/tests`; in `crates/app/tests`:
`carried_verify`, `carried_engine_agreement`, `pattern_ahead`, `first_traverse`, `stock_sim_document`, `clearance_in_stock`, `stock_stamp`.
