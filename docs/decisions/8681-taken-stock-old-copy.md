## #8681 - A taken-over stock starts from the block it takes over

**Decided.** A setup that takes the stock of the setup before it, when that
carry is refused, fails closed. It does not read the old copy. The refusal
is the named carry refusal. When the setup before it has no stock, the text
names that cause and the two ways out: set a stock there, or give this
setup its own stock.

**Also decided.** A taken-over box that stands turned off the machine axes
is the axis-square box that holds the turned block. `carried_origin_stock`
already returns that box. The NC check cuts it. It does not refuse the
program. A rapid in that box, including a corner the turned block does not
fill, is in stock. A bar that is not square to the axes stays refused by
`OBLIQUE_STOCK`. A mesh stays the mesh.

**Why.** The old copy is a block from before the source changed, so a
program can post through stock that is there now. The one `sim_frame` call
then refused a 30° turn of a box that the check on `main` cut as that
holding box, with no finding on the program the app posted. The refusal
told the user to set the stock again, and that left the source as
`FromPrevious`.

**Dropped.** Keep the oblique refusal and name "Its own stock" as the way
round. That changes the posted program in the 30° X case, and it needs the
maintainer to accept the lost check. Read the turned mesh of a box instead
of the holding box. The analytic grid does not cut an oblique box, and the
holding box is the safe side: it reports a rapid in a corner the block
does not fill.

**Cost to change later.** A reader that wants the turned solid, not the
box around it, replaces `holding_box` in `resolved_stock` and the pinning
test `old_copy_8681_oblique_box_is_the_holding_box`.
