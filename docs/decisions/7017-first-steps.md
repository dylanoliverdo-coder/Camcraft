## #7017 - one first-steps list for the Browser and Properties

**Decided.** `egui_app::first_steps` holds the one list of first setup
steps: Machine, Stock, Origin (WCS), Tools. The Browser footer and the
Properties empty page both draw this list. Stock, Origin and Tools name
their Setup ribbon button. The Machine step says "choose the machine for
the setup" and names no control.

**Why.** The two guides had separate text and differed. The Setup ribbon
has no Machine button. #6570 moves machine selection out of Properties
into its own window, so the guide must not point at a Properties page and
Properties gets no machine button. The steps are constant strings that are
built once, so a still frame builds no new text.

**Dropped.** A `Choose machine` button on the Properties page (owner
direction: #6570). Buttons for Stock, Origin and Tools: the ribbon has
them. A closing "then the operations" line in the Browser: at 1280x720 it
was cut off. The reasons why a step is not done stay in the Issues card.

**Cost to change.** One const array in `first_steps.rs`.
