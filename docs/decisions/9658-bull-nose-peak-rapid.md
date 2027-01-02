## #9658 - A rapid through the peak that a round end left is held, by one check that only adds

**Decided.**
1. The rapid law of `main` stays as it is, each read of it. `verify::peak` is one more read behind it. `rapids` asks it only about a rapid that all other reads pass, and it can only hold. So no rapid that `main` holds can pass: this follows from the form of the code and not from a list of cases.
2. It names a rapid only where metal is certain. Each word of the situation of #9658 is one check, and what is not known is a "no": a ball or a bull nose with its corner inside its flutes (no point, outline, undercut or pilot), an upright cut and an upright rapid, the outline of a flat-topped stock or the true round of a lying bar, an earlier cut that reached the point, and metal from one gouge tolerance up.
3. A cut is read at the lowest place where its end came over the point, and a chord of an arc as near and as low as the true arc can be. So the metal that is named did stay.
4. Four usual right jobs that the first form held are free (https://github.com/NeoTech/Camcraft/pull/9739#issuecomment-8284753916):
   - **Beside its own cut.** Each cut is read one gouge tolerance nearer in plan. The side of a round end is steep: 0.001 mm beside the middle of a cut is up to 0.02 mm in height, and a posted point has three decimals.
   - **Back along many short pieces.** Pieces that go one way, with each joint within half a gouge tolerance of one line, are also read as that line. If the search still comes to its limit, the rapid is held as `RapidNotJudged`, and the text says that it was not judged.
   - **No declared stock.** The check is silent. The highest point of a part says nothing of the stock over a low place of it.
   - **After other operations.** The check reads the stock that the operations ahead left, the lowest cell beside the point. Where there are such operations and that stock cannot be read, it is silent.
5. The scoped salt `round-end-peak-9658` marks the saved path of a ball or a bull nose under the stock top as stale once. Each other tool keeps its stamp.

**Why.** The form before this one lowered the cuts inside the reads of `main`. It repaired #9658, and it also let go of rapids that `main` held: each round of review found a new kind (an open mesh, a coarse part, a roof, a form mill, a bearing, a tip taller than its flutes). The coordinator decided for one rule: https://github.com/NeoTech/Camcraft/pull/9739#issuecomment-8280779000. That decision permits a proof that frees a rapid in the situation of #9658. This form needs no such proof, because #9658 asks for a hold and not for a rapid that is free.

**Measured** against `main` `a384a3a6df`, the same jobs on both:
- 24,000 chance jobs of 12 tools, 5 stocks and 7 parts, with flat, sloped, round, plunge and leaning cuts: `main` holds 14,840. Of those the new law passes 0. It holds 83 more, each with a ball or a bull nose. A judge with no code of the verifier looked at each of the 83: metal stands over the tool in all of them, from 0.019 to 2.08 mm high.
- The first form held 85 more. The two that are free now have 0.013 and 0.017 mm in height, inside the gouge tolerance beside the cut.
- 24,000 usual jobs of a flat, a bull and a ball end, with three decimals: parallel passes, one line, lines of 50 to 400 short pieces, rings, passes after a Face, and passes on a part with no stock. `main` holds 1,793, and the new law passes 0 of those. It holds 2,259 more: 647 over passes, 1,093 over rings, 518 after a Face, 1 along short pieces, and none on a part with no stock. The same judge looked at each. In 2,258 metal stands over the tool, from 0.011 mm high. The last one is a clear rapid along a sloped line of short pieces, held as not judged.
- Whole jobs through the app, on `main`, on the first form and on this one. A Face to Z7 and then the Circular of #9658: the first form lifted its links, or held it where a pattern folder copies both; now it posts as on `main`. Where the folder copies the Circular alone, the second block is not faced, and the hold is right. 29 traces and slots, 14 of them with a rapid back in their own groove, posted on all three: no program of the app was found that the first form held for the first two reasons. The two jobs with no declared stock are held by `main` too, for their first dive.
- Time, a ball finish of 12,504 moves with 60 links of up to 100 mm straight over its cusps, debug build, busy host: 7.1 s against 0.9 s where the links are 0.01 mm under the cusps, 3.1 s against 0.9 s where they are 0.02 mm over them, and 1.4 s against 0.9 s where they are 1 mm over the floor.

**Dropped.**
- The lift of each cut inside `Rest`, `rapids_capsule`, `sliced_stock_capsule` and the posed reads, and the true height of the stock and of the part beside it.
- One more condition on `sure` for the tip that is taller than its flutes. It closes that class and not the next one.
- More squares for the search. A longer line of pieces would come to that limit too.

**Known limit, a new hold.** A clear rapid back along a line of many short pieces can come to the limit of the search. It is held with the text that it was not judged, never in silence, and `main` posts it. There are two cases, and the square counts are those of the read of this change (https://github.com/NeoTech/Camcraft/pull/9739#issuecomment-8287238540):
- **A level or a sloped line, with the rapid at the edge of the tolerance.** The joints of a line get half of the gouge tolerance, so a rapid more than the other half beside the line, or lower, is not read as a way back along it. A ball R10 in a level slot of 200 mm in 500 pieces, and a rapid 0.010 mm beside it: 630,785 squares, with a limit of 630,784. At 0.009 mm it is clear with 501,581. A level line of 200 pieces and a rapid 0.006 mm lower is clear with 562,965.
- **A sloped line of more than 256 pieces.** The line is read in parts of 256 pieces that do not overlap, and no part covers a rapid over the seam. The job of the pin has 332 pieces and needs more than 271,307 squares. With 256 pieces it needs one.

Of the 24,000 usual jobs, 1 ends so: a sloped line, one of the 4,000 jobs with 50 to 399 short pieces. The rapids of that set are at most 0.001 mm beside their line, so they do not come to the first case. The coordinator decided to keep this limit (https://github.com/NeoTech/Camcraft/pull/9739#issuecomment-8287294477). The repair is open as #10484.

**What this does not reach.** In each of these the answer is that of `main`:
- A part with no declared stock, and a path in a tilted plane with operations ahead of it.
- A tip that is taller than its flutes: the corner of the tool is not inside its flutes, so the check is silent.
- A peak that is gone when each cut is read one gouge tolerance nearer.
- Metal that `main` misses beside a drill, a taper, a form mill or a counterbore, beside a cut of a leaning tool, on a leaning rapid, in a stock with a sloped or an open top, and in stock that no cut reached and that lies between two samples of a rapid.
- A peak narrower than about 0.01 mm in the search.
- Clear rapids that `main` holds: over a slope that a cut took lower at one end, beside a part in a finish pass, over the cut round of a lying bar.
- The depth in the advice for a plunge, and the reads of the neck, the shank and the hidden stock.

**Cost of a change.** Small: one module, one call in each of the two branches of `rapids`, one field of the context, one salt. To free a clear rapid later needs its own proof and its own issue.
