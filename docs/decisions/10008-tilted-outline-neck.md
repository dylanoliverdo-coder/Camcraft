## #10008 - A tilted Trace or Engrave of the stock outline after a Face is refused in stock that the Face took away

**Decided:** The hold stays, and the text names the limit and the way through.

- A stock-outline Trace or Engrave on a tilted plane is judged on the declared stock: the plane's verify reads no prior grid, so a cutting program ahead - a Face that faced the side away, for one - does not clear the neck. The job is held even after that Face.
- The path note of `generate.rs`, beside the thin-stock note of #9441, names this limit and the way through: a longer flute clears it, or the outline is run upright. The note is one condition: it adds no refusal and removes none.
- The Limits sentence of `9814-stock-outline-neck.md` says the same, so the decision file of #9814 no longer leaves the tilted case open.
- The review of #9831 asked for this row and the note (`SrcRef::Stock` in the tilted probe file, and the sentence in the decision file). Both are in this change. The coordinator's word of 2026-12-30 holds the refusal: taking a refusal away needs a council vote, and the vote comes after this PR's review.

**Why:** The Prime Directive. The refusal is right where it stands - the neck of a tilted stock-outline job is in the stock - and a silent wrong answer is the worst failure. The issue itself names this branch: "If that is not possible now, the text and the decision file say that such a job is lost, and what the user can do."

**Considered and dropped:**

- To judge a tilted stock-outline job on what the operation ahead left. The tilted plane reads no prior grid; reading one is a change of the sim layer, beyond this P2.
- To remove the refusal now. It needs a council vote, and the vote comes after this review.
- To name the limit only in the decision file. The user reads the path note at the job, not the decision file; the note carries the same words.

**Limits:** Smaller levels may help on a tilted plane, but the review did not try them; the note names only the two ways that were tried.

**Cost to change later:** one condition in `generate.rs` and the note text. No stored field and no file format changes.