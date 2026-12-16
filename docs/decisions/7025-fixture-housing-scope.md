## #7025 - get_fixture_findings names the spindle housing check that did not run

**Decided.** `get_fixture_findings` gets two new fields. `not_checked` is a
list with one entry per machine whose spindle housing was not checked
against the workholding: `{"check": "spindle housing", "reason": <the
machine clause>, "operations": [<operation keys>]}`. `complete` is true only
when the walk judged (`judged: true`) and `not_checked` is empty. The
entries come from `fixture_struck::housing_gaps`, the same data that
`housing_not_judged` now formats into the not-judged line of `verify` and
of the post (#5775). `ok`, `findings` and `unjudged` keep their meaning.

**Why.** The fixture tool said `ok: true` while `verify` said that the
housing was not checked. Both now read one function, so they cannot
disagree about which operations lack the housing check. The post decision
reads only the gate problems, and the housing line is a note there, so
the post does not change. `ok` stays the verdict over the checks that ran,
to agree with the `ok` of `verify`. An agent that wants the whole scope
reads `complete`.

**Dropped.**
- Set `ok: false` when the housing was not checked. This would make the
  fixture tool disagree with `verify` and the post, which pass with a note.
- Put the operations into `unjudged`. The issue keeps `unjudged` for whole
  operations that the walk skipped. The tool, shank and holder of these
  operations were checked.
- A free-text `not_judged` string only. A list with the operation keys is
  data that an agent can act on without parsing text.

**Cost to change.** Low. One MCP field set in `crates/app/src/mcp/fixture_tools.rs`
and one data function in `crates/app/src/fixture_struck.rs`. A new kind of
unchecked work adds a new `check` word to the same list.
