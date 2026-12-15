## #6369 - Pocket: one line for top, floor and max depth per pass; closed rest group names its source

**Decided.**
- The 2D Pocket Heights tab shows one line at the top: `Top <z> · Floor <z> · Max depth per pass <step>`. Top and floor use the same readout as the Contour's folded Heights summary (`heights_row::summary_z`), so a tilted or world-Z case reads as there. When the pocket has a floor allowance (#4718), the line names it beside the floor: `Floor 5.000 (+0.250 floor stock)`, because the path cuts to the floor plus that allowance. A step that is not a positive finite number reads "not set"; Apply still refuses it by name.
- When the Rest machining group shows no body (the switch is off, or the group is folded), one weak line under its header names the active source: "Rest from entered tool Ø <d>", "Rest from previous operations", or "Off: no rest source".

**Why.** The issue asks for the three heights in one place and for the active rest source with the group closed. The Contour page already uses compact summaries of resolved values (#6365 audit note).

**Dropped.**
- A new summary row in the Passes tab: the heights live on the Heights tab, so the line sits there.
- Showing the line only for Pocket: the 2D Adaptive and 2D Offset pages share the Heights tab but their issue is not this one. They keep today's layout.
- A total depth value: not asked for.

**Cost to change.** Low: two small functions (`levels_line`, `rest_summary`) and their tests.
