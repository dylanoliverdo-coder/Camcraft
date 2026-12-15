## #6323 - The Rotary Flow exit leaves the material at feed

**Decided:** `Emitter::exit` (`rotary_flow_emit.rs`) no longer rapids out
along the last radial from the finished skin. It feeds out along that radial
(the existing `retract` law) to the stock radius plus one tool diameter, and
rapids from there to the clearance cylinder. Where no stock is stated, it
feeds all the way to clearance and emits no exit rapid. The same exit runs
between bands, so the between-band hop also leaves the stock at feed.

The stock reaches the kernel through a new entry `rotary_flow_over(chains,
facets, stock, ax, p, c)`, which reads the largest vertex radius of the stock
about the axis (never less than the part's own radius). `rotary_flow` is that
entry with no stock.

**Why:** The rapid crossed every millimetre of stock above the last pass
(7.3 mm on the reporter's part), and verify then blocked the post. A rapid
is never guessed clear of material the kernel cannot see (Prime Directive),
so the no-stock case feeds to clearance. The margin is one tool diameter on
the ball centre: the ball then clears the stock by its own radius, and so
does verify's flat flute disc at the tip under a lean of up to 45 degrees.

**App wiring is not in this change:** the operation layer still calls
`rotary_flow` (no stock), so app programs feed all the way to clearance.
That is safe, only slower. Passing `stock_facets` means changing the single
line `generate.rs` calls the kernel on, and #6091 rewrites that same line, so
the wiring follows as a one-line change once #6091 has merged.

**Growth past 400 lines:** `rotary_flow.rs` (522 to 544) gains the
`rotary_flow_over` entry and its doc; it is the kernel's public door and
belongs with `rotary_flow`. `rotary_flow_tests.rs` (675 to 684) grows by the
exit read-back in `flow_digest`, which keeps the #5084 Lift digest pin
unchanged. Splitting either file now would collide with #6299 and #6091,
which both edit them. The test file `crates/motion/tests/rotary_flow/spiral_band.rs`
(603 to 605) grows by the two lines with which `stepover_gaps` leaves the
exit feed out of the cut walk; its rapid-count pins change in place.

**Dropped:** a new field on `RotaryFlowParams` (it would break the struct
literals that #6091 adds); a fixed margin in mm (not tied to the tool).

**Cost to change:** The margin is one expression in `exit`; the pins are
`crates/motion/tests/rotary_flow/stock_exit.rs` and
`crates/app/tests/operations/rotary_flow_exit.rs`.
