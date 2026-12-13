## #6520 - the Waterjet Profile's Feeds tab shows the recipe's cut data

**Decided.** With "Use the nozzle's recipe" on, the Feeds tab of the
Waterjet Profile shows one read-only row, "Cuts at (recipe)": the feed,
the kerf, the pierce time and the abrasive delay that the toolpath and the
post use. When the recipe cannot be read (no workpiece material, no row
for the material and the sheet thickness), the tab shows the refusal of
generation word for word. The row comes from
`operation::waterjet_recipe::in_use`, which runs the same lookup as the
generation (`apply`), so the page never guesses. The stated numbers stay
editable and stored; they apply again when the option is off.

The line wraps in its column: the pane is narrow, and one long line hid
the kerf and both delays and moved the next group's controls out of view.

The sheet job report (`app::sheet_report`) reads the pierce delay through
the same reader. It counted the stated pierce time and abrasive delay for
each pierce, so its cycle time did not agree with a job that cuts at the
recipe. If the recipe cannot be read, the operation generates no path and
the row keeps the stated delay.

**Why.** The posted program was already correct (#3047). The wrong number
was on the screen: the Feeds tab showed the stated "Cut feed" (for example
250) while the job cut at the recipe's feed (for example 180).

**Considered and dropped.**
- *The setup sheet.* It has no feed column. Its cycle times come from the
  generated toolpath, so they already follow the recipe. Nothing to change.
- *The feed readers of `operation/kinds.rs` (`feed_of`, `plunge_of`).*
  They fill `Carried`, the numbers that a type change carries to the new
  kind. They take only the parameters, with no world, tool or stock
  material, and a type change leaves the recipe option behind. Carrying the
  stored feed is correct there. Changing them would need a world in
  `retype_params` and would write a recipe number into the stored
  parameters of the new kind.
- *Overwriting the stated fields with the recipe's numbers.* That would
  lose the user's numbers for the option off, which #3047 keeps.
- *An MCP reader.* Not added: the readout changes no state. An MCP client
  reads the cut feed from the generated toolpath.

**Cost to change later.** Small: one app reader and one UI row. A setup
sheet feed column, if one is added, can call the same reader.
