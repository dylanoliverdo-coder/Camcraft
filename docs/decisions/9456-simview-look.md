## #9456 - simview window: the look and the layout of CamCraft

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. The issue has the
slices; each slice adds its choices here.

## Slice 1: the look

- **The palettes and the fonts come from SolidCraft**: `solidcraft-theme`
  (the dark and the light tokens) and `solidcraft-look` (IBM Plex Sans and
  Mono). They are the look of CamCraft (`docs/decisions/853-part2-kit-fonts.md`).
  Both are at the revision of `crates/ui`, and were in the lock file. The
  licence record is `RECOMMENDED.md`, #655.
- **No edge between our crates.** `docs/decisions/2587-simview-window.md`
  dropped `camcraft-ui-kit`, since the edge changes the crate reach that
  `xtask/` pins. The two SolidCraft crates need no such change. The window
  uses no colour of `camcraft-ui-kit`, so a CamCraft theme file does not
  change it.
- **Only with the feature `window`.** `camcraft-sim`, its default build and
  the release packages do not change.
- **No SolidCraft icon.** `solidcraft-look` has the interface icons as data.
  The window installs the fonts only, and no icon table.
- **The theme of the system**, also when it changes while the window is
  open; dark when the system names none. There is no setting for it yet.
- **Colours of a finding.** FAIL is the palette's `form_error`, NOT JUDGED
  its `surface_ink`, and weak text its `text_dim`. The palette's `warning` is
  2.4:1 on the light panel, so it is not used. A test measures each text at
  4.5:1 or more in the two themes. On a selected row all text has the ink of
  a selection. A contrast does not say which colour it is, so a second test
  holds each of these colours in the two themes.
- **Font sizes.** Each theme takes the sizes of its own palette. The two
  palettes have the same sizes at this revision.
- **The ground of the 3D view** is the viewport colour of the palette, not
  the colour of a field.
