## #8945 - The hold and verify judge the separation cut length of an Agie job

**Decided.** `posting::agie::checked` calls `camcraft_post::agie::separation::check`
with the option that it already read. The hold of the Post dialog, `verify` and the
post run `checked`, so the three refuse in one text. One open cutoff needs zero.
Each other job (a punch, a die, a DXF contour, a group) is closed and needs 1.0 mm.

**Why.** Only the export functions called the check. The hold and `verify` run no
export, so they let a job through that the post then refused.

- The exports keep their own call. They are public functions of `camcraft-post`,
  and a caller there does not run `checked`.
- `verify` and the hold judge the options of the document. An option that a `post`
  call names is judged by that call only (the rule of #8606). A script that names
  1.0 mm only in its `post` call still posts, and `verify` before it says
  `ok: false`. `set_post_options` puts the value in the document.
- In Issues, the row of the open Post dialog is not shown when a different row
  already stops the post with the same refusal. The separation row stays, because
  it links to the setting. Without this, one cause counts as two stops.

**Dropped.**
- To call `separation_gap` from the hold: it reads the operations a second time in
  its own way, and it does not see the options of a post call.
- To add the separation to the "not run" line (`AGIE_NOT_RUN`): the check needs no
  controller file, so there is no reason not to run it.

**Order of the refusals.** A job with a wrong separation and a quality that its shape
cannot have now names the separation first. The post writes nothing in the two cases.

**Cost to change later.** One call and one condition of a row.
