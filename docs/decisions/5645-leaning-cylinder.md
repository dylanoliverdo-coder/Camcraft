## #5645 - A leaning shank or holder is judged as its cylinder

**What was decided**

- Law (c) judges a leaning shank or holder band as the capped cylinder
  it is. The upright column that encloses the band stays a reject:
  a boundary sample outside the column cannot meet the cylinder. A
  sample inside the column is a hit only when the vertical line
  through it meets that cylinder. A meeting is read at the band's
  lowest rim, the same dip the column names. The sample's own line
  can stand clear while that rim is inside the face (#1303). A line
  the cylinder misses is not a hit.
- An upright band is unchanged. It is already that cylinder.
- An axis with no direction (zero or non-finite) cannot be read as a
  cylinder. The column stands, and the finding is
  `Warning::ShankEnclosure` with how far the column may stand past
  the cylinder. The axis door still names the move `NonFinite`.
- Law (c3), the mid-turn sweep, still reads the column. A feed whose
  pose does not change is not a sweep. A pose change that clears by
  millimetres can still be an enclosure reading of the swing.
- A tilted operation's planar laws walk the local path, where the tool
  is upright and the stock cap is the high corner of the box. That
  corner stands above the slab on the low side. The corner cap still
  convicts. When the caller passes the stock solid, a stock hit is
  dropped only when the whole band disc stands above the solid
  (#4816). A miss of that reading keeps the hit. No solid: the corner
  cap stands, and can only over-report.
- That drop goes through one guard (`verify::solid_cap`), and any
  doubt keeps the hit. The solid must be one closed, finite shell. The
  model excess must be a finite length, and it widens the disc and
  raises the solid's top. The move must have reach points. The disc is
  the band column's own, centred at the tip plus the column's offset.
  The app passes no solid, and not the stock box in its place, when
  the stock's chord is unknown (`stock_top_law::tilted_solid`).
- The guard reads every solid that can raise the corner cap
  (`VerifyContext::cap_solids`), not the stock alone. A tilted plane's
  cap is the high corner of the stock and of the part, so the app
  passes both (`stock_top_law::cap_solids`), as the dive and clearance
  re-reads do. Each solid must be a closed shell, or there is no drop
  at all. The top in the disc is the highest over all the solids. A
  disc that misses every solid keeps the hit. With no stock solid the
  list is empty, and the part alone acquits nothing.
- A leaning sample with no band to read fails closed: the column
  stands and a floor inside the face is a hit, as with no axis. No
  caller reaches this today; it was a silent pass.
- After the merge of `main` with law (c4) (#5448), the pin
  `a_leaning_holder_that_clears_a_wall_by_millimetres_is_not_a_hit`
  puts its stock only beyond the wall. Its approach fed at Z 0 through
  uncut stock 150 mm tall with 10 mm flutes. Law (c4) names that feed
  as a shank in stock, and that is a real finding, not the column
  this PR replaces. With (c4) turned off the old fixture passed. With
  the new fixture, the column reading put back in place of the
  cylinder still turns the pin red. Law (c4) is not changed here.
- `ShankEnclosure` is a finding of the body, so the flute-reach
  warning goes first when it is present, as for a shank hit.
- This change is partial work on #5645 (`Refs #5645`, not a fix), so
  the issue stays open. Two parts of its done-means are not met here:
  - The issue's own reproduction, a single feed that leans 10° along
    the wall and clears it by 3 mm, is still refused. Law (c) now
    acquits it, and law (c3) still reads the swing from upright to
    the lean as the column. The pins hold the pose with a plunge
    first, so they do not reach (c3).
  - The CM-0600-90 chamfer pin flags moves 2-6 and 9, not 1-6 and 9.
    Move 1, the plunge, is clear on `main` too. Whether it is a real
    hit, or the pin in the done-means changes, is for the owner on
    #5645.

**Why**

- The column is wider than the cylinder beside a long lean, by up to
  half the band's length times the sine of the tilt. On the measured
  run that convicted most leaning moves, the cylinder itself cleared
  the part by more than half a millimetre. The path must pass.
- A wall the cylinder does reach, including a shank a little wider
  than the ball, must still convict. The cylinder test fails closed
  on a graze.
- A PR that closes an issue meets its done-means. This one does not
  meet the two parts above, so it refers to #5645 and leaves it open
  with a record of what remains. Extending the cylinder test to (c3)
  is a change to a second safety law, and it gets its own review.

**What was considered and dropped**

- Re-reading every leaning part hit against the part solid, as the
  posed rapid law does. The false hits are samples the column reaches
  and the cylinder misses, so the cylinder test on those samples is
  the reading. A solid pass would not see a height-field wall that
  has no mesh.
- Reading the solid's top in a disc about the tip, with no check of
  the shell, the excess or the stock's chord (the first form of the
  #4816 drop). The review showed three real collisions it acquitted: a
  leaning holder 0.6 mm inside a sloped slab, a shank inside a 2 mm
  model excess, and an open or NaN stock mesh. A guard in each caller
  was dropped too: one guard in the sim cannot be skipped by a new
  caller.
- One stock solid under the cap (the second form of the drop). The
  review showed a part taller than its stock: the cap was the part's
  corner, the slab stood far below the shank, and eight real shank
  hits in the part's wall were dropped. A second, optional field for
  the part was dropped too: a caller that left it out would be the
  same hole. One list has one empty state, and it acquits nothing.
- Reporting every leaning column hit as an enclosure. A meeting the
  cylinder confirms is a collision, and the existing pins say so.

**What it would cost to change later**

- `ShankEnclosure` is a stored warning kind. Removing it is a project
  file change. Law (c3) can take the same cylinder test in its own
  change; this one does not move the sweep.
