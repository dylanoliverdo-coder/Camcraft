## #7396 - the incoming box holds every bit of the carried material

**Decided.**
- `Body::holding_bounds` (new `crates/sim/src/stock_sim/carry_bounds.rs`) starts from `Body::bounds` and widens each side face past any material that stands between a column's centre and the empty centre beyond it.
  - With continuous history, the face is found by bisection over the body's exact ray reads. Per lattice line on that side, one read at the current bound, and about 20 reads only where the face moves past it. The result lies outward of the face, within 1e-6.
  - Without history, the face reaches the empty column's centre: the most the lattice cannot rule out.
  - At the lattice's own edge (the blank's face) nothing changes.
- `setup_stock::incoming` (the setup sheet's incoming box, and `get_setup_incoming_stock`) and the setup sheet's incoming shape use it. `Body::bounds` itself does not change, so the render floor and the other readers keep the lattice box.

**Why.** A column is read at its centre. A face between a cell edge and the empty centre beyond it was cut off at the edge, up to half a cell inside the material. What reaches a setup always holds the part, so a box smaller than the part misleads whatever is placed on it. Vise jaws closed on that box went into the stock, and the carried-workholding law refused them.

**Considered and dropped.**
- Widening every face by half a cell: it holds the material but loosens every face of a history body by up to a cell, where exact reads cost a few hundred rays.
- Changing `Body::bounds`: its other readers want the lattice box (the render floor is a per-column height, not a side face).
- Reading the material on every line by bisection: one read at the current bound settles almost every line, since the material on a line runs unbroken from its outermost column out to the face.

**Cost to change later.** One method on `Body` and two call sites. A body whose material can break off within a cell beyond its outermost column (a fin thinner than a cell) needs reads beyond that column.
