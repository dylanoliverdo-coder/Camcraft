## #6370 - Drill Geometry tab: hole count beside Detect holes, and a depth summary

**Decided.** The Holes field of a Drill operation now starts with one row:
"Selected holes: N" and the Detect holes button. The button moved from below
the list to this row, so an empty operation shows the count and the recovery
action together. The summary sits above the list, so it shows without a scroll at
1280x720. It names the deepest tip Z first, then the floor, the
break-through basis and the point extension. It covers the
whole list as one summary (the deepest hole the program cuts), not one block
for each hole. A blind hole counts at its floor; a through hole counts at its
floor plus the tip run. The lines are cached on the draft's inputs
(`DrillTipCache` in the frame cache), so a still frame builds nothing.

**Source of the numbers.** The summary calls `drilling::through_tip_run`, the
function the generator calls for the posted tip run, with the same cycle,
tool, break-through and basis. A test compares the summary tip Z with the
generator's own note on the public part `hole_on_pocket_wall.step`.

**No summary.** A stated Bottom (the floors are set by hand), a Spot cycle (it
stops at the entry dimple, not at the floor), a list with a radial hole (the
generator refuses a mixed list), a through hole with an unknown tool and a
refused tip angle show no summary. On a lathe the summary measures to the tip
and ignores a stated break-through (the generator refuses one). The summary
never shows a guessed value.

**Dropped.** One summary block for each hole (long at 1280x720); a summary
on Bore and Thread (the issue names Drill only).

**Not done.** The issue names the refusal of an empty Drill. That refusal is
the one shared line of the fixed action bar. UI owner rules (#6176, #5887)
keep one refusal line and send each reason to the Issues card, so a Drill-only
copy beside the Holes field is not added. Detect holes now sits at the top of
the same tab. A cross (radial) hole has no summary.
