## #6385 - same work offset warning

**Decided.** Two or more setups that post the same work offset give one
row in the Issues card at level Review (a warning). The row names every
setup that shares the offset and the offset word of the post ("work
offset G54", or "work offset 1" when the post names no offsets). Its fix,
"Choose offset", makes the last of the setups active and opens its WCS page,
where the offset picker is. It blocks neither Generate
nor the post: the post gate decides alone.

**Why.** A setup name does not move the part, so a flipped second setup
on G54 is easy to miss. One shared offset can be correct, so the row is
not a refusal. Level Review is the existing "current, with warnings to
read before the post" level.

**Dropped.**
- The existing Post page fix. A clash is fixed by the work offset, not by
  the post, and no existing `Fix` opens the picker. A new `Fix::ChooseOffset`
  is used. Cost: it adds arms in `rows.rs`, `issues_card.rs` and
  `tests/issues_card/jobs_agree.rs`, which open PRs #6519, #6165, #6811 and
  #6631 also change; a textual conflict is likely and easy to resolve.
- A row for each pair of setups. One row for each shared offset is shorter.
- Level Failed or a refusal in the post. The issue asks for a warning.

**Cost to change.** Low. The rows are in
`crates/ui/src/egui_app/issues_card/same_offset.rs`, built inside the
per-revision cache of `setup_refusals.rs`.
