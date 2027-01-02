## #9852 - The rotary law reads the true round of the stock, and a ball cuts up to the end of its flute

The two causes in one change, the safe side for each reading and the pins are
decided on the issue
(https://github.com/NeoTech/Camcraft/issues/9852#issuecomment-8185408335).
This record has the choices inside that decision.

**What was decided.**

- **The true radius, not a wider polygon.** The decision permits 32 sides round
  the circle, or the true radius. The law takes the true radius: the standing
  radius of a cell is where its ray leaves the cylinder (`verify::RoundBar`, the
  round that #9335 already reads for the rapid law). The error of this reading is
  0. A polygon of 32 sides round the circle is up to 0.0048 x R too big at its
  corners: 0.45 mm at R 94. It would hold right jobs with 0.3 mm of flute to spare.
- `Field::build` also goes out to the true ends of a round that stands across the
  axis of the turn. For a bar on the axis the cells are the cells of before.
- A new entry `verify::rotary_hits_in` takes the round beside the mesh.
  `rotary_hits` keeps its signature and reads the mesh as it is. The caller says
  that a round is declared: a model that is a polygon is exact.
- **The turn law of #9876 reads the same round.** `verify::rapid_turn_hit` takes the
  round beside the mesh, and the post gate gives it the round that Generate gives to
  `rotary_into`. No round there also compiles, but then a turn through the metal
  between the mesh and the bar posts.
- **The ball ends at the end of the flute.** `Shape::Nose` is the ball under a
  plane across the tool axis. `shapes` gives it for a flute that ends inside the
  ball. A flute as long as the diameter, or longer, keeps the full sphere, so its
  verdict does not change. A rapid has no flute, so it reads the full sphere.
- **What stands over the flute is the shank that the tool states.** The law
  already checks those bands. For a tool with a neck thinner than the ball, the
  part of the sphere over the flute is not read as shank on a feed: the tool has
  no steel there.
- **The number.** The finding already says how far the reach of the flute ends
  short of the standing stock. With the true round that number is the flute that
  is missing, so the text does not change. The pins compare the number with the
  flute that the cut needs.
- **A stamp salt** (`stamp_9852`). A saved clean verdict can be wrong, so it reads
  Stale one time and cannot post. The salt is for the rotary kinds on a declared
  cylinder, or with a ball whose flute is shorter than its diameter. Five stamps of
  three examples (`multiaxis/wrapped`, `wrap-right-inch`, `guided`) are new. Their
  programs did not change by one byte.

**Why.** A strike of the shank must never post. The two readings took away, or did
not see, stock that the shank meets.

**Dropped.**

- A finer mesh for each round stock: it changes the view, the size of each stock
  and the other laws that read the mesh.
- A polygon of many sides for this law: a cast against each side costs more than
  one cylinder, and its reading is not exact.
- The same change for the other laws that read the stock mesh: the issue did not
  test them.

**Not changed.** The field reads its rays at the middle of each cell (0.25 mm), as
before. The module text of `verify::rotary` has the size of that error, for a round
and for an edge of a mesh. The end of a round standing across the rotary axis can
read up to `c / 2` too small, and the cell `c` grows on a large stock (at R 150,
0.150 mm deep can read clear). Each rotary operation is still judged from the whole
setup stock rather than subtracting material cut by an earlier operation (#9989).
#7667 and #9853 change the same law and come after this change.

**Cost to change.** Small and local: one shape in `rotary_geom.rs`, one reading in
`rotary_field.rs`, one parameter of `rotary_into`, one stamp module.
