## #9729 - Verify a leaning rapid that turns 180 degrees or more in B each way round

**What was decided.**

- When the canonical `B` values at the two ends of a leaning rapid are 180 degrees apart or more, `rapid_stack_lean::places` reads the poses of the two ways: `midpose::even_intervals` (the canonical letters) and `midpose::even_intervals_other_way` (the same end poses, `B` round the other side). The rapid is named (`Warning::ShankHit`) when one of the two ways takes the shank or the holder into standing stock. It stays silent when the two ways are clear.
- The limit is `180 - 1e-3` degrees, the step of an angle in a program: the posts write three decimals, so each of the two letters is up to 0.0005 off. Two opposite walls at a lean of 0 give exactly 180, and rounding must not decide the verdict. A wall 20 mm high of an STL file (32-bit numbers) that is one step wider at the bottom is 2.7e-6 degrees off, and its program has the same B90. to B-90.
- The text of the finding says so. On a rapid that turns by 180 degrees or more, the refusal of the post, the MCP finding and the summary of the refusal name the turn, the two ways and the way out: a higher Clearance. The Issues card has it as a cause of its own, with the Clearance field. `verify::turns_two_ways` reads it from the path, so `Warning::ShankHit` has no new field and no saved file changes.
- The same rule holds for a turn about X. When the two poses lie in the YZ plane (an X of 1e-6 at most) and are 180 degrees or more apart about X, `places` also reads the two ways about X (`midpose::turn_about_x`, `midpose::even_intervals_about_x`). The angle is an `atan2` of the axis, not the canonical `A`.
- `short_letters` does not change: `posed_steel` uses it too, and it keeps the canonical side at exactly 180. This law has its own second way (`other_way_letters`), which is the same as `short_letters` over 180.
- Each step of each way stays within `STEP` (0.5 mm at the far end of the stack).
- A `#3704` staleness salt (`crates/app/src/operation/stamp_9729.rs`) covers each multi-axis kind that the law reads, at each tilt cap: the scope of #9056 without the 3D Finish. A saved job reads `Stale` one time. The rotary kinds and the upright operations keep their stamp. A 3D Finish keeps it too: its holder tilt is 85 degrees from +Z at most, so two poses are 170 degrees apart at most.
- The catalog example `multiaxis/five-axis` was generated again. Its three stamps are new. Its moves are the same but for the last digits of the host, so the file keeps the moves that it had. The guide example `guide-multiaxis.camproj` does not change: it is an unsafe example that never posts, its saved stamp is from before #9056, and its test generates it again.

**Why.**

- Before, `places` read the canonical way only and raised the check height by the widest step (about 0.6 mm). With ends 0.8 mm or more over the block, the way under the tip was not read, and the verdict was clean.
- The letters do not say which way round a machine goes. At exactly 180 degrees neither way is shorter, so this is true there also.
- Between two Y walls at a lean of 0 the letters are A-90 and A90, and `B` is any value there: rounding puts it at 0, 90 or 180. So a rule on `B` alone read the way under the tip for some of these turns only (the pre-check of #9766: 1 of 10 at Clearance 40).
- The tilt cap does not bound `B`. It bounds the lean off the surface normal, and a wall has its normal at 90 degrees from +Z. A cap of 60 with a lag of 15 gives an axis at 105 degrees from +Z. So a salt that reads the cap misses saved jobs.

**Dropped.**

- A limit of `180 - 1e-6` degrees (the version before): with the walls of an STL, 0 of 10 turns were named (the review of #9766).
- The limits of the machine as a reason to read one way only: the law does not know the machine, and a saved verdict must hold on a different one. So a turn that a machine can make one way only is held too, and the text names the way out.
- A rule on the canonical `A` letter with the tolerance of `B`: `A` stops at 90, so a turn from A-90 to one degree past the opposite wall is not seen. An axis one bit under a Y of 1 has an `A` that is 1.2e-6 degrees off 90, so rounding would decide again.
- A refusal of each turn of 180 degrees or more: it refuses turns that are clear each way.
- The short way alone: it misses an obstacle on the canonical way.
- A salt for `max_tilt_deg > 90` only (the first version of this change): see the last point of "Why".
- A salt that reads the lead, the lag and the shape of the part: it costs a projection for each stamp, and an error in it is a silent wrong post.

**Cost to change.**

- Small and local: three helpers in `midpose.rs`, one limit and one predicate in `rapid_stack_lean.rs`, one stamp module, and the words in `plunge_text.rs`, `causes_words.rs` and `summary.rs`.
