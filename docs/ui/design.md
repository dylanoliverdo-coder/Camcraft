<!-- Purpose: the decided look of the CamCraft window, in words (#8719, #4245); our own design notes and the UI owners' recorded decisions, no vendor material. -->

# The UI design

This file says how the window looks. `docs/ui/structure.md` says which surface
shows what. A UI owner decides a change of this file (`docs/process/merge.md`,
**UI owners see the look**). A change of the look changes this file in the same
pull request.

## An operation page

The design is the card layout of 24 December 2026 (#8719), as #9627 has it. The
maintainer chose it on 28 December 2026 (#4245). #5502 and #7530 give the order
of the groups. The row layout of #9320 (26 December) is not the design. Until
all groups on `main` have the card layout, judge a pull request by this text
and not by the pages of `main`.

- **One page form.** The page is one scrolling column between a fixed top
  (the header with the more-menu, the status band) and a fixed bottom (Close,
  Apply, Generate). A kind that has this form does not go back to tabs.
- **Fold groups in program order.** A group has a title in sentence case and
  one line of facts at the right, which stays while the group is open. The
  facts of the Tool group are the tool number, the name, the speed, the feed
  and the coolant: "T2 EM-1000-4FL · S 5889 · F 1413 · Flood".
- **Two columns, the same on the whole page.** The label is at the left, and
  each field starts at the same place and fills the column. A label and a
  value are never cut off. A label is short, and it has no unit.
- **The unit is in the field.** A value that belongs to it stands dim at the
  right end of the same field: "5889 rpm · Vc 185", "25.000 mm · Z +65.000".
- **A height has two rows:** "From" and "Offset".
- **One field for one value.** The field shows the value that the program
  gets. A second field for the same value is a fault.
- **An automatic value is in the field, and the user can type over it.** A
  typed value has a mark. "Back to automatic" is in the menu of the field.
- **The material is set on the stock only.** An operation shows it and has no
  field for it.
- **A new value goes into the group where it belongs.** Rows that most jobs
  leave alone go under "Advanced".
- **Warnings and refusals.** The status band shows the state word, with a way
  to Issues. The reason is in the Issues card. A row has at most a short mark.
  There is one exception: a tool without values for the material of the stock.
  That line is under the feed, with its button, because the user answers it
  there.
- **Spacing.** Compact is the standard. "Comfortable rows" is a switch of the
  user.
- **A number field shows that it can be dragged:** an up-down pointer, a small
  mark at its right end, and a label with the step during the drag.

The group Heights of a 2D Contour, open:

```text
v Heights     Clearance 47.000 · Top 20.000 · Bottom 17.500
  v Clearance
  From        [ Top of stock                  v ]
  Offset      [ 25.000 mm             Z +47.000 ]
  v Top
  From        [ Top of model                  v ]
  Offset      [ 0.000 mm              Z +20.000 ]
  v Bottom
  From        [ Bottom of model               v ]
  Offset      [ 22.500 mm             Z +17.500 ]
  v Levels
  Stepdown    [ 10.000 mm                       ]
  Floor stock [ 0.000 mm                        ]
  > Advanced
```

## The ribbon

A ribbon button is an action. What opens a place (a page, a list) or changes
the window (a card, the layout, the look) stands in the Browser, the View menu,
the bottom bar of the view or Settings, not in the ribbon (the UI owner, 29
December 2026; #9758). The
libraries (tools, machines, post processors, fixtures, cut recipes)
open from the Library menu of the bar (#9761). The Setup button makes the next
setup and opens its page (#7698), and the machine type button changes the
machine of the setup (#9760): both act on the job.

## The bottom bar of the view

What changes the 3D view stands in the bottom bar of the view: as a button, or
as a row of its Display menu. That is what the view shows (all toolpaths, the grid,
the axes, the machine, its envelope), how it shows it (the display mode, the
projection), from where (the standard views, orbit, pan, zoom, fit, look at),
and Measure. The View menu of the top bar has the window: its cards, the ribbon
and the panel setups. No other card or menu has such a switch. Two things are
not switches of the view: the eye of one object stands with that object in the
Browser, and a lasting preference (colours, line width, origin names) stands in
Settings (the UI owner, 30 December 2026: "Anything that affects the viewport
goes into the bottom bar"; #9962).

## The other surfaces

The Setup page, the Browser and the ribbon have no text here yet. For them, the
pictures of #8719 are the design. A UI owner adds the text.
