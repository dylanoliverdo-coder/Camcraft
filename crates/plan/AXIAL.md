# Axial work on a placed solid

These planning calls read the first upright setup in millimetres. Keep the same model, setup, tools and placement from census to generation. Reread indices after any edit. Generated operations must go through the normal verification, stock and hold checks.

* `plan_hole_floors` returns a zero-based list. A wide seat needs a unique top ring from the model in this pose and a section of both solid and air just below. An input section alone cannot establish a mouth.
* `plan_hole_guard` takes model and two arrays. A seat states xy, entry_z, depth and diameter. A pilot before a finishing pass states diameter and finished_limits as lower and upper size. If any member is refused, withhold its operation and revisit dependants before regenerating. Do not pass thread pilots as reamer pilots.
* `plan_thread` reads model, holes (indices in the native census), pilot_tool and cutter (document names) and print. Submit each returned operation to add_operation in order, then generate and verify. The print object requires callout including class, thread_depth, drill_depth at full diameter, pilot_limits. Optional tap_lead states axial length in mm. A missing or excessive tap lead requires a suitable thread mill. Only mill recipes are implemented. The pilot is a flat-bottom drill to the drawn floor. The thread helix uses the basic minor radius so the actual pitch depth lands at nominal major diameter. The axial quarter-pitch entry is below the first complete turn. A drawing with insufficient relief requires a different strategy.
* The only supported thread families are the right-hand metric 6H and Unified 2B rows in the native tables. The class constrains pilot diameter. A geometric replay cannot certify thread fit, pitch diameter, spring, runout or a gauge result.

## Choices

|Control|Default|Limit and reason|
|---|---|---|
|side|active first setup|An indexed or later setup needs its own transformed evidence.|
|target and grouping|one supplied group in list order|Distinct recognized holes sharing the same callout and depths. No automatic targeting of an unrelated hole.|
|cutter|caller supplies both document tools|Check drill, pitch, flank, shank and reach. A missing tool is a hold.|
|strategy and order|flat pilot then internal thread mill|No synchronized tap assumed. No material removal inferred from a selection.|
|print.infeed|one thread height|Positive up to the native radial thread depth. Lower for more passes.|
|print.climb|true|Boolean. Controls helix travel, independent of the thread hand.|
|feed and spindle|document and machine settings|Use CamCraft's tool and operation controls and verify again after changes.|

The floor probe can consume one closed, explicitly dimensioned STEP import from the same thread. Any byte difference or a missing handoff triggers ordinary import. Only complete floor readings for exactly the same STEP bytes, pose and hole vector can be reused. Mouth recognition is always fresh.

## Conical seats

Use `plan_countersink` with `model`, the zero-based `hole` in that first setup,
and `print` containing `pilot`, `mouth`, `surface_z` and `included_deg`. All
lengths are mm. Omitting the hole asks for a tool specification only. The
`cutter` record takes `diameter`, `included_deg`, `tip` (diameter), `flute`
and `stickout`. No missing number stands for zero. Target and cutter have
no implicit choice. Only a through pilot with a matching cone junction,
a documented sharp point, sufficient projection, and the exact flank can
return an axis depth. Confirm the model's flank separately. This is a tool
request, never a cut. A truncated cone is outside native verification.

## Back work

`detect_pockets` takes an optional `setup`. Omission keeps document coordinates.
Specify the active setup to read and create in its placed frame. New targets
must come from this frame. Keep the original solid and first operations.

For a two-hold job, generate and verify the front operations first. Use
`add_setup` with `datum_from`, then `turn_part` about X through 180 degrees
with pivot `part_centre`. Read the actual placement back. Select
`from_previous` if it is not already effective. Set the second offset, place
the second hold, generate and verify again. Then call `plan_reverse` with
`model`, `prior` and `targets` (complete ordered operation keys on each
side) and `hold` (second fixture name). It resimulates the job, checking
the effective stock source. A clean stock result is separate from the
fixture, gripping force and feature checks.

The caller chooses the fixtures, jaw opening, placement, offset, cutters
and strategies through ordinary CamCraft commands. There are no implicit
fixtures or targets. Only the front-as-modelled and X half-turn alignment
pair is accepted by this reader. A different hold order, absent operation
or fresh second block would check a different workpiece.
