# 5962 slice 4: the page frame on the kit

Issue #5962, slice 4 (the page frame: the status banner and the action bar).

## Chosen

- The status banner (`status_banner`, `status_banner_located`) draws with the
  kit. Ok, Warn and Error use the kit check line (a tick, "!" or "x" mark
  and the line). Quiet uses the kit dim status line. The caller gives the
  `Tone`, not an ink.
- The destructive verb of the action bar is the kit outlined danger button
  (`Button::DangerOutlined`). `BarInks` is deleted: no caller passes an ink
  any more.
- The details of a banner keep their click to open and close, and the
  located detail lines (#261) keep their click.

## Visible change

- The banner has no accent bar and no coloured text. The mark in front of the
  line shows the tone, and the kit sets its colour. The line text is in the
  kit ink. The mark has a different shape for each tone, so the tone does not
  depend on colour alone.
- The destructive button takes the kit danger colour, not the colour-vision
  danger ink of CamCraft.

## Dropped

- A local copy of the accent bar and the tone ink for the banner. The owner
  decision of 6 Dec 2026 says to conform to SolidCraft in all cases.
- The status band of the plan-B page (`op_page/band.rs`) stays for the next
  slice: it has a state glyph, a busy word, a scrolling sub line and a link
  to the Issues card, which the kit has no part for.
