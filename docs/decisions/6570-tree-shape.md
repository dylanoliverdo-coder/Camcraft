## #6570, #7841 - The Browser is the program: setups, their operations, the models

**Decided.**

- A setup is one node with its machine and its post under its name. Its operations are its direct children. The rows "Setups", WCS, Stock, Operations, "Tools in this setup", Fixtures, Machine and Post go, with the section header SETUP.
- Each thing that a row did has a place:
  - its page: a group of the Setup home;
  - its facts (stock size, work offset, tools, fixtures, own machine or post): the tooltip of the setup;
  - its verbs: the menu of the setup, on its Browser row and in the header of its page. "Add to the program" has Paste, Apply Cut Recipe and the pause, home and optional stop; "Workholding" has the imports, the library and the generated fixtures;
  - its eye: "Hide stock" and "Hide work zero" in that menu;
  - Del on the selected work zero: "Delete work zero" in that menu.
- The "Setups" page goes: the Browser is the list, and the menu makes and deletes setups. The ribbon cell "Setups" opens the page of the active setup.
- Replaced by `343-setup-rows-and-fixtures-in-the-browser.md`: the short rows under a setup (Stock, Work zero, Tools, Fixtures) stay, and a fixture stands under its setup's Fixtures row, not under MODELS. The two points below and the line "Considered and dropped" read as before that decision.
- A fixture and a placed profile stand under MODELS, one time. A fixture says how the collision check judges it, and its setup when there are more.
- The radio shows only when there is a choice. A setup folds by its arrow.
- A document that names no setup has one node "Setup".

**Considered and dropped.** Short rows that open the matching group: the same five words two times on the screen, and the operations below the fold.

**Cost to change.** `browser_tree::setup_rows` and `setup_home/menu.rs`.
