## #7469 - the stock under the plunge is read a second way, in a test

**What was decided.** A test replays the path of the refused job on a grid
of cells under the tool disc and gives the area of the stock that stands
there (`crates/app/tests/cli/plunge_contact_7469.rs`). It uses its own
distance to a line and to an arc. It uses no code of law (d4): not the rest
model, not the footprint samples, not the crossing of the stock facets. The
test then asks that the law and the reading name the same one move. The
refusal text is pinned in X, Y and Z.

**Why.** The first "Done means" row of #7469 asks for an independent check
of the descent against the cuts before it. The refusal test reads only the
verdict of the law, so a fault in the law's own read of the stock could hide
in it.

**How it reads.** A cell is cut when an earlier move is as deep as the end
of the descent within the tool radius of it. A helix or a ramp counts only
from the point where it is that deep. A rapid counts as a cut too: this can
only make the area smaller, so the reading does not overstate the stock.
A second test gives the reading simple cuts whose area is known exactly.

**The path, not a posted file.** The program does not post now. The test
reads the path that the operation stores beside its refusal. That is the
path the post would write.

**The limits of the area.** The issue measured 3.88 mm2 at a pitch of
0.05 mm and 3.806875 mm2 at 0.025 mm. The cells of this grid lie in other
places, so the test permits 0.15 mm2 about 3.85 mm2. The lower limit is over
the 3.3268 mm2 that the issue gives as the least possible contact.

**Considered and dropped.** The program of the same job with a
centre-cutting tool, which does post: it is a different job, and the test
would need a G-code reader. A place in `crates/sim`: the test needs the
generator and the project file, which only `crates/app` has.

**Cost to change.** When the new planner (#4895) gives this job a correct
entry, there is no straight feed down into the stock and the two tests of
the job must change. The reading itself stays usable for that entry.
