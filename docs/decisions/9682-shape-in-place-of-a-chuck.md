## #9682 - Steel inside the work: a shape in the place of a chuck is read as it is drawn

**What was decided.** `fixture_in_work` reads a built-in chuck from its sizes
(with open jaws, closed on the true bar) only while the drawn mesh is the mesh
of those sizes. If not, it reads the drawn mesh, as for each imported fixture.
The two meshes are compared facet for facet, to 1e-6 mm.

**Why.** A project that was saved after an import over a chuck keeps the sizes
of the chuck. The check then read the chuck that is no longer there, and steel
that was drawn in the bar posted without a word.

**Not changed.** `rotary_stack` also reads the sizes of an accessory, the
rotary subplate. It takes the larger of the sizes and the top of the drawn
mesh, so old sizes can only make the swing check stricter. To leave out the
sizes there would lose the steel under the rotary.

**Dropped.** To take the old sizes off when a project is opened. It changes the
file of the user, and each other reader of the sizes would need its own check.

**Cost to change later.** Small: one question in one function,
`Accessory::is_drawn_as`.
