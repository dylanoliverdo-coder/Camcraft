## #9920 - An old path on a carried round bar is made again without a height test

**Decided:** Where a setup takes a round bar from the setup before, the salts of #9000 and #9716 are written for each operation that has such a band. The height of the band is not compared with the top of the stock there. The test is in `stamp_9000::under_the_top`, so each salt that uses these heights gets it.

**Why:** The Prime Directive. The height test read the top of the mesh. With a side of the mesh on top, that is 0.24 mm under the true top at 100 mm diameter and 0.72 mm at 300 mm. The laws read the true top (#9412). A neck, a shank or a holder that started between the two was held on a new path, but a saved path stayed current and posted.

**What is out of date:** Each judged operation with such a band in a setup that takes a round bar, also where its band stays over the bar. It is made again one time. A box, and a stock of the setup's own, keep their stamps.

**Considered and dropped:**

- To compare with the true top. It is a second reading of the round in the stamp, and it must follow each change of the laws. One regeneration more is the safe side.
- To change `stamp_8959::judged_top`. The salt of #8959 for rapids uses it too, and this issue does not judge that one.

**Cost to change later:** one condition in the stamp. No stored field and no file format changes.
