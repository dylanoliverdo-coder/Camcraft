## #6302 - Model group picker on the kit menu (slice I)

**What was decided.** The model group chooser and the member checklist
(`model_group_menu.rs`) are rows of the kit menu popup (`Menu::popup`). A
group, a model, "New model group...", "Apply members" and "Cancel" are menu
rows. A member row is a check row that keeps the menu open.

**Behaviour kept.** The same commands and values are committed: one
`SetMembers` for a group pick or for Apply, one `Create` for "New model
group". A click on the group that holds the model changes nothing. A press
outside closes the picker only when it hangs on a Browser row. A lost
window focus closes nothing. Tests pin each of these cases
(`model_groups_picker.rs`, `model_groups_picker_keys.rs`).

**Behaviour changed: Escape.** The kit menu takes Escape (and the arrow
keys) while the picker is open. Escape is now Cancel: it closes the chooser
or the checklist and writes nothing, as docs/ui/structure.md section 2
says ("Escape and the close button are Cancel"). Before, the hand-drawn
panel ignored Escape. The picker reads the kit's close report for Escape
only. With the picker closed it takes no key, so another kit window or menu
still gets Escape (tested with the Display menu).

**Why.** Audit group I of #6292: menus drawn by hand on an `Area` use the
kit menu. A hand-drawn panel with raw `ui.button`, `ui.checkbox` and
`ui.selectable_label` gave a second look for the same control.

**Dropped.** Escape as a no-op (the first version of this slice kept it;
the review asked for the structure.md rule). The other hand-drawn Area
menus (ribbon group menu, View door) are other slices.

**Cost to change.** Low: the `out.close && escape` branch in `draw_picker`.
