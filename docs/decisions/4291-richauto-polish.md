## #4291 - RichAuto DSP A11 post: flood code by number, VFD note, refusal texts

**What was decided.**
- The flood coolant code of the machine is compared as an M number:
  `M8`, `M08`, `M008` (any case, spaces trimmed) are one code and post as
  `M8`. Any other number, or a text that is not `M` and digits, is refused
  as before ("requires M8, got ...").
- The header note now reads `(VFD: 3 OUTPUT LINES S1-S3 ENCODE 8 SPEED STEPS)`.
  The A11 has three outputs (Y2 to Y4, marked S1 to S3); their states
  encode 8 speed steps.
- The G41/G42 refusal says that this post does not support radius
  compensation, because the A11 has no D word and no tool radius table.
- The G84 refusal says that this post does not support tapping, because a
  standard A11 has no spindle encoder input and no reverse spindle output.
- Refusal behaviour is unchanged.

**Why.** The issue's "Done means". The note text is shorter than the
issue's wording because `note()` in the post cuts a comment at 48
characters; the chosen text is 46 characters and keeps the full meaning.

**Dropped.** Keeping the label `VFD MULTI-SPEED:` - with it, the full
statement does not fit in 48 characters. The 2026-12-05 field-data
comment on #4291 is not covered by this PR.

**Cost to change later.** One line in `assets/posts/richauto.cps` and the
22 richauto goldens that hold the note.
