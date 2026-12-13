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
