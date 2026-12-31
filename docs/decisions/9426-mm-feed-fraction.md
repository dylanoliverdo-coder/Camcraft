## #9426 - A post keeps the fraction of an mm feed, or it refuses the feed by name

**What was decided.** The `ff()` of every mill post writes the mm feed at
three decimals, so a feed of 0.419 mm/min posts as `F0.419` and not as
`F0`. A whole feed posts as it posted before (`F600`). The inch branch
is unchanged: two decimals in in/min. The lathe posts take their F word
from `feedWord()` (G98 per minute, G99 per revolution), which already
keeps fractions; their `ff()` feeds the spindle words, so it did not
change. `tormach-lathe` gained the zero-refusal guard that `fanuc-lathe`,
`haas-lathe` and `doosan-puma-lathe` already carry. The pinning test is
`post_feed_fraction` (four tests): thirteen mill posts, the plasma post,
and the four lathes. The tests that pinned the integer rounding took the
new behaviour: the TinyG feed test pins the fraction in mm (499 posts as
`F0.499`; the inch branch stays as it was), the Grbl turning test no
longer refuses a 0.4 mm/min feed (it posts at its own F word), and the
two `thread_mill` goldens and the `hole-work` example NC carry the
decimal F words.

**Why.** The integer rounding to whole mm/min wrote `F0` for every feed
under 0.5 mm/min. The centre feed of an M8x1.25 thread arc is 0.419
mm/min. `F0` reads as no feed: the tool stays in the cut at full depth.
The program has the feed of the path, or the post refuses it by name.

**The source per control.** The decimal F word is the standard's own F
word (RS-274 / ISO 6983 set no decimal limit on F). The step each file
writes is its own shipped coordinate step, which its control already
reads at that resolution.

| Post | Source for the kept mm fraction |
|---|---|
| fanuc, doosan-dnm, mazak | their own coordinate writers (`fn`/`fu`, tap path #3699) write mm at three decimals; the inch F word at two decimals shipped with #3690 |
| linuxcnc, tormach, fluidnc, grbl, grblhal, mach3, tinyg | their own `fu()` writes mm at three decimals; these controls read a decimal F word (open G-code dialects) |
| sinumerik | its own `fu()` writes mm at three decimals (`trimNum`) |
| sinumerik-810m, carvera | mm-only posts; their coordinate steps (`fu`/`f4`) write mm at three decimals |
| tormach-plasma | its coordinate step writes mm at three decimals |
| fanuc-lathe, haas-lathe, doosan-puma-lathe | the shipped `feedWord()` keeps the fraction (three decimals G98, four G99) and refuses a zero F word by name |
| tormach-lathe | brought in line with the same guard (#9426); its `fr()` keeps four to five decimals |

**Dropped.**

- The inch branch (two decimals in in/min): the issue names the mm feed.
  An inch feed under the step still writes `F0`; it is pre-existing and
  gets its own issue.
- A refusal below the 0.001 mm step: a feed under 0.0005 mm/min still
  writes `F0` at three decimals. The old integer rounding wrote the
  same `F0`, so nothing regresses. haas refuses a below-step feed by
  name (#3694, #3695); extending that refusal to the other posts is
  named in the follow-up issue.
- The thread-lead writers `fl()` and `fr()`: they keep three to six
  decimals already.
- heidenhain (refuses by name, #4225), haas (keeps decimals, #3692),
  mach4, grbl-laser, waterjet-iso and sinker-iso: already compliant.
- The lathe `ff()`: it feeds the spindle words (S). A whole rpm is
  right; no change.

**Cost to change later.** Low: one line in each post (the mm branch of
`ff()`). A wider or narrower step changes only the words of small
feeds; a whole feed never moves.