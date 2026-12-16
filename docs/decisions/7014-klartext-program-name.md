## #7014 - show the real Klartext program name, correct the set_program help

**Decided.** The Post window and the Post page show a read-only row "Program name on control"
for the Heidenhain Klartext post only. It shows the text that the post writes after BEGIN PGM
and END PGM: the stated program number, or CAMCRAFT when none is stated. The comment is never
the name there. The help of `set_program` and the field hints say the same. The posted NC
output does not change.

**Why.** The old help said the comment is the program name on Heidenhain. That is true for the
Heidenhain ISO post and for SINUMERIK, but not for Klartext. An operator calls the program on
the control by this name. The shown name is built by `posting::posted_program_name`, which
reads the same `ProgramId` that the post script reads. A test posts, saves and reopens the
project, and compares the shown name with both blocks.

**Dropped.** A new rule for the name (for example, the comment as name): this changes posted
output and needs its own issue. A row for the other posts: their name is the comment or a
fixed text, and each already has its own text in the help. The refusal of a bad number is
the existing one (1 to 9999, past O9999 for a numbered per-operation program): it is by name
and was not changed.

**Cost to change.** Small. One function and two rows.
