## #7121 - The sections of the planes ahead are cut on several threads

**Decided.** Law (c) of the verifier (shank and holder) keeps one exact section for each cut height and reads them in the same
order. The sections of the next planes are cut at the same time, on up to eight scoped threads. The findings and the counts
are the same as on one thread.

**Why.** On a fine letter the time is the section of each plane (about 3.9 ms a plane, measured). The samples of a plane come
from the vertices of its own section, so no section can stand for a different plane (#8534 says why).

**Dropped.** One section for each prismatic slab, or a screen that skips planes: both can lose a finding of the all-plane
reading. rayon: a new dependency of the simulator for one loop.

**Stop.** A stop is read before each batch and before each plane, so it waits for one batch at most (four planes a thread).

**No threads.** Where the host gives no thread count (the browser build) or starts no thread, each plane is cut on the calling
thread, as before.

**Cost to change later.** Low: one module, no stored field and no file format.
