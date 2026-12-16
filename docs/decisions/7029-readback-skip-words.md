## #7029 - Say why a read-back rule was skipped

**Decided.** The read-back view rewrites the reason of a skipped `rapid-in-stock` or `travel-limits`
row. It says if the job has no stock or no travel ("no stock is defined for the setup", "the machine
has no limits"), or if the job has them and the read-back is not given them. Only the words change.
The same rules run and decide as before. The verdict stays "partial" and `blocks_post` does not change.

**Why.** The app passes no stock and no travel to the checks. The old reason "the setup states no
stock" read as missing job data, and editing the job could not remove it.

**Dropped.** Passing the stock and the travel to the checks: that changes what the checks decide, so
it needs its own issue. A new row field for the skip kind: the existing `message` text carries it.

**Cost to change.** Low. The words are constants in `posting_readback/skips.rs`.
