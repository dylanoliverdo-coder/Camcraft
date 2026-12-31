## #9516 - camcraft-sim check: the fixture law of a run that states no fixture

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **With no `--fixture` the fixture law is NOT JUDGED**, and the exit code
  is 3. Before, the law was a PASS with the words "nothing stands in the
  work area to strike". The run did not ask what holds the stock, so those
  words were a guess. A tool 70 mm under the stock had exit code 0.
- **The two paths agree now.** A sim job with no workholding has been NOT
  JUDGED since #2588 (`docs/decisions/2588-check-from-job.md`): "nothing
  says that the work area is clear". A run with no job says the same.
- **`--no-fixture` is the word of the caller** that nothing but the stock
  stands in the work area. The law then has nothing to judge, and it
  passes. Its line names the word, so the report shows on whose word the
  pass stands. Exit code 0 is possible with it.
- **The word is refused with `--fixture`**, because the two say opposite
  things, **and with `--job`**, because the job gives the workholding.
- **This changes the exit code of a script.** A run with no `--fixture`
  that had exit code 0 has exit code 3 now, until it states one of the two
  words. That is the purpose of the change: "A check that passes falsely
  is the worst result" (`crates/simview/src/check/job.rs`).
- **Not changed:** a `--fixture` box is judged as before. The window
  (`camcraft-sim-window`) reads the same arguments, so it shows the same
  line.
- **The name.** `--no-fixture` is the opposite of `--fixture`, and the help
  text has the two side by side. `--clear-work-area` was the other name. It
  does not say which check it speaks to.
