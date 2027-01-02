+++
title = "Workholding and fixtures"
description = "Vises, plates, accessories, chucks and imported fixtures, and what the checks do with them."
weight = 2
aliases = ["guide/workholding/"]
+++

A fixture is steel the machine must not hit. CamCraft keeps it in the
collision checks: the post gate reads the fixtures live, so a tool or
holder that would strike a vise jaw or a clamp is refused by name before
anything posts. Modelling the workholding is how a verify becomes worth
trusting. A fixture is never machined; an operation whose source is a
fixture is refused.

Everything below is added in the {{ <icon name="tree-fixture" /> }} **Workholding** group of the setup's page
(each setup holds its own), and every placement or edit is one undo step.
Each action also has an MCP tool, named under each kind.

## Built-in vises

**Add built-in vise…** opens a dialog with a size (jaw width) list and a
**5-axis self-centering** list. A standard vise has a fixed jaw and a moving
jaw; a self-centering vise closes both jaws on its centre, so the stock sits
centred. **Place** puts it on the machine, fitted to the setup's stock: the
dialog shows where the vise lands and how far the jaws open before you
place, or says that the setup has no stock yet (it offers **Open the Stock
page**). With **Fit to the stock** ticked, **Turn about Z (yaw)** accepts
quarter turns (`0`, `90`, `180` or `270` degrees) so the jaws clamp across Y
or X. When the stock is too wide for the vise as it lies, the dialog says how
wide it is each way. If the vise holds it turned, **Turn the part 90° and
place** turns the part with its stock and places the vise, in one undo step.
If not, the dialog names the smallest listed vise that holds it.

Each vise has these rows:

- **Jaw opening:** the number lands when you leave the field. **Open to stock**
  shows when the stock asks for another opening, and moves the jaw against it.
- **Part turned:** how the part lies. **Stock** opens the group where you turn it.
- **Grips ... of stock**, the line above the buttons: how much of the height of
  the stock the jaws hold. A small number is normal for jaws with a step or with
  stamped teeth. With more than one vise, each line starts with the name of its vise.
- **Above the jaws:** how far the top of the stock stands over the jaws. Type a
  height to raise the stock: CamCraft puts parallels of the right height under
  it and moves the vise down. The stock, the work zero and the operations stay
  where they are. Another height changes the same parallels. The height that the
  vise floor gives takes them out. A vise with a grip step takes no parallels.
  CamCraft changes only the parallels that it made for this vise. If other steel
  stands in the vise, also parallels that you placed or moved yourself, it names
  it: take it out first. The same goes for parallels that are the stock of a setup. When the vise would end below
  the machine table, the page says so: raise the stock first.
- **How the vise holds the stock** ("automatic" in the jaw opening, "on the floor",
  "On parallels of ...", the line of the grip) shows for a box stock in a vise that
  CamCraft placed, while no check has a remark, the jaws meet flat faces, and nothing
  stands in a jaw or in the bed of the vise. In each other case, as in a second setup that takes over
  the cut stock, the page says **The hold is not judged** with the reason: look
  at the vise yourself.

Nothing can stand lower than the floor of a vise. When a block, parallels, a step
block, a soft jaw or a fixture from a file is drawn in the bed of a vise, the post
is refused, and the text names the piece and says how deep it is. Lift the piece
until it stands on the floor. CamCraft reads the shape that you see. When you import
another shape over a block or over parallels, CamCraft reads the old sizes too: if
the old sizes are in the bed or in a jaw, the post stays refused until you move the
piece, or make it by its sizes. If you imported a shape over the vise itself,
CamCraft does not know where its real floor is. It compares the two shapes, and
where it cannot tell, it says that nothing was checked. Compare those with the machine.

The {{ <icon name="tree-stock" /> }} **Stock** group turns the part: **Part turned** in quarter turns, and
**Turn over** about X or Y for the second side. You can turn it before you add
a vise. A vise that holds the stock closes on it again, with its parallels, in
the same undo step. When the vise cannot hold the turned stock, the turn is
refused and nothing moves. The same goes for a turn that would put an edge of a
block at the jaws: a block turns by 90 degrees, a round stock by any angle. A jaw opening that you typed is not changed by a turn:
if it is not the width of the stock, the turn is refused. The status line and the
row of the vise show the old and the new values. Other fixtures stay; the status
line names them.

A vise that CamCraft fitted to the stock goes with it: when you change the stock
on the setup page, the vise closes on the new one, with its parallels, in the
same undo step. A vise that you placed or moved by position stays where it is.
So does one with a jaw opening that you typed, and one that cannot hold the new
stock.

When a fixture does not stand at the stock, the reason stands in **Workholding**
and in **Issues**. **Put the part in the vise** moves the vise to the stock and
closes its jaws. See
[When the stock changes](#when-the-stock-changes).

MCP: `add_builtin_vise` (with optional `turn_deg` and `turn_part` when
`fit_to_stock` is true), `set_vise` (with `above` for the parallels),
`turn_part` with `in_vise`.

## Accessories

**Add accessory…** adds parallels, a 1-2-3 block, a step block, a strap
clamp or a soft jaw, each generated from a few dimensions you can edit
later. MCP: `add_accessory`, `set_accessory`.

A soft jaw can start from one of nine stock presets: 4 in jaws of 4 x 2 x 1
and 4 x 1.5 x 1, a 5 in jaw of 5.2 x 2 x 1, 6 in jaws of 6 x 2 x 0.75,
6 x 2 x 1, 6 x 2 x 1.5 and 6 x 2.5 x 1, and 8 in jaws of 8 x 3 x 1 and
8 x 3 x 1.5 (length x height x thickness, in inches). The list is a
convenience, not a vendor catalog. A jaw also records its bolt centres, its
screw (plain text of at most 40 characters) and its material, `aluminum` or
`steel`. The bolt centres must be positive and smaller than the jaw width.
Nothing reads the material yet. MCP `add_accessory` takes `preset`;
`add_accessory` and `set_accessory` take `bolt_centres`, `screw` and
`material`. Older projects load unchanged.

![Built-in six inch vise holding stock on parallels with face and contour toolpaths clearing the jaws](../../../images/guide/workholding-vise-toolpath.png)

The same dialog adds a lathe chuck: a 3-jaw chuck, a 4-jaw chuck or a
collet chuck. With **Fit to the stock** ticked, the chuck closes on the
setup's round stock, its face at the stock's underside; the box opens
ticked when the stock is round. A jaw chuck has two more choices:

- **Grip**: **Outside** (the jaws close on the work) or **Inside (in a
  bore)** (the jaws open into the work's bore; the grip diameter is that
  bore and the jaws run inward from it). An inside grip is placed by
  position, because the stock does not state its bore.
- **Step height** and **Step depth**: stepped jaws. The work sits on the
  step, so a fitted chuck's face stands the step height under the stock.
  Leave both at 0 for plain jaws.

## Fixture plates and mod vises

**Add fixture plate…** adds a grid (tooling) plate: size, hole pitch, first
hole offset and thread. Locations on the grid are named like a spreadsheet
cell. A plate row offers **Add mod vise pair…**: a fixed jaw block and an
adjustable one bolted to chosen grid holes, with **Place pair**. **Edit jaw
block…** has **Set figures** and **Re-fit to stock**. An imported plate can
have its grid detected. Built-in plates are drawn solid (holes filled),
which is the safe side for the checks. MCP: `add_fixture_plate`,
`set_fixture_plate`, `add_mod_vise_pair`, `place_on_plate`,
`detect_plate_grid`, `get_plate_grid`.

## Imported fixtures and the library

**Import fixture…** reads a mesh or STEP file as a fixture. The steps for a
vendor model (units check, orientation, placement) are in the
[vendor fixtures page](https://github.com/NeoTech/Camcraft/blob/main/docs/user-guide/vendor-fixtures.md).
**Save fixture to library…** keeps a fixture (it asks before it replaces
a same-named entry) and **Insert from library…** places a saved one in
another setup or document. MCP: `add_fixture`.

The library windows show the library file at the top and keep their
buttons in a fixed footer. **Save fixture to library** has a check box for
each fixture of the setup, a **Placed by** choice (**Model origin** or
**Bottom centre**) and an optional **Note**. **Insert from library** lists
the saved fixtures with their facet count and note, and takes the datum
(X, Y, Z and three turns) where the fixture goes in the setup. The
**Replace in the library** and **Delete from the library** questions open
over the window: a delete edits the library file and cannot be undone.
Enter answers neither question; click **Replace** or **Delete**, and
Cancel or Escape keeps the window and drops only the question.

Place a fixture on its row with **Place…** (X, Y, Z and yaw) or
**Locate part…**, which mates a part face or vertex to a fixture face or
vertex (one to three mates, such as a floor, a jaw and a stop). A
placement that puts the part, or the stock, inside the fixture gives a
warning that names both and a point near the overlap. It is a warning, not
a refusal, because a vise is often drawn closed on a nominal part.

## Turning workholding

A chuck is a built-in accessory (above) or an imported or library fixture. Leave **Fixed (does not turn
with the part)** off for a chuck, which turns with the part. Tick it for a
tailstock or a table, which stands still while a rotary turns the part and
is checked in the machine frame.

A lathe or mill-turn (live tooling) setup also has **Workholding max rpm** in that
group (**Apply rpm** / **Clear rpm**), the chuck's or collet's rated
maximum. It is held to this way:

- Constant surface speed (G96) is clamped to the lowest of the machine's,
  the tool's and the workholding's maximum.
- A constant-rpm (G97) operation over it is refused at the post, never
  capped quietly: the cut was planned at that rpm, so the fix is yours.
- Turning the work on the C axis (live tooling) is judged by the machine's
  C rate against the limit.

MCP: `set_workholding_max_rpm`.

A lathe holder body is also judged against the setup's workholding: chuck
jaws, which turn with the part, and steel that stands still, such as a
tailstock or a steady rest. When a 4th axis that turns the work about X
indexes, the post checks that the turning work clears the face the rotary
is bolted to and the fixed fixtures along it. A strike refuses the post by
name, and standing steel that the swing check cannot read is named as not
judged.

## Router and plasma

CamCraft has no vacuum table or slat model. For a flat sheet on a router,
[Sheet job](@/guide/check-and-post/machines.md) states the sheet, where Z
zero is (the sheet top or the spoilboard), the through-cut allowance into
the spoilboard and the clamp clearance. Fixtures are
steel to avoid, so a screw or a clamp can be modelled as an imported or
accessory fixture, and nothing holds the sheet for you.

## When the stock changes

A vise that CamCraft put on the stock goes with a stock that you change on the
setup page, with the parallels that CamCraft put in it. The jaws then stand in
another place, so read the status line, and look at the vise before you post.
When you move or turn that vise, type its jaw opening, import another shape for
it or place its parallels, it is your placement, also when you type the old
number again: it stays, until you undo that or press **Put the part in the
vise**. When you import another shape over a vise or over parallels, the page
shows its place only, and no step moves it: place it by hand. Each other fixture is fitted to the stock one time, and does not move when you
change the size or the place of the stock later. If a vise, parallels, a plate, a
block or a chuck then stands off the stock or in it, the Issues card says which
one and by how much, and the post is held. Press **Put the part in the vise**
(for other fixtures **Seat on the stock**), or **Part hangs here** if nothing
carries the part and the jaws hold it. When the stock moved right out of the only vise or off the only block, the row gives the
distance: fit the fixture to the stock again, or move it there. A chuck that
cannot close on the new stock, as on a rectangular block, holds the post too:
use a chuck or a stock that fits, or show the real jaws with an imported fixture. The seat
of an imported or drawn fixture is not checked here: check it yourself.

## Fixtures that stand on each other

On the machine a block or a vise stands on what is under it. When the model
shows a gap between a fixture under the part and the fixture below it, the
lower one is higher on the machine than in the model, and a cut could reach
it. The post is then held: "is modelled 2.000 mm over fixture ... and stands
on nothing". **Issues** shows the same line. Correct the heights with
**Place…**. If the gap is there on the machine too, press **Gap is right**.
That answer is for this distance only: another gap asks again. When a mesh has
too many faces to read, the message names each fixture that was not judged:
compare those heights with the machine before you confirm. The lowest
fixture stands on the table and needs no answer. A pin, a bolt or a nut that
only hangs in the plate carries nothing: the message then says that the
fixture "rests only on" it, "which is not shown to stand". Only a flat, level
contact counts. A round bar, a V-block or a wedge "touches ... on a line or a
slope only" or shows a distance, also when its height is right: compare it with
the machine and press **Gap is right**. A clamp with air
under it is not judged. MCP: `confirm_fixture_gap`.

## Second setups

**New setup with this stock and work zero**, in the setup's menu, copies the
stock and work offset; re-place the copy to describe the re-clamp. A setup whose
stock source is what the earlier setup left reads its fixtures against that
carried body. A vise jaw or clamp sitting inside material the earlier setup
left standing is refused: the setup's fixture "stands inside the stock
carried from" the earlier setup, so move the fixture or re-check the hold.

**Fit to the stock**, **Open to stock** and the parallels, chuck and mod vise
fits use that carried body too. When the first setup faced the top and the
second one turns the part over, the vise stands under the faced side and the
jaws close on what stands between them. If an operation of the earlier setup
is out of date, the fit is refused by name: generate it first, or place the
vise by position.

A built-in vise in such a setup must stand at that stock. The part must lie
on the vise floor, or on parallels that stand on the floor, and both jaws must
touch it. If not, the Issues card says what is wrong and by how much, the
Fixture check does not pass, and the post is held. There are two answers:

- **Put the part in the vise** moves the vise with its parallels and closes the
  jaws, in one undo step. Nothing moves before you press it.
- **Part hangs here** says that nothing carries the part and the jaws hold it
  at this height, for example because you took the parallels out. It covers the
  height only. When the stock, the jaws, the parallels or the vise change,
  CamCraft asks again.

A part that lies on a plate, a block or parallels without a vise must touch
one of them. A clamp or a stop on the plate does not change that. The nest
floor of a soft jaw counts too. When you put blocks or parallels up to a face that
the earlier setup milled, an operation of this setup on the stock asks for a review:
check its places and confirm it one time. CamCraft does not check yet what the fixtures
stand on: when a vise or a block stands over a plate with a gap, the post tells
you to check those heights.

When the earlier setup cut the part free from its frame, only the piece with
the part is held. The frame is still in the stock of the setup: give the setup
its own stock to clamp where the frame stood. The seat of an imported vise is
not checked, and the post says so. Compare the model with the machine and press
**I checked the seat**: the line goes until the stock, a part or a fixture
changes. A round bar that lies and was cut in an earlier setup has the same
answer, because its round sides are known to about half a millimetre only. What
is further off is held with its distance. MCP: `seat_fixture`.

Soft jaws for op 2 are an accessory in the second setup. See
[Setups](@/guide/set-up/setups.md).

## Common refusals

| You did | You see | Fix |
|---|---|---|
| A tool or holder reaches a fixture | the gate's problem line `<operation>: <hit>` naming the move and the struck steel | move the fixture, or change the toolpath or tool |
| A fixture cannot be judged (an open mesh) | the fixture is judged by its bounding box, which errs toward a hit | repair the mesh, or accept the box |
| Placed a fixture inside the part or stock | warning: the part "would sit inside the fixture", or the stock "would sink into the fixture" | re-place it or re-mate |
| Posted with a fixture drawn in the part or in the uncut stock | fixture "is drawn inside" the part or the stock, with a point | put the fixture where it stands on the machine, or correct its size, the model or the stock |
| Fixture of a later setup drawn in stock that an earlier setup can have cut | "not checked for steel inside the work", with the fixture and the stock | make sure that the fixture stands where the stock is cut away |
| Chuck jaw inside a carried setup's stock | fixture "stands inside the stock carried from" the earlier setup | move the fixture |
| A fixture is modelled over a gap | fixture "is modelled N mm over fixture ... and stands on nothing" | correct the heights, or press **Gap is right** in Issues |
| Vise fitted before the earlier setup faced its seat side | "the stock that 'NAME' leaves starts N mm over its floor" | **Put the part in the vise** on its row in Issues |
| Changed the stock after you fitted the vise | "the stock starts N mm over the parallels", or "a jaw stands N mm off the stock" | **Put the part in the vise** on its row in Issues |
| Fit in a setup whose earlier operations are out of date | the stock that the earlier setup leaves "is not known" | generate that operation, then fit again |
| G97 over the chuck's rating | "turns the work at N rpm (G97), over setup 'NAME''s workholding maximum of M rpm" | lower the tool's rpm, or state the chuck's real rating |
| C-axis turning over the rating, or no C rate stated | "turns the work on the C axis ... over setup 'NAME''s workholding maximum", or "the machine states no C rate" | state the chuck's real rating or the machine's C rate |
| Edited the opening of an imported fixture | "is not a built-in vise (an imported fixture has a fixed shape)" | model the opening you will use, or use a built-in vise |
| A limit under 1 rpm or past the cap | "a workholding maximum must be at least 1 rpm" | type a real rating |

## Left out

Soft-jaw cutting and tailstock centres have no model of their own in
CamCraft. A stick-out shorter than a vise's depth shows up only as the
holder or tool striking the jaw, not as a message of its own.
