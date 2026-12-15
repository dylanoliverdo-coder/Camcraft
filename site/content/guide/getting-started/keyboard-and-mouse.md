+++
title = "Keyboard and mouse"
description = "Every keyboard shortcut and pointer gesture, for Windows, Linux and macOS."
weight = 3
aliases = ["guide/keyboard-and-mouse/"]
+++

This page lists the keys and pointer gestures CamCraft binds today. Each row
was checked against the code. The keys use the platform's command key: Ctrl
on Windows and Linux, Cmd on macOS. Where a row says **Control**, the key is
the physical Control key on every platform, not Cmd. Anything not in a table
is in [Not bound yet](#not-bound-yet).

## File and Edit

| Action | Windows/Linux | macOS |
|---|---|---|
| New document | Ctrl+N | Cmd+N |
| Open a model | Ctrl+I | Cmd+I |
| Open a project | Ctrl+O | Cmd+O |
| Save | Ctrl+S | Cmd+S |
| Save As | Ctrl+Shift+S | Cmd+Shift+S |
| Post the program | Ctrl+P | Cmd+P |
| Quit | Ctrl+Q | Cmd+Q (the app menu's Quit does the same) |
| Undo | Ctrl+Z | Cmd+Z |
| Redo | Ctrl+Y or Ctrl+Shift+Y | Cmd+Y or Cmd+Shift+Y |
| Copy the selected operation | Ctrl+C | Cmd+C |
| Paste the copied operation | Ctrl+V | Cmd+V |
| Delete the selected item | Delete | Fn+Delete (the forward-delete key; not checked on hardware) |
| Commit a typed value (parameter and step-budget fields) | Enter | Enter (Return) |

New, open, save, post, quit, copy, paste and delete do nothing while a text
field has the keyboard, so a typed letter never opens a dialog. Undo and redo
work everywhere.

## Windows and prompts

Escape closes the top window of a stack: **Tips**, **Keyboard
shortcuts**, **Panel setups**, the **Set API key** entry and similar
windows. One press closes one window, never the one under it, and Escape
waits while a prompt is open. Closing the **Set API key** entry stores
nothing.

Enter never answers a prompt that asks for a decision. In **Unsaved
changes**, click **Save**, **Don't Save** or **Cancel**; in the overwrite
prompt, click **Save As**, **Overwrite** or **Cancel**. Escape and the
close button are **Cancel**.

## Operations

| Action | Windows/Linux | macOS |
|---|---|---|
| Generate the selected operation | Ctrl+G | Cmd+G |
| Simulate | Ctrl+M | Cmd+M |
| Search commands (outside a text field) | S | S |

## View

| Action | Windows/Linux | macOS |
|---|---|---|
| Frame the whole scene | F | F |
| Switch perspective and orthographic | P | P |
| Increase interface scale | Ctrl+Plus or Ctrl+Equals | Cmd+Plus or Cmd+Equals |
| Decrease interface scale | Ctrl+Minus | Cmd+Minus |
| Reset interface scale | Ctrl+0 | Cmd+0 |

## Viewport mouse

| Action | Windows/Linux | macOS |
|---|---|---|
| Orbit | Drag with the left button (past a 4 px travel), or drag with the middle button | Same. Middle-drag needs a middle button |
| Pan | Drag with the right button | Same |
| Zoom | Line or page mouse wheel, toward the cursor | Same |
| Pick (select a model, or a face, edge or vertex in those modes) | Left-click without dragging | Left-click without dragging |
| Snap to a standard view from the view compass | Left-click an axis tip (click it again for the opposite side) | Same |
| Frame all from the view compass | Left-click **Home** | Same |
| Orbit from the view compass | Drag on the compass | Same |

The Orbit, Pan and Zoom buttons latch a tool for a **physical mouse**. The
tool owns a mouse drag with any mouse button. Direct touch and precision
trackpad gestures do not use this latched mouse tool.

A plain click on empty space in model mode clears the selection. A
right-click in the viewport does not open a menu; it starts a pan, so a
right-click with no movement does nothing.

## Touchscreen and touchpad

On a touchscreen, a tap picks and a one-finger drag orbits, as the left
button does. Two fingers pan the view, and a pinch zooms about the centre
of the gesture. A touch gesture keeps the view until the last finger
lifts, so lifting one finger never starts an orbit or a pick by mistake.

On a Windows precision touchpad, a two-finger move pans the view, and a
pinch zooms toward the pointer. A mouse wheel still zooms, as before.

While a gesture is in progress, the hint line in the view shows the touch
or touchpad controls in place of the mouse ones ("Touch: tap pick · 1
finger orbit · 2 fingers pan · pinch zoom"). These moves change only the
view: they are not undo steps.

A latched mouse tool does not change these touch and touchpad actions. A
mouse wheel that arrives as line or page scroll
keeps the mouse Zoom action. Direct touch owns the input while fingers are
on the screen, so a synthesized scroll cannot add a second pan or zoom.

## Move and rotate in the viewport bar

With Move or Rotate handles active, hold **Shift** while dragging a
handle to snap to the bar's **Snap** step. The initial move step is
1 mm; the initial rotation step is 90 degrees. Change Snap to suit the
job. Move distances follow the document's displayed units; angles use
degrees.

For a typed value, choose X, Y or Z in the viewport bar, enter a signed
distance or angle, then press **Enter** or choose **Set**. With both
handle sets visible, choose **Move value** or **Rotate value** first.
The value is a relative move or turn, not an absolute coordinate. A valid
entry uses the same undoable command as a handle drag. Invalid or
non-finite input is refused without moving the part.

## Picking modifiers

Picks in the viewport add to the open operation's geometry in Face, Edge and
Vertex modes. A plain click replaces the picks.

| Action | Windows/Linux | macOS |
|---|---|---|
| Replace the picks with this one | Click | Click |
| Add a face, vertex or edge to the picks | Ctrl+click or Shift+click | Cmd+click or Shift+click |
| Add one edge, or remove it if it is already picked (Edge mode) | Ctrl+click | Cmd+click |
| Pick the whole face loop the edge lies on (Edge mode) | Shift+click | Shift+click |
| Pick one mesh segment instead of the whole chain (Edge mode, boundaries) | Alt+click | Option+click |
| Remove an edge from the picks | Ctrl+click on the picked edge | Cmd+click on the picked edge |

In a boundary, Ctrl (Cmd on macOS) toggles a pick, Shift closes the picks around their
face loop, and Alt takes one segment, the same keys as above. Ctrl- or Cmd-clicking
a face or vertex that is already picked is refused with a status note;
only edges toggle out.

On macOS the picking modifier is Cmd (the platform command key), so Control
stays free for its secondary-click meaning.

## Select faces or edges with a box

Open an operation and choose Face or Edge selection mode. Hold Ctrl or Shift
(Cmd or Shift on macOS) and drag with the left button to add features to its
geometry. This gesture is unavailable while another geometry picker is
active: while a Start/Exit point pick or any other picker is collecting, a
Ctrl or Shift drag does not draw a box and never replaces the operation's
machining geometry.

Drag to the right to select features wholly inside the box. Drag to the left
to select features inside or touching it. Hidden features are excluded unless
**Pick through** is on. The selection adds one undo step.

## Right-click menus

| Action | Windows/Linux | macOS |
|---|---|---|
| Operation in the browser: its menu (verbs and the retype list) | Right-click the row | Control-click or two-finger click |
| Model in the browser: use or stop using as a fixture | Right-click the row | Same |
| A setup's Operations row: Paste | Right-click the row | Same |
| A ribbon operation button: pin or unpin it | Right-click the button | Same |
| An error message line in a page or dialog: Copy message | Right-click the line | Same |

## Screen readers and field order

Each input on the operation pages has an accessible name for screen
readers: the label of its row. The fields of an operation page follow the
Tab and Enter field order. This includes the wire tab count and taper
angle, the sinker orbit vectors and turns, the EDM condition, the deburr
number of passes and the optimal load.

In a narrow Properties pane, for example at 1280 x 720, the **Set**
button of the STEP facet budget and the **Edit** button of the setup tool
list stay in reach.

## Not bound yet

These have no keyboard or mouse binding in the app today:

- A shortcut for the ribbon's Paths and Deviate, or for the Setup
  groups (Setups, Stock, Origin, Tools).
- Select all (Cmd+A or Ctrl+A) outside a text field.
- Pan with Ctrl, Shift or Alt drag, or with the middle button alone.
- Arrow keys to orbit or pan.
- Escape or Enter in the machine editor and the tool shape editor. Both
  hold a draft that you type, so no key applies it or drops it: use
  **Apply**, **Revert to mounted** or the close button.
- A middle-click without a drag (it does nothing).
