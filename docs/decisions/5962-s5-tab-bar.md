# 5962 slice 5: the section tab strip on the kit

Issue #5962, slice 5 (the section tab strip of the operation page).

## Chosen

- `op_tabs::tab_bar` draws the section tabs with the kit segmented control.
  The strip is one control for each row. A row takes the next section while
  the kit's own width for the row (`PageSwitch::width`) still fits the pane.
  The pane is about 22 percent of the window, so the strip must wrap (the
  pane-width law of M1.4); the kit has no wrapping tab strip.
- The open tab is the kit segment that is on (`Segments::states`). Each row
  has its own control, so a row that holds no open tab shows no open segment.
- The open tab stays view state (`State::op_tab`): a click queues no command.
- Deleted: the CamCraft tab painter, the accent label (`accent_label`), the
  section icon table (`sec_icon`) and their tests: `accent_tests`, the
  `op_tabs_respect_theme_tokens_and_clamps` test and
  `every_section_tab_has_its_own_svg_mastered_icon`.

## Visible change

- The tabs are kit segments, not accent-filled tabs with a rule under the
  strip. The open tab is the kit's selected segment.
- The tabs have no glyph. The kit draws a segment icon only from its own icon
  set, and the owner decision of 6 Dec 2026 says to conform to SolidCraft.

## Dropped

- The `sec-*` glyphs in the tab strip. The `Icon::Sec*` variants and the
  `op_tab_*` theme tokens stay in this slice: a later slice removes them with
  their masters, so this PR does not change the theme file format.
- A local copy of a wrapping tab strip.
