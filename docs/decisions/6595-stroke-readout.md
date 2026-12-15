## #6595 - An axis stroke reads as its stroke

**Decided.**
- One wording (`AxisLimits::readout`) shows an axis as "stroke N mm". The `-L..L` band is shown only as an explained detail.
- The readout follows the check. A stroke is shown only for a linear axis named X, Y or Z, the axes that `check_span` judges. `check_span` reads `stroke` itself and is not changed.
- The library sheet keeps the old "travel lo .. hi" wording for an inch file, because it shows the file's own unit and the wording names mm.
- The machine editor keeps the editable travel min and max fields. They are the file form. The stroke is shown beside them.

**Why.** The travel check must not change (issue Safety). A readout that follows the check cannot show a limit that nothing enforces.

**Dropped.**
- Refusing a rotary stroke on the project and MCP paths. That would change what loads.
- Showing the stroke of U, V and W. No check judges them.

**Cost to change.** Small: one function and two call sites. The grammar, the derived window and the machine-frame range are later slices of #6595.
