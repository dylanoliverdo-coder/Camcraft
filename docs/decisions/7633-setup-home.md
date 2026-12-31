## #7633, #7017 - The Setup home: one page for a setup

**Decided.**

- A setup has one Properties page with five fold groups in the order of the work: Machine, Stock, Work zero, Tools, Workholding. It is the page of the setup row and the page for no selection. The "No operation selected" page and the separate pages for the stock, the work zero, the tools and the fixtures go.
- A group hosts the body of the page that it replaces. No command, refusal or check changed with the move.
- What a job needs now and then is behind "Advanced" in its group. The part orientation comes first in "Work zero", because a second setup starts with it.
- At most two groups are open; a third one folds the oldest. A link that names a group (a Browser row, an Issues button) opens that group and scrolls to it. Which groups are open is view state of one setup in one project: no undo step, not saved.
- The groups come from a table by machine kind (`setup_home::groups_for`, a match without a rest arm). All kinds share one table now; turning, wire EDM and sheet work can get their own bodies later.
- A click on the name of a setup is a look, as before: it activates nothing. The page of a setup that is not active says so, has one button to activate it, and draws no field. A click on its Stock, Work zero, Tools or Fixtures activates the setup, because those groups edit the active one.
- The marked row, the open page with its editor, and what Delete acts on are one thing (`state_subject.rs`). `State::show` sets them in one step, and each door goes through it: a row, a menu, a button of Issues, the ribbon, Close. `State::land_on` does the same for a command that opens the page of what it made. `State::follow_subject` brings them in step after each change of the document: undo, redo, the radio, a new setup, a delete, an agent. The two fields are private in the build of the window, and a test reads the sources for a second writer.
- A thing is known by itself: the project, the entity with its generation, and its kind (`state_thing.rs`), never by its name alone. A Delete, a Paste, a Duplicate or a pick that waits in the queue holds the thing that it was for. When the thing is gone, or another project is open, the action is dropped and the status line says so. The thing of a page comes back only with the undo or the redo of its own step. A body that is picked in the view and goes takes only its own pick away.
- The row of a folded setup has the mark of the thing inside that Delete takes, and names it in place of the machine.
- The folder of a pattern has the page of its setup, as a pause.
- The page of an operation of a setup that is not active says that picks are refused, with a button that makes the setup active. The operation stays open.
- For the setup itself, its tools and its fixtures nothing is picked. One exception: a body that is picked stays picked on the Fixtures page, because "Mark ... as fixture" needs it. Then both rows are marked.
- A click on a pause opens the page of its setup, because a pause has no page of its own.
- A click on a body in the view picks it as geometry and leaves the page, as before.
- A click on an operation or a pause activates no setup, as before. A pick in the view for an operation of a setup that is not active is refused and names both setups: the place would be one of the other setup (`pick_home::other_setup`).
- A click on a row opens its group, also when the user folded it. The page follows the target and its setup, so the Work zero of another setup opens too.
- What holds for the page holds at each group of it: the note in Issues for a stock that cannot be taken over, the picture of the incoming stock, and the text form of the stock (`setup_groups::page_setup`).
- The page has no Close button: closing it would show the same page.
- The verbs of a setup are in the "Setup actions" menu of the page header. An item that cannot run says why on hover.

**Considered and dropped.** One long page without folds: the work zero alone is taller than a 1366 x 768 window.

**Cost to change.** The table in `setup_home.rs` and the bodies in `setup_home/bodies.rs`.
