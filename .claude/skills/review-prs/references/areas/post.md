# Post: gate, G-code, machine files and read-back
**Paths:** `crates/post/**`, `crates/cl/**`, `crates/gcode/**`, `crates/nclint/**`, `assets/posts/**`, `assets/posts/*lathe*.cps`, `assets/machines/**`,
`crates/post/src/kinematics/**`, `crates/app/src/posting*.rs`, `crates/app/src/posting_readback/**`, `crates/app/src/post_*.rs`,
`crates/app/src/machine/**`, `crates/app/tests/posting/**`, `crates/app/src/operation/post_hold.rs`, `crates/app/tests/post_*.rs`
**Overlap:** lathe scripts also get the turning card, and `kinematics` also gets the multi-axis card.
**Promise:** the file has the moves that were checked, in the words of that control. If not, the post refuses by name and the old file stays as it was.
**Flow:** `posting::program_ops` (generated, current, not failed) -> streams checked -> `posting::verification_report` -> `post::dump` makes the records
-> the engine runs the `.cps` script -> script warnings refuse the program -> `posting_write` replaces the file. `posting_hold`: the same, no write.
**Who reads its result:** the machine. Also the Post dialog, MCP and script `verify`, the G-code view, the read-back (Klartext only), the setup sheet.
**Came back more than once:**
- A dwell was dropped, or an old P stayed for the next hole: #2350, #2354, #2356, #2360, #2609. Ask: is P written at each change, or refused?
- State of one section stayed active in the next section: #391 (plane), #772 and #1173 (G96), #4511 (G43.4). Ask: which modal words does this start state?
- Rounding changed the cut: tap feed #3694, #3699, #3701; arc centers #4353, #4517. Ask: is the value made from the written numbers?
- A number had no decimal point, and the control can read it 1000 times smaller: #1836, #3206, #3681. Ask: does each length and feed have its point?
- User text became code or broke a comment: #594, #3213, #5421, #5444, #5472. Ask: does new text go through the comment guard?
- `verify` was ok, and the post refused: #8606, #8551. Ask: do the two call the same function?
- A file was lost or half written: #5852, #5891, #7707. Ask: what is on the disk after a failure at each step, also with links?
- Bad data in a machine file was dropped, and its check was off: #4681, #8342. Ask: does a bad value refuse by name?
**Laws:** `conformance`, `script_goldens` (each shipped post, byte for byte), `script_arcs`, `script_cycles`, `script_dialects`, `script_rotary`, `script_wcs`,
`post_engine`, `post_serves_kind`, `post_unit_word`, `recorded_post_streams`. A new script says its public source: `assets/posts/AGENTS.md`.
