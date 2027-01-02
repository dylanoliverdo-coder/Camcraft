## #10134 - A strap clamp, a soft jaw and a rotary subplate in a jaw of a mod vise hold the post

**Decided:** The law of #9966 and #9984 reads three more kinds of steel: a strap clamp, a soft jaw and a rotary subplate. The finding is the same: the kind `fixture_in_a_jaw`, the name of the steel, the name of the jaw and the distance to move. Each kind is read by the steel that it is made of.

**Why:** The steel cannot stand where it is drawn. The operator puts it against the jaw, nearer to the cut, and each fixture check read it in the wrong place.

**The choices:**

- **The stud of a strap clamp is round.** It is read as a polygon round its circle, with flats that are at most 0.005 mm off it. That is a quarter of the contact tolerance (`held_stock::TOL`, 0.02 mm). The box round the stud, and the 16 flats of the drawn stud, hold a clamp that is clear at the corner of a jaw. The room under the strap is no steel, so a strap can lie on the jaw.
- **A soft jaw is less its nest.** The outline that the nest leaves is the one that the drawing uses (`Nest::top`). A jaw can stand in the room of a nest that is cut through. The floor of a nest is steel.
- **A subplate is less its two bores.** The drawing has the bores solid. A jaw can stand in the room of a wide bore, so the drawn solid would hold a right job.
- **The distance is the shortest straight move along a side of the steel or of the jaw**, as for the other kinds. A shorter slanted move can exist; the figure is always sufficient.
- **A shape that cannot be made from its sizes is held** where the box round it meets a jaw. The text says that the shape cannot be read and why, and asks to move the steel clear of the jaw. No command and no project file makes such a nest today: each checks it first.
- **An imported shape is said, not held,** as #9966 decided for a block. The old sizes say nothing of it. Where the box round it meets the jaw, the post gives the warning that nothing checked the pair. `main` gave no word for the three kinds.
- **For a block, parallels and a step block nothing changes.** The solids are convex prisms now, and a box is one of them. The condition for a hold and the figure stay.

**Figures of the issue that are not used:** the issue gives 15 mm for the strap clamp and for the subplate. That is not the move. The strap clamp comes out over the face after 25 mm, and the subplate comes out past the end of the jaw after 23.5 mm.

**Dropped:** the box round the stud and the drawn stud (they hold clear steel at a corner); the subplate as a solid plate.

**Not in this change:** chucks at a mod vise jaw, and an imported fixture that is no accessory.

**Cost to change later:** low. The shapes are one file, `crates/app/src/seat_check_mod_jaw_shapes.rs`.
