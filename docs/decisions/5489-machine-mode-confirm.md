## #5489 - A machine-mode switch over operations asks first; unfit operations read Blocked; the post chip flags a post that does not serve the machine

**What was decided.**

- A mode row of the machine-mode list mounts at once only when the target
  setup (or the document, under `State::machine_target`) has no
  operations whose machine changes. Otherwise it holds the switch in
  `State::mode_prompt` and opens a Switch / Cancel confirm through
  SolidCraft's `Confirm` (`kit_prompt`). The prompt names the operations
  whose kind the new machine cannot run (skipping `part_in_spindle`
  setups, matching `posting_family::misfit`) and the post if it does not
  serve that machine. Switch mounts the machine as the one undoable
  `LoadBuiltinMachine` of before, so one Undo restores the old machine.
  Cancel, Escape and the close button change nothing; Enter gives no
  answer, matching the UI owner decision for decision prompts (#6176).
- An operation whose setup's machine cannot run its kind reads `Blocked`
  in the one operation state (#5488), with the reason as its text. The
  reason comes from `posting_family::misfit`, the same law the post
  refuses on, so the Browser and the post never disagree.
- The post is not changed with the machine. The status chip shows the
  post with a "not for <machine>" flag while the post does not serve the
  document's machine (`posting::post_serves`). A user's own post file is
  not judged: its dialect is unknown before the post.

**Why.** The issue asks for a warning before the switch and for a visible
flag on unfit operations and a mismatched post. A flag keeps the user's
post choice and is undone with the machine; it is the smaller change.

**Considered and dropped.**

- Changing the post with the machine: it picks a post for the user that
  he may not own or want, and needs a rule for which post of a family.
- Deleting or suppressing unfit operations on Switch: it loses work and
  is not asked for; the post already refuses them.
- A prompt on every switch: the issue says an empty document needs none.

**Cost to change later.** Small: a post change can ride the same
`LoadBuiltinMachine` command, and the prompt text is in
`machine_modes::ModeSwitch`.
