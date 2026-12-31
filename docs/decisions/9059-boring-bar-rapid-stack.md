## #9059 - The rapid law reads a boring bar with a nose radius

**Decided.**

- Law (d6) (`sim::verify::rapid_stack`, #9001) reads a boring bar with a nose
  radius on a mill as it reads each other tool. It stands down for a nose
  radius only in the mode `Envelope`: that is a turning path, which rides on
  the centre of its nose. `Revolve` stands down as before.
- The reading at each copy of a pattern folder (`Reads::Whole`, #9281) uses the
  same condition. It read only the cutter of such a bar before, so its holder
  could go through a block at a copy.
- `stamp_9059` makes a saved path stale one time: a mill's hole cycle with
  such a bar, where `stamp_9001` holds. A fine bore with such a bar is always
  stale, because its step off the wall is a rapid at the bottom of the hole.
  Such a bar in a pattern folder, or beside a block that another folder shows,
  is stale at each Retract: a rapid straight down is read there too.
- `stamp_9001` asks the question one time and gives the answer to `stamp_9059`.
  So a vouch for a model of unknown fidelity moves neither of the two.
- This change is alone, because it is the only part that lets a collision
  post. The three clear jobs that are refused (F1, F2, F3 of the issue) come in
  a change of their own: a visible refusal is safe. The held lean of a rapid
  with no axis goes to #9056, which reads the leaning rapids.

**Why.** `Tool::geom` keeps the nose radius for a turning insert and for a
boring bar, so the nose alone does not say that the path is a turned one. A
boring bar mounts on two kinds only: Drill (never `Envelope`) and the turned
Boring (`Envelope`). The solid law of `verify::engine` already uses the same
pair of mode and nose.

**Dropped.**

- The kind of the tool in the law: the turned Boring uses the same bar.
- A new field of the verify context: the mode already says it.
- The turned axis of the context (`lathe_axis`): it is empty when no axis fits.

**Cost to change.** Small: one condition in `sim` and one stamp.
