## #10205 - A changed guide page selects the tests that read it

**Decided.** The gate plan treats a file below `site/content/` like a fixture:
each test target whose source names that file, or a folder above it, in a
string literal runs as a whole (`xtask/src/fixture_inputs.rs`). This holds for
the PR plan and for the wide plan. It only adds steps.

A fixture that only a literal under `site/content` names gets its reader too,
but does not count as read: the plan keeps every suite that it ran for that
file before.

**Why.** #9830 changed `model-to-machine.md`, its wide run had no step for
`docs_troubleshooting`, and `main` went red (#10203). The maintainer's yes is
on the issue (2026-12-31).

**Considered and dropped.** A fixed table of page and test: a new reader would
not be in it. A filter down to the one test function that reads the page: the
scan reads text and does not know which function uses a literal.

**Cost.** A test that names a folder of the guide (`mcp/tips`,
`machine_library/by_path`, `first_router_part`) is selected by each page below
it, so a change of one page now runs those suites too.

**Not covered.** A path that a test builds from parts that do not hold
`site/content` in one literal. The tests of `xtask` that read operation pages
(`catalog_tests`, `catalog_links_tests`, `tests/docs_images`): the plan runs
them for a change of `xtask/` only. A rename in the UI source does not select
`docs_troubleshooting` in the quick or wide plan: the batch gate runs it. A file of
`site/` outside `content/`.

**Cost to change later.** Small: one function of `xtask`.
