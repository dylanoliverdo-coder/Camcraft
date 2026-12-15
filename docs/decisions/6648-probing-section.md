## #6648 - Probe gets its own Probing section

**Decided:** a new `Section::Probing` (label "Probing", ribbon tab word
"Probe", tab id `probe`, door glyph the probe operation's own icon) holds
the Probe operation. It sits right after Drilling in `Section::ORDER`, so a
mill and a mill-turn show it between Drill and Multi-axis. A lathe and the
cutting tables show no Probing tab: `kinds_for` keeps the machine filter.

**Why:** Probe cuts nothing and is no hole cycle; a user who looks for a
probe finds it in its own group, and later probing cycles (#5594) have a
home. The name says what the stylus does - it measures - and never implies
a spinning tool (maintainer word of 2026-12-11, rule of #6552). Placing it
next to Drilling keeps it beside the hole list it shares.

**Kept the same:** `OpType` tag 38 and every stored id. The first-traverse
reading (`first_traverse::answers`), the upright clearance plane
(`clearance_stock::upright_plane`) and the excess-aware fidelity law give
Probe the answers they gave under Drilling, so no post, toolpath or
simulation result moves.

**Dropped:** placing Probing at the end of the mill sections (after
Multi-axis) - it would split the probe from the hole kinds it works with.
A label like "Probe cycles" was dropped as longer with no gain.

**Cost to change later:** the label, the tab word and the position are
one line each in `kinds.rs` and `ribbon_tabs.rs`, plus the tab lists in
three UI tests. The pixel goldens are made new at the cut.
