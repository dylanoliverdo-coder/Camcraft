# Axial work on a placed solid

These planning calls read the first upright setup in millimetres. Keep the same model, setup, tools and placement from census to generation. Reread indices after any edit. Generated operations must go through the normal verification, stock and hold checks.

* `plan_hole_floors` returns a zero-based list. A wide seat needs a unique top ring from the model in this pose and a section of both solid and air just below. An input section alone cannot establish a mouth.
* `plan_hole_guard` takes model and two arrays. A seat states xy, entry_z, depth and diameter. A pilot before a finishing pass states diameter and finished_limits as lower and upper size. If any member is refused, withhold its operation and revisit dependants before regenerating. Do not pass thread pilots as reamer pilots.
* `plan_thread` reads model, holes (indices in the native census), pilot_tool and cutter (document names) and print. Submit each returned operation to add_operation in order, then generate and verify. The print object requires callout including class, thread_depth, drill_depth at full diameter, pilot_limits. Optional tap_lead states axial length in mm. A missing or excessive tap lead requires a suitable thread mill. Only mill recipes are implemented. The selected pilot tool determines the operation. A flat drill cuts to the drawn floor. A square centre-cutting end mill uses Bore at the model diameter. The latter lets the stock check follow the actual bore sweep without the diameter allowance applied to a paired drill. The helix reference is the greater of the pilot and basic minor radii. Its allowance is the excess over basic. This keeps the finish circle at the nominal major even when the class minimum rounds below basic. Verification still has to recognise the physical mouth. A smaller custom infeed can change the intermediate crest count and positions. Keep the returned hole radius and depth_allowance together. A negative or excessive allowance is refused. The axial quarter-pitch entry is below the first complete turn. A drawing with insufficient relief requires a different strategy.
* Internal metric 6H and Unified 2B rows use the native tables. A missing metric pitch selects the native coarse series. Append -LH for a left-hand thread. The default hand is right. An external class such as 6h cannot establish an internal callout. The class constrains pilot diameter. A geometric replay cannot certify thread fit, pitch diameter, spring, runout or a gauge result.

## Choices

|Control|Default|Limit and reason|
|---|---|---|
|pilot_tool|explicit document tool|Flat drill or square centre-cutting end mill. Mill diameter strictly between half and all of each bore diameter for centre coverage and orbital room. Both methods require flute reach to full pilot depth, a closed floor and agreement with class and drawing limits.|
|pilots[].max_ream_stock_mm|0.30 mm diametral|Positive. Limit at the largest permitted finished diameter. The default is the upper quartile of the shared pilot policy, not a tool rating. Use a limit supported by the actual reamer and work material. The smallest finished diameter must still leave stock.|
|side|active first setup|An indexed or later setup needs its own transformed evidence.|
|target and grouping|one supplied group in list order|Distinct recognized holes sharing the same callout and depths. No automatic targeting of an unrelated hole.|
|cutter|caller supplies both document tools|Check drill, pitch, flank, shank and reach. A missing tool is a hold.|
|strategy and order|flat pilot then internal thread mill|No synchronized tap assumed. No material removal inferred from a selection.|
|print.infeed|one thread height|Positive up to the native radial thread depth. Lower for more passes.|
|print.climb|true|Boolean. Controls helix travel, independent of the thread hand.|
|feed and spindle|document and machine settings|Use CamCraft's tool and operation controls and verify again after changes.|

The floor probe can consume one closed, explicitly dimensioned STEP import from the same thread. Any byte difference or a missing handoff triggers ordinary import. Only complete floor readings for exactly the same STEP bytes, pose and hole vector can be reused. Mouth recognition is always fresh. Opening a project drops both the saved model and the numerical readings. Both import routes require a single solid with explicit units and no sheet. A local reading does not test the stock or fixture below the hole.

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

## Independent checks

Seven metric and five inch examples check pitch, nominal diameter and both
minor limits without reading the table for their expected inputs. See
`src/axial/independent.rs`. The hand calculation uses the equilateral
triangle height for a 60-degree form. Subtract five eighths of the square
root of three times pitch from nominal diameter.

* [RoyMech, metric tolerances](https://www.roymech.co.uk/Useful_Tables/Screws/iso-metric-thread-tolerances/)
  gives the continuous grade calculation. Check the selected preferred
  grade widths separately, including the rounding step. The basic metric
  diameter is compared to the nearest micrometre.
* [C&W Manufacturing, internal threads](https://cw-mfg.com/resources/thread-engagement-calculator)
  gives the small and regular diameter formulas. Compute both limits before
  rounding each to the nearest thousandth of an inch for these sizes.

These are independent numerical checks on the selected rows. A modelled
minor and correct helix cannot establish class fit on a machined part.

The full-table regression also checks all nominal sizes and pitches. For
metric widths it compares discrete grades with the continuous estimate
(with the finer grade at 0.25 mm). For small Unified rows it checks the
finer inch precision and identifies four upper limits consistent with
intermediate rounding. These are regression checks, not gauge limits.

## Remaining stock in the last setup

`plan_reverse` reports `rest_xy_depth_mm` as [X, Y, positive height]
at the centres of up to 2048 remaining columns in the last setup.
`more_columns` flags truncation. The larger departure represents a
two-face column, with gouge taking priority. Native totals include both
faces. Do not infer face identity from a positive value alone or replace
the totals with a sum of displayed points. Compare with the transformed
solid and both sets of moves.
