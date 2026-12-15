## #6366 - body-only pick message, pick highlight on cancel, replace and undo

**Decided.**
- A click that hits a body but no face, edge or point of it now says so on
  the status line at once. In face mode: "the click found only the body of
  '<name>', no face - click on a face of '<name>' to pick it". In edge or
  vertex mode: "... no <kind> - click exactly on the <kind>, or switch the
  pick to Faces" (`crates/ui/src/pick_words.rs`, `body_only`). The arm is
  `feature_click::named_or_body_only`. Only a degenerate facet has no name
  (`WeldedFace::sel`, `crates/app/src/pick/feature_graph.rs:79-81`), and a
  click ray does not hit a zero-area facet. Thus the test calls this arm
  directly.
- Undo and redo of a step, and the disarm of an armed start or exit point
  picker (its Cancel, a tab change, Apply, Generate, the close of the
  property editor), clear the viewport highlight (`State::clear_pick_highlight`
  in `crates/ui/src/state_geometry_pick.rs`). The next hover pass draws
  what is under the cursor.
- A replace (the double-click band, #5890) keeps the highlight of the new
  pick. It does not clear it: the click already lit the band.
- A cancel after a start-point click keeps that point in the draft. Apply or
  Generate commits it, as before. A cancel before any click changes nothing.
- `disarm` clears the highlight only when a picker was armed. It runs every
  frame off the pick tab, and it must keep the live pointer highlight then.
- The cancel of the other pickers (hole, plane, axis, WCS, locate,
  measure) is out of scope. A follow-up issue holds it.

**Why.** The issue asks that a body-only pick is shown at once with an
offer of face picking, and that cancel, replace and undo do not leave an
old highlight. Before, the hover kept the old pick until the pointer moved.

**Dropped.**
- A toast or a dialog for the body-only pick: the status line is where
  every other pick miss is shown.
- An automatic switch to the face pick: a mode change that the user did
  not ask for.
- A revert of the draft start point on cancel: the draft already has its
  own Apply and Clear.

**Cost to change.** Small. The text is in one function. The clear is one
method with three callers.
