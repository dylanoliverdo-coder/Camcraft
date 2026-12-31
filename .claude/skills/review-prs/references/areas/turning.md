# Turning
**Paths:** `crates/motion/src/turning/**`, `crates/motion/tests/turning/**`, `crates/app/src/operation/turning_*.rs`, `crates/app/src/operation/spindle_*.rs`,
`crates/app/src/operation/g76_start.rs`, `crates/app/src/operation/cross_*.rs`, `crates/motion/src/drilling/cross*.rs`,
`crates/app/src/cutting_turn.rs`, `crates/app/src/lathe_voice*.rs`, `crates/app/src/sim_lathe_body.rs`, `crates/app/src/machine/lathe_stroke.rs`,
`crates/app/tests/lathe_*.rs`, `crates/app/tests/turning*.rs`, `crates/app/tests/turning/**`, `assets/posts/*lathe*.cps`
**Overlap:** the lathe post scripts are also in the post card, so they get the two cards.
**Promise:** the part turns about the machine spindle, the insert cuts the way it leads, and insert, holder and rapids stay out of part, stock and chuck.
**Flow:** `spindle_law` checks the axis -> `motion::turning` rides the NOSE CENTER in the X-Z half-plane -> `verify` with `Mode::Revolve`,
then `turning_rapids`, then `turning_holder` -> saved path -> `spindle_law` again in `posting::program_ops`
-> the lathe post writes the CONTROL POINT of the insert.
**Who reads its result:** the lathe posts, `lathe_stroke` (it reads the posted path, not the saved X), the field simulation, `fixture_struck`.
**Came back more than once:**
- The posted point was not the point that the operator sets: #630 (nose center), #641 (blade center), #3452 (part-off). Ask: which point is this X or Z?
- G76 started inside the part, and the control went at rapid into it: #2878 (Fanuc), #2952 (Tormach). Ask: is the start in free air?
- A rapid went through the bar, or was not checked against it: #103, #229, #323. Ask: is the test stock larger than the part?
- False rest outside the window of the operation: #3005, #3006, #3007, #3008. Ask: does the verdict read only what this operation must cut?
- Chuck, holder, nose radius or collet was not checked: #1037, #8352, #5722. Ask: which body does the law read, and what does it say when it reads none?
- The cut went the wrong way: #629 (all threads left-hand), #8351 (away from the lead of the insert). Ask: are both directions and both hands tested?
- Spindle state of one section stayed for the next (G96): #772, #1173. Ask: what does the first line of the next section state?
- Feed per turn was not the feed of the insert: #9631, #9661. Ask: is F per minute or per turn, and what does G96 do to it?
**Laws:** `lathe_spindle_law`, `lathe_nose_tip`, `lathe_cut_way`, `lathe_nose_steel`, `lathe_stroke`, `lathe_field_sim`, `lathe_post_css`,
`lathe_post_g76_start`, `turning_face`, `turning_thread_guards`. The stamp rule of the 2D card is true here too.
