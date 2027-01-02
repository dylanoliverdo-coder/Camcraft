## #8587 - a small grip that remains gives a warning that names its length

**Decided.**

- A grip of at most `SMALL_GRIP` (1.0 mm) that is still in the stock gives one
  warning, `Level::Unchecked`, kind `fixture_grip_small`. It names the length.
  It does not hold the post. The three probes of the issue (0.5 mm in the jaws
  of a chuck, 0.05 mm between the jaws of a vise, 0.8 mm of a block under the
  stock) each get their word.
- **A length is read from the material at the steel**, in the frame of the jaw
  or of the top, never from the outermost faces of the section. A gap or a
  groove is no hold. The pieces of one contact are summed.
- **From the real edges, not from a lattice** (pre-reads of #9489, comments
  8210650673 and 8214851773). An uncut stock has its own surface. The facets
  of it are clipped to the box where the steel meets it
  (`crates/app/src/held_stock_near.rs`). Between two neighbour corners nothing
  begins and nothing ends, so one read at the middle stands for the whole
  length. A contact has no least width, and its place on the jaw changes
  nothing. The rows of the pre-read (a stem of 0.20 mm at x 0.02, a leg of
  0.20 mm at x 10.02, a comb moved by 0.125 mm) and a rib of 0.025 mm each say
  their own length.
- **A length that cannot be read is said too.** A vise, a chuck or a top that
  touches the stock, and no length found: the warning says that the length is
  not known. It names no number. The limits below name what is still silent.
- **Each jaw is read at its own face.** The worst jaw speaks. A wide body
  between the jaws, or at the other jaw, holds nothing at this one.
- **A top** says the smaller of its two directions; of the feet of one top the
  best one counts. Where another top at the same height carries more than the
  limit, the small one says nothing. Where a holder holds the part, no top
  says it.
- **A chuck** says its worst jaw. A jaw has what stands at it anywhere over its
  width, so a narrow keyway takes nothing from it.
- **The line of a round side or of a corner is no small grip.** The width that a
  film of it has is a number of the film: an upright bar of 6 mm said `only
  0.914 mm`. The check says nothing about its length, as `main`. A block at an
  angle has its own answer ("a jaw meets an edge of the stock and no flat
  face"), and a lying bar on a top says that it touches in a line (#8305). An
  own stock that stands on its edge on a top has no such word, so there the small
  grip is said, as before.
- **The jaws have one rule for a stock from each source** (review 6582149607 of #9489,
  decision 8277093143). Two rules asked for a face that is known exactly. After
  one facing cut the face of an 18 mm bar was read 0.012 mm too far in, and the
  bar said `only 0.927 mm`. Now the surface is followed from the contact to each
  side, and all is measured from its own outermost point
  (`seat_check_scan.rs`, `draws_back`). A contact is such a line when two things
  are true:
  - at 0.002 mm behind that point it has less than 0.7 of the width that it has
    at 0.02 mm. A flat has the same width, with bevelled corners most of it;
  - the body there is wide: over 1.0 mm at 0.45 mm behind the point, or over 1.5
    mm at 1.0 mm. A step in the surface ends it, so a wide body behind a narrow
    leg does not count. A thin round or square leg (up to 0.9 mm) is a small
    rest and says it.
- **A round of a model has flats, and is a round side too** (comment 8279486081 of
  #9489). With a flat at the jaw it does not draw back, and an upright bar of 25 mm
  with 48 facets said `only 0.610 mm`. So a contact is also such a line when the
  surface there lies on one circle of a round of any size from 2 mm on (`on_a_circle`). A flat
  of the width `w` may stand `w * w / 8 r` inside the circle, and no more: a wide body
  behind a leg does. The flat is at most that of a round of 12 facets. On a top of an
  own stock the same rule is read, and a corner whose two sides both go back by 30
  degrees or less is that of a round; the edge of a square bar is not, and says its
  small grip as before. Dropped: to look at one fixed place 3 mm beside the contact,
  which took the bar itself for a body behind a leg.
- **The check looks where the stock itself touches** (pre-read 8281021248 of #9489, run
  in comment 8281280163). Three kinds of right jobs got a needless word: a round bar with
  a short piece on a wide plate (8 of 2,000 usual jobs), a cut block on its corners in a
  vise, and small or lying round models. One rule for the three:
  - a section over a top is read over the contact of the stock, not at 17 fixed places
    of the whole top. A contact of 15 mm was between two places of a 12 in plate;
  - a contact on a cut stock is looked for over the whole depth of the film, not only in
    its middle. A corner of 90 degrees is at least 0.04 mm wide there, more than the
    step of 0.03125 mm;
  - what is compared with a circle is the part of the surface that is at most a film
    behind its own outermost point, wherever the steel is read. The smallest circle is
    that in the flats of a round of 2 mm with 12 facets.

  Dropped: more fixed places over a top. It moves the failure to shorter contacts.
- **One closed surface is one body** (review 6583535179 of #9489). The pieces of a stock
  are told in its columns, and a rib that is thinner than a column, at an angle to them, is
  joined to its body in none. It counted as scrap: of two lands of 0.798 and 0.45 mm one
  was read (a needless word), and of two ribs of 0.3 mm none (a small grip with no word).
  The small grip reads the surface of an uncut stock that is one closed body, and nothing of
  it is scrap. Two facets are of one body when they share an edge that only these two have:
  blocks that touch at a corner or along an edge are two. The words on the number of pieces
  stay as on `main`, also where they are wrong: a comb of 12 ribs of 0.38 x 6 mm at 45
  degrees "is in 87 pieces", and its seat is not judged.
- **Each hold of `main` stays** (early read 8284216596, decision 8284293161). Only the small
  grip reads that surface. Where a jaw stands, and how high the stock is, comes from the
  piece with the part in the columns, as on `main`. An earlier commit of this work, never in
  the pull request, used the surface there too. It let holds go: a jaw on a block that shares
  only an edge with the stock, on a lug that hangs on a foil of 0.005 to 0.3 mm, and on thin
  ribs at a turn. `main` holds these with "a jaw stands 6.000 mm off the stock" and the like,
  and so does this. In 300 random jobs with ribs, lugs and loose pieces on a turned stock
  `main` holds 148. This holds the same 148 with the same text; that commit let 48 go. The
  price: a jaw that touches two ribs of 0.3 mm at 30 degrees is held as "5.427 mm off the
  stock", as on `main`, and not warned with its 0.600 mm.
- **Scrap is no grip** (pre-read 8276218924 of #9489). The body of a stock in
  pieces has each piece in it. Only the one with the part is held, so a jaw, a
  top and a chuck read only that one (`Held::spans_at`). A vise and a block with
  0.5 mm of the part, and the cut-free frame beside it, now say `only 0.500 mm`.
- The small grip is said also where the user's word confirms a hang.
- **It is one more word and takes no other word away** (pre-read of #9489,
  comment 8269104278). An own stock that is read to a grid cell (a model in two
  pieces) is judged a second time at 0.02 mm, and a gap found there is said
  unless the fixture has a finding already. The small grip does not count as
  one: the vise says its gap of 0.500 mm, as on `main`, and its small grip. All
  other kinds count as before. To let only a hold count was dropped: a spare
  vise, which has a note, would then get a gap of its own.
- `SeatFixture` on a fixture with a small grip only answers as on `main`: it
  "stands at its stock already". The seat is known; the grip is small.
- **No piece counts twice.** On a cut stock, the way back from a contact stops
  at the piece before it. Two ribs of 0.459 and 0.400 mm with 0.004 mm of air
  were read as 1.322 mm and had no word. Air under 0.01 mm can still be read as
  stock (0.863 in place of 0.859 mm).
- **Together with the spare pair of #9536** (`main` with #9731). The two rules
  meet in one place, `judge` in `seat_check_vise.rs`. The pair that carries
  gives the height of the seat, and the grip is read at that height. A higher
  spare pair was a false hold; with a small grip beside it the post now goes on,
  and the word on the small grip is there. A pair that reaches only 0.5 mm under
  the stock is not spare: it holds the post by its height, also where the grip in
  the jaws is small. A spare pair off its floor is held, and a gap of an own stock
  that is read to a cell keeps its word. `grip_and_spare.rs` pins the four. The
  merge takes no other warning or refusal of `main` away: the rules that wait for
  a finding (`stray_jaw`, `real_bed`, `beside`) ask for a hold, and a small grip
  is none.
- **An empty range has no contact**, also one whose end is no number: the length
  is then "not known". The insert of a fixture refuses a nest that misses its
  jaw, so no job is known that gives such a range.
- The limit is one absolute number for all fixtures. A stop that keeps 1.5 mm
  of its block stays silent.

**Limits, named.**

- **A stock that an operation cut** has no list of edges. There a lattice of
  0.25 mm, then of 0.03125 mm, looks for the contact, and each end is read
  exactly. What it finds is there. A contact under 0.03125 mm can be stepped
  over: when nothing else is found, the warning says that the length is not
  known; beside a wider contact it is left out of the sum. The film law of the
  carried stock drops a sliver under one cell before this check sees it, and
  the vise then holds the post ("holds nothing"). Not with a pair of parallels
  that is longer than the jaws: the pair carries the part, the vise is a spare
  one, and nothing is said (0.05 and 0.14 mm with a pair of 150 mm; `main` the
  same; #9505). A block under such a sliver
  is not seen under the part at all, and nothing is said: this silence was
  there before, and it is a row of #9505.
- **An open model stock** (a facet is missing) has no inside. Its surface at
  the steel is read. More than the limit is silent; less is "not known".
- **A wide keyway at a jaw** (4 mm at a 20 mm bar) leaves that jaw no steel to
  touch, and the post is held as before ("a jaw stands 0.201 mm off the
  stock"). A real jaw can hold at the two shoulders.
- **A steel plate thinner than 1.0 mm on its edge** says its own thickness.
  That is all that the stock stands on. Kept.
- **A bevelled leg or a thin round leg** says the width that it has 0.02 mm
  deep: more than the flat that touches by 0.07 mm with bevels at 30 degrees from
  the jaw, 0.23 mm at 10 and 0.46 mm at 5 (comment 8279486081). When the two together
  are over 1.0 mm, nothing is said. In #9505.
- **A leg with the outline of a round** is silent: a flat with a bevel of 30 degrees
  or less at each side, each about as wide as the flat (0.654 mm with bevels at 29
  degrees, 1 of 600 random legs). A round model of under 12 facets, or under 2 mm,
  can still say a small grip. So can a narrow oval whose tip has a radius under about 2.2
  mm: 10.065 x 43.856 mm with 86 facets says `only 0.493 mm` (review 6584014071).
- **A leg with rounded corners** is mostly silent, as on `main` (review 6583535179). The
  film goes round the corner and adds to the flat, and the rest looks like a round side.
  With radii of 0.3 to 2 mm 254 of 300 random legs (a flat of 0.1 to 0.95 mm) have no word;
  with an arc of 3 to 20 mm at one side 297 of 300. A word that comes names too much, by up
  to `2 * sqrt(2 * r * 0.02)` mm: a flat of 0.3 mm with radii of 0.1 mm says 0.420, and with
  0.5 mm nothing; 0.6 with 0.75 says 0.937; 0.9 with 0.1 or more says nothing.
- **A block held on a rounded corner** can say a small grip also with 20 facets to the
  round and more: 3 of 500 random blocks (radius 1 to 4.9 mm, 3 to 12 facets to a corner).
  The flats of the block come soon beside the corner.
- **A bar held on an edge of under about 75 degrees** says a small grip, where `main` says
  nothing: 99 of 100 bars of 30 to 74 degrees, 0 of 100 from 76 on. The body behind such an
  edge is not wide enough for `draws_back`. A wider rule would hide thin legs.
- **A thin rib that meets the jaw at an angle with its corner** is silent, as on `main` (early
  read 8284216596): 0.38 mm thick at 10 and at 35 degrees, 0.8 mm at 45. Its side goes back
  like the side of a wide body. In #9505.
- **A rib that stands out by less than 0.05 mm** and has a tip at a slope is silent, as on
  `main`: 0.3 mm wide and 0.03 mm tall at 3 degrees, 0.5 x 0.04 at 3, 0.8 x 0.045 at 2. The
  surface is followed over the step onto the body behind. With a flat tip it says its length
  (0.5 x 0.045: `only 0.500 mm`). In #9505.
- **A needless word on a lying round model** in three rare kinds, 0 of the 2,000 usual jobs: 2
  to 3 mm with 12 to 16 facets, a flat down, turned by 1 to 5 degrees to the plate (2.0 mm
  with 12 facets, 15 mm long, at 1 degree: `only 0.849 mm`); and 25 to 50 mm, a hair beside a
  flat and 0.0195 mm over the plate (25 mm with 24 facets: `only 0.957 mm`). In #9505.
- **Thin ribs on a stock with a loose piece beside it**: the mesh is no one body, so a rib that
  no column joins counts as scrap again. 3.693 mm of ribs said `only 0.575 mm`. Of the 300 random
  jobs above 5 have a needless word of this kind, and in 4 more the word is right and its
  length too small (0.999 mm said 0.577). In #9505.
- **A chuck reads its jaws 0.21 mm deep** (a grip of 38 mm), to find the flats of
  a round model. A shank that is thinner than its collar by less than that
  counts as held, and a short one adds to the number. In #9505.
- **A large mesh with no even rows** takes long: about 200,000 facets took 259 s
  in place of 49 s in a debug build. The answer is right. In #9505.
- A contact on a top is read once along and once across. A tube corner or a
  bar at 45 degrees over the whole foot reads as wide. The height of the stock
  in the jaws, plain soft jaws and the blocks of a mod vise have no such
  warning. These are in #9505.

**Dropped.**

- A finer lattice: it moves the failure to narrower contacts.
- A relative limit (a share of the jaw width): one share would flag a sound
  chuck grip or miss a sliver in a vise.
- A larger limit (2 mm): it would speak over the stop of 1.5 mm.
- `Level::Hold`: the issue asks for a warning, and a hold would change the post
  of setups that run today.
- The rule that each chord is silent: it silenced a thin round leg too.
- To measure the length of a contact on a round side or at a corner of a cut
  stock. A finer reading is in #9505.

**Cost to change later.** Small. The limit, the texts and the rules are in
`crates/app/src/seat_check_grip.rs`, with one call for each kind of holder.
