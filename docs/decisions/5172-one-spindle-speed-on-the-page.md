## #5172 - the operation page has one spindle speed

**Decided.** The page had "Spindle speed", which wrote the tool, and "Operation speed", which wrote the
operation. It has one field now, "Spindle speed". It shows the speed that the program gets: "5800 (tool)" and "rpm",
or the operation's own number with "Clear" behind it. A typed number is for this operation. The speed of the
tool is set in the tool library.

- **One block, in one order on each kind:** the tool, "= T2 · flat end mill Ø10.000", the door to the library,
  the speed, the surface speed and the feed. Right under them stand the line and the warning that say where the
  two come from. Then the coolant, "Advanced", and the rest of the cutting data, which folds.
- **On the page of a turning operation** the speed is the first row under "Feed rates". Above that heading it
  stood without a name for its group. The coolant of the pages with tabs went from their head to that tab.
- **The number of the tool** is the one that the program posts. It is left out where the post refuses it.
- **rpm or surface speed:** the unit behind the number is a button that changes it, as before.
- **A milling feed stays** when the speed is typed. That it follows comes later, with the surface speed and the
  feed per tooth that stay with a tool.
- **A turning operation** at constant surface speed shows the G96 line and "Use fixed rpm". Its feed is stored
  per minute and posted per revolution, so the page keeps the feed per revolution at each change of the speed.
  Without that, one click made F0.2 to F0.36 where the tool states 1500 rpm. The new feed stands in its field at
  once, with the feed per revolution under it. The document has the numbers of the page, and the post judges
  them as if they were typed.
- **A tap** has no field, because its feed is its pitch at the speed of the tool.

**Why.** Two fields with nearly the same name, and one of them changed other operations.

**Dropped.** The surface speed inside the field: it did not fit beside "(tool)" in the usual width.

**Cost to change later.** Nothing is stored: the field writes the same number as "Operation speed" did.
