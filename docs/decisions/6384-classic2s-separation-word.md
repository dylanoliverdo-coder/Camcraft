## #6384 - Classic 2S separation requirement shown when the post is chosen

**Decided.**
- One shared limit: `camcraft_post::agie::separation` (`check`, `required_mm`). The five exports (single
  job, punch quality, group, die opening, round profile) and the desktop check call it. The refusal texts
  are the same bytes as before, so the emitted NC and every refusal are unchanged.
- The desktop reads the option as the post does (`posting::agie::separation_gap`) and names the post's own
  refusal. It reports a gap only when the Classic 2S post is chosen for the setup, an active (not
  suppressed) Wire Contour exists, and the separation is not the length that the job needs: zero for a lone
  open cutoff, 1.0 mm for every other job.
- The Post pane shows only the state word "Needs separation" beside the post label. The reason is a row of
  the Issues card (level Note, like "No machine"), with the fix "Set separation" that opens the setup's Post
  page, where the declared option is. The post gate stays the one binding verdict.
- The gap is built when its inputs change (one slot, replaced, so it never grows). The key is the input
  values (`SeparationInputs`): the active Wire Contour operations (open cutoff or not, setup), the
  document's post and script options, and each setup's name, order, own post and own script options.
  Each frame `same_as` compares them with the world by reference, with no clone and no digest; the owned
  values are built on a miss only. It is not keyed on the edit revision. The setup name and order are
  inputs: an operation that names no setup uses the first one (lowest order, then name), and one that names
  a setup finds it by name. The post's own default is a constant of the built-in script.
- The row cause is the post's own refusal text, with no extra prefix. The Post pane's word and the fix
  button name the context.
- Limit: a program that spreads its Wire Contours over several setups is refused by the post itself (the
  works of a group must use one setup). The check names the setup of the first active operation in the order of the world's `each_entity` walk
  (not `setup::operation_order`).

**Why.** The post default is zero, so a closed contour refused only at the post step, and nothing was
written. The user now sees it when the post is chosen.

**Dropped.**
- A new post default of 1.0: that changes posted output for saved jobs and is a post change.
- Level Failed for the row: it would raise the failed count of the pill above the Browser's count, which
  counts operations.
- A message on the post row: the owner rule says state word only; reasons go to the Issues card.

**Cost to change.** The word is one constant (`NEEDS_SEPARATION`); the limits are two constants in one
file. Moving the row to Failed changes one line.
