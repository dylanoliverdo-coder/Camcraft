## #9288 - A negative "Extend past open edges" is refused at Apply

- **Choice:** the page no longer turns a negative extension into 0 (Off). The
  number stays in the page's draft, and the command's own check refuses it at
  Apply or Generate, by the field's name. The stored value stays.
- **Why:** 0 means Off, so the change dropped an extension with no word. The
  command already refuses a negative number.
- **Dropped:** a range on the number field (it would clamp, and so again change
  what was typed) and a second check on the page.
- **What changes for the user:** a drag below 0 no longer stops at Off. It
  shows a negative number that Apply refuses. The Off switch still sets 0.
- **Cost to change later:** small; a page check can be added on top.
