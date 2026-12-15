# 6567 Klartext thread milling and probing

- Chosen: the Klartext post accepts the `thread mill` tool kind. The IR has no
  thread-mill cycle: a thread-milled hole is a helix, which the post already
  writes as `CC` + `CP IPA IZ DR` (#4095).
- Chosen: `touch probe` stays refused by name, now with a message that says the
  post writes no TCH PROBE cycles. The probe cycle numbers and parameters need
  the control's manual and a read-back reader, which are not in this tree.
- Dropped: writing TCH PROBE 41x cycles from memory (clean-room and safety floor).
- Left: probing cycles; the #6565 sweep pins (REFUSED table, thread mill drop)
  are on PR #6565 and must be updated after it merges.
