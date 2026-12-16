## #2725 - Hole-op feed check: a tool with no usable feed, and the inch and tap tests (items B and E)

### A tool with no usable feed is named in the not-judged line, not refused

Chosen: a Drill or Thread op whose tool states no usable feed (zero, or
not a number) for the material in force is named in the post gate's
not-judged line: `hole feed check did not judge: D (tool DR-0600 states
no finite feed above zero)`. The line does not block. It rides
in the same `not_judged` report as the stock sim, the pattern copies and
the spindle housing lines (`posting::verification_report_by`), so `verify`
(`gate.not_judged`), the post result, the status line and the script
report show it. No second return value was needed.

Why: the issue asks for a "not judged" line. Before, the op was dropped
with no word. The command laws (`Tool::why_not_sane`, the cutting-row
refusal) and the project load refuse such a feed, so the case comes only
from data written outside those laws. A refusal would be a new blocking
rule, and that is a separate decision.

A tapping cycle is left out of the line: it feeds at the tool's pitch x
rpm and is never judged against the tool's feed (`judged_feed`).

Dropped: a blocking refusal (a new rule without a decision); a second
return value from `problems` (the gate already has a not-judged channel).

Cost to change later: small. Making it blocking moves the line from
`not_judged` to `problems`.

### Item E: the material-row case is already pinned

The inch program and the tap exclusion get new tests in
`crates/app/tests/hole_feed_rating/not_judged.rs` (a module of the
`hole_feed_rating` suite, so that file stays under 400 lines). The third case, a Drill with a
material-specific cutting-data row, was pinned by #2724 after this issue
was filed (`a_running_feed_lowered_below_the_material_row_is_the_rating`,
`a_running_feed_raised_above_the_material_row_keeps_the_row_rating`,
`a_stock_material_other_than_the_document_is_rated_by_its_own_row`). No
duplicate test was added.
