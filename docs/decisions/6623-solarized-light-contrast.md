## #6623 - solarized-light passes the contrast floor through a CamCraft colour correction

**What was decided.** CamCraft corrects two colours of the SolidCraft
built-in theme `solarized-light` before it reads the theme: body `text`
`#536970` becomes `#4c5f66`, and `accent` `#268bd2` becomes `#1f6fa8`. The
table `KIT_COLOUR_FIXES` in `crates/ui/src/egui_app/theme_files/kit.rs`
holds the correction by theme id, next to the existing `icon_palette`
rewrite. The test `every_kit_built_in_theme_is_listed_and_resolves_by_its_id`
now asserts that every built-in kit theme passes `contrast::readable` and
is listed.

**Why.** As shipped, the theme fails two pairs of CamCraft's floor: text on
its panel header `#e3ddc9` reads 4.27:1 (floor 4.5), and the accent (the
selection stroke) reads 2.71:1 there (floor 3.0). A fix of the text only
still refuses the theme. The new colours keep the Solarized hues and read
about 4.9:1 and 4.0:1. The theme data lives in the SolidCraft git
dependency; a fix there needs a SolidCraft change and a new rev in
`Cargo.toml`, a dependency change that waits for the maintainer. The local
correction removes the ERROR line at each start and lists the theme now.

**Dropped.** A SolidCraft fix and rev bump (outside this repository, and a
dependency change). Lowering the floor for built-ins (it would ship an
unreadable theme, against the readability rule). Leaving the theme out
without the log line (it hides a defect).

**Cost to change later.** When SolidCraft ships passing colours, delete the
`solarized-light` entry of `KIT_COLOUR_FIXES`; the test keeps each built-in
at the floor either way. A finding for SolidCraft: its `solarized-light`
text and accent read under 4.5:1 and 3.0:1 on `panel_header`.
