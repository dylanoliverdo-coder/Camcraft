## #9962 - The window "Guided setup: New setup" is removed

**What was decided.** The row of the setup menu that opened the window, and the
window itself, are gone, in the two places of the menu (the "..." button of the
setup page and the right-click on a setup in the Browser). No other row changed.
The setup page answers the same questions in its groups Machine, Stock, Work
zero, Tools and Workholding, with a mark for what is open, and "New setup" makes
the setup and opens that page in one undo step. "New setup" and "New setup with
this stock and work zero" are as they were.

**"New setup" opens the page from any page.** The UI owner decided on 29 December that
"New setup" makes the setup and opens its page. `State::add_setup` now opens the page of
the new setup whenever one was made, from a setup page, an operation page or none; before, it
did so only when a setup page was open already, and the ribbon button had its own lines for
the rest (taken out of `Cmd::Setups`). The edits of an open operation page are applied first
(`needs_the_page`: the same door as Save and Post), so nothing typed is lost, the undo of the
new setup is one step, and a refused edit makes no setup and says why. Dropped: leaving the
edits to the frame after the click (the setup would be the first undo step, the edit the
second).

**Why.** Two ways for one job meant two sets of controls to maintain. The UI
owner of the team decided on 29 December to keep the page.

**What stays.** The MCP tools that finish a new setup in one step, and the
commands under them in the app crate (they are the tools' own code, and the app
tests of that command cover the refusals and the single undo step). The "Sheet
job" group of a router. The operation Rotary Guided, which is not related.

**Dropped.** Moving the window's code to a place that nothing opens (dead code).
Keeping the row for a while with a note (a second way for one job).

**Cost to change later.** Low: a new window would be drawn over the same commands.

## #5892, #9962 - What changes the 3D view stands in the bottom bar; the Browser has no View drop-down

**The rule (UI owner, 30 December 2026: "Anything that affects the viewport goes into the
bottom bar").** What changes the 3D view stands in the bottom bar of the view, as a button or a
row of its Display menu: what the view shows (the paths, the grid, the axes, the machine, its
envelope), how (display mode, projection), from where (standard views, orbit, pan, zoom, fit,
look at), and Measure. The View menu of the top bar has the window (cards, ribbon, panel
setups). No other card or menu has such a switch. The eye of one object stays with that object
in the Browser; a lasting preference stays in Settings. The rule is in `docs/ui/design.md`
("The bottom bar of the view").

**What was decided.**

- The Display menu, group "View options", has Grid, Origin axes, one flyout "Show" and the
  Projection flyout. "Show" holds All toolpaths, Machine, Work envelope and Operator side (the
  flyout names the verb, so the rows do not repeat it; "All" because the path of the selected
  operation hides with the others when the switch goes off: `hidden_paths`, as on `main`; the
  hover of the button and of the row, the command tip and the guide say "Show or hide the path of
  every operation"). The UI owner's order was a row "Toolpaths" and a flyout "Machine": that is two rows
  more, and measured it makes the menu scroll at 1366 x 768 (the test
  `layout_window_display_menu` went red); a flyout of six rows scrolls too (the kit caps a
  flyout at about four rows and shows arrows). One flyout with the four rows is one row more,
  and the menu has the room. The rows keep the menu open (as the other check rows do) and keep
  their off reasons on hover.
- The default bottom bar gets the button "Show or hide toolpaths" after Frame
  (`viewport_toolbar::DEFAULT`, nine buttons, with Display ten). The row and the button run the
  one command `Cmd::Paths` and show the same state. A list equal to the default is stored as "no
  choice", so a person who never changed the bar gets the button; a list that equals the OLD
  default can come only from a file that this program did not write: it is a choice and stays.
- The table row is "Toolpaths" (it said "Paths", in a menu that the bar does not draw); the
  command search says "Display > Show > All toolpaths" and finds it by "paths", "toolpaths" and
  "show paths".
- The View drop-down of the Browser is gone (the user: "a little weird"). Expand all and
  Collapse all move to the left of the header.

| What stood in the Browser's View drop-down | Where it is now |
|---|---|
| Tool library… | Library menu, "Tools…" (the same window) |
| Machines… | Library menu, "Machines…" (the same window, for the active setup) |
| Post process… | Library menu, "Post processors…" (the same window, for the active setup) |
| Show world origin axes | Display menu, "Origin axes" (was there already) |
| Origin names (link) | Settings, Graphics, "Show origin names" (the link is gone) |
| Show all toolpaths | Display menu, flyout Show, "All toolpaths", and the bar button |
| Show work envelope | Display menu, flyout Show, "Work envelope" |
| Show operator side | Display menu, flyout Show, "Operator side" (dark and unchecked while the envelope is off) |
| Show machine | Display menu, flyout Show, "Machine" |
| Projection (Perspective, Ortho) | Display menu, flyout Projection (was there already) |

**The guard of the visible places** (`tests/menu_ways.rs`) did not catch the loss of Paths: it
counted the whole CATALOGUE of the viewport bar (the buttons a person MAY add) as a place, and
Paths was in it. It counts the DEFAULT bar and the Display menu now, and lists every command
without a place at once. A second guard reads the rule: each switch of the view is a row of the
Display menu and is in no other menu. Back view, Left view and Bottom view are not search-only:
the compass has them (a tip looks along its axis, a second click turns to the opposite side);
`tests/compass.rs` clicks each tip and its second click, and the guard names the compass as a
place. `SEARCH_ONLY` is empty. The search finds the switch by "paths", "toolpaths" and "show
paths" and names its place "Display > Show > All toolpaths".

## The owner rule

A window or a question that stands open belongs to a thing (a setup, a model); the new doors
(Setup, New setup, the Library menu, the command search, undo) change that thing under it. The
rule: such a window keeps the OWNER that it was opened for, its buttons act on that owner, and if
the owner is gone the window closes with a word or the button refuses by name. A draft is never
lost silently.

- The machine editor holds its setup (`MachineEditor::setup`); Apply and Revert act on it. A setup
  that is gone: Apply is refused by name and the draft stays. (Chosen over a new field of the
  command `EditMachineApply`: the editor that queued it is the one open for that path.)
- The Machines and Post processors windows close with a word when their setup is gone
  (`library_menu::close_gone_owners`, each frame); the Library row and the command search are one
  function (`open_in`): an open window stays as it is.
- The question of a machine type switch is for the setup that its text names; another target at
  the answer asks again. Dropped: acting on the named setup by activating it (a second change under
  the user's hand).
- The Apply Cut Recipe window takes the pick of now each frame (dropped: a second early return that
  kept the old pick).
- Typed text that is not placed is a draft that Setup and New setup cannot apply by themselves:
  they wait and say why. (Dropped: placing it at once; it needs a position that only the user knows.)
- "New setup with this stock and work zero" of another setup is one command (`AddSetupFrom`), one
  undo step, rolled back whole on refusal.
- The group Setup: in a narrow window its button goes to the » menu, which listed no row for it; it lists the action now. No width draws the group collapsed as one button (tried every 38 points from 1366 to 300), so no code for that case.
- One accessor reads and writes the setup of all six fixture dialogs (`FixtureLibDialog::setup`, `setup_mut`); the sweep of each frame, `open_in` and the Setup step use it. A dialog of a gone setup closes with a word that says its draft is dropped, and the next Library row opens it for the active setup.
- The unnamed owner (`""`, `None`) counts only while the document names no setup. When a first setup appears (Setup click, redo, an agent), the Setup step and the sweep give the open windows, the machine editor and the dialogs to the first setup (`State::adopt_unnamed_owners`); `owner_stays("")` and `mount_edited` are a second guard, and an undo that takes the setup away closes the window with a word.
- A New or Open document and a tab switch end the Machines window and the fixture dialog of the old document (a same name there is not the same setup); a dialog says so on the status line. The editor and the Post window go with the document.
- The command search is dark for a library where its menu row is, with the row's reason (`library_menu::refusal`); a pick of an open library brings its window to the front and says so, Cut recipes too.
- Not changed, said in the limits: a view under 260 points has no bar; the pointer-down resize
  case; the first Setup click that names the implicit setup (what the owner ordered).
