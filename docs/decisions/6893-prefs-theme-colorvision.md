## #6893 - Theme and colour vision live in the session's prefs, not in a document world

**What was decided.**
- The theme and colour vision in force live in a new
  `app::prefs::SessionPrefs { theme, color_vision }`. The window (`ui`
  `State`) owns it as the field `session_prefs`, beside the document world.
- `ThemeRef` and `ColorVision` are no longer flecs components: the
  `Component` derive and the `world.component::<_>()` registration are
  removed. A world cannot hold them, so a copy into a loaded world is
  impossible by type, not only by convention.
- `theme_of` / `theme_set` / `color_vision_of` / `color_vision_set` keep
  their names and take `&SessionPrefs` / `&mut SessionPrefs` in place of
  `&World`. The UI commands `SelectTheme`, `SelectColorVision` and
  `SelectThemeDialog` change the session, not the document: no history,
  no dirty mark, no `doc_version` change (pinned).
- `world::carry_preferences` is removed and `world::blank_document()`
  takes no argument: nothing carries over to a new or opened world.
- `colorvision::palette_of` and `colorvision::text_inks` read the session
  prefs; the params page's `Cx` carries `session` so `height_row` can ink
  its result line.
- Old project files: the project file has carried no theme since v41, and
  never a colour-vision mode. A file that still has a `theme`,
  `colorVision` or `color_vision` key opens cleanly; serde ignores the
  keys, and the session's choice stays (pinned in `project_roundtrip` and
  the UI `prefs_door` suite). No migration step is needed, because no
  value is read from the document.

**Why.** The issue's "Done means": prefs at session level, no copy into a
loaded world, the commands change prefs and not the document. Removing
the component derive makes the rule a compile error to break.

**Considered and dropped.**
- A process-global cell (like the UI's live theme tokens) for colour
  vision, to avoid threading the session into `height_row`: dropped,
  because two windows or parallel test States would share one value.
- Moving the two enums from `schema.rs` into `prefs.rs`: dropped for
  churn (many imports of `camcraft_app::schema::{ThemeRef, ColorVision}`);
  they stay as plain data types in `schema.rs`.
- An MCP tool for theme or colour vision: none existed before this change
  and the MCP session is headless (it draws no screen), so there is no
  parity gap that this PR opens. Not added.

**Boundary ratchet.** `xtask/src/boundary_counter.rs` still lists
`theme_set` and `color_vision_set` in its deny list of world-writing
functions. They no longer write a world. The list is a process file and
is not changed here; the count can only fall from this change.

**Cost to change later.** Low: one struct and one State field; the
accessors are the only readers.
