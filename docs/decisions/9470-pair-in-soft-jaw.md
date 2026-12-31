## #9470 - A pair of parallels in a soft jaw holds the post

- **Decided:** In a vise with soft jaws at the stock, each pair of parallels
  is read against the clamping faces. The post is held when the pair
  - reaches more than 0.02 mm past the face of a soft jaw that it meets in
    height and along the jaws;
  - reaches more than 0.02 mm past a jaw of the vise;
  - runs across the jaws.

  The text names the pair, the depth and the soft jaw.
- **Why:** The real bar cannot stand in steel. It stands at a different place
  than the drawn one, and a hole that clears the drawn bar goes into the real
  one. Without soft jaws the check of the vise covers this. With them, only
  the height of the pair was read.
- **The person moves the pair.** The seat of the vise is refused with "stand
  the parallels between the jaws, along them". When the pair is wider than the
  room, the text also says how wide a pair can be. The word that the part hangs
  does not cover the finding.
- **The face comes from the steel, not from the frame.** A plain soft jaw that
  faces the other way is the same box. The real soft jaw stands against the jaw
  of the vise. Thus one that is drawn deeper has its face where its thickness
  ends, as the check of the grip reads it.
- **A nest gives room only where it is cut through.** Below the floor of a nest
  the jaw is steel, and a pair on the floor of the vise meets it. A nest with no
  steel at the height of the pair gives room up to its nearest wall over the
  length of the bars. The nest is read as it is cut, with its clearance. In each
  other case (a jaw that is turned out of line, or a nest that is not open at the
  face) the jaw counts as a full block. That is the safe side.
- **Soft jaws that are wider than the vise.** A pair along such a jaw counts,
  also beyond the end of the vise's own jaws (`shims_between`). It is always
  read against the faces. Its height and its floor count for the seat of the
  part only when stock stands over it: a spare pair at the end of the soft jaws
  carries nothing, and a taller one would put the vise at a wrong height.
- **Considered and dropped:** An automatic move of the pair between the soft
  jaws. It changes where a bar stands without a person who looks at it, and
  #9461 changes the seat of a pair at this time.
- **Considered and dropped:** To change `shims::between`. #9461 changes it, and
  it also makes a pair count when only one bar is between the jaws.
- **With #9461 on `main`:** A pair counts while a part of its span is between the
  jaws of the vise. `out_of_place` reads the jaws of the vise too, so it takes
  the place of the loop over `Shim::jaw` that #9461 put in the soft-jaw check:
  one pair is named one time.
- **Limits:** A block under the part is not read against the soft jaws.
- **Cost to change later:** Low. It is `out_of_place` and `shims_between` in one
  file, and one test file, `parallels_in_soft_jaw.rs`.
