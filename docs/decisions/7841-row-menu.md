## #7841 - The menu of an operation row has the daily actions

**Decided.**

- The menu of an operation row is: Edit, Generate, Simulate from here; Duplicate, Suppress, Rename, Change kind; Move up, Move down, More; Delete. The kinds are a submenu now: the list was longer than the window. "More" has copy, paste, cut recipe, clear toolpath, the after-action and the pause, home and optional stop.
- A change of kind keeps its question, one step deeper.
- The menu shows a key only when that key does the same on the selected row: Enter, F2, Delete, and the keys of Generate, Copy and Paste. F2 works in the Browser now. Duplicate and Move have no key yet.
- A dark item says why on hover.
- The row under the pointer has a "..." button that opens the same menu. It stands in the place of the state glyph, as in the mockup: a trailing action of the kit row would move the eye under the pointer.
- Paste puts the copy in the setup that it came from, as before, by the key and by the menu of an operation. The menu of a setup pastes into that setup.
- Duplicate is a copy and a paste in one undo step. It leaves the clipboard alone, and says the reason of Copy when an operation cannot be copied.
- "Simulate from here" is view state: it opens the simulation with the playhead at the start of the operation.
- The Browser is 246 points wide in a new layout (it was 229). A saved layout keeps its own width.

**Considered and dropped.** Alt+Up and Alt+Down for the moves, and Ctrl+D, from the mockup: they belong in the one command table with their tests, in slice 30 (the keyboard set).

**Cost to change.** `tree_menu::op_items`.
