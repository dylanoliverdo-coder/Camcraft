## #6702 - the probe pin: the home at the end, not the first G91 G28

**Decided (unattended, on the maintainer session's order):** the failing pin
`ab_probe_armed::armed_every_move_of_a_probe_operation_is_a_g31_that_alarms_on_a_touch`
was stale, not the post. It read the first `G91 G28` of the program as "the home". Since
#6625 (and #4372) each later operation lifts with `G91 G28 Z0` before it cancels G49, so the
first `G91 G28` is the lift between the first and second operation, with the probe still on.
The probe is switched off (`G65 P9833`) before the home at the end, as #5629 asks.

**What the test now says:**
- the probe-off comes before the LAST `G91 G28` (the home at the end), as before in intent;
- every earlier `G91 G28` is exactly `G91 G28 Z0`: a lift away from the part, no X or Y;
- no block starts the spindle (`M3`, `M4`, an `S` word) anywhere in the probe program: a probe never moves with the spindle turning (new; the old test only implied it).

**Why not the post:** the probe program posts with `M5` before every lift, and no spindle word
at all, so the rule holds. The lift before G49 is #6625's intent for every program. No shipped
post, asset or golden changes.

**Dropped:** moving the lift after the probe-off (it would undo #6625); only changing the
index to the last home (open PR #6705 does that; it drops the check of what the earlier lifts
are and does not pin the spindle rule).
