## #6663 - FluidNC post: a "Tool change" option that writes T M6

**Decided.** `assets/posts/fluidnc.cps` declares one enum option,
`toolChange`, with two choices:

- `m0` ("M0 stop", the default): the output does not change. The first
  tool is named before the start, and each later tool change is a lift, a
  `LOAD T<n> - SET Z ZERO` note and `M0`.
- `m6` ("T M6"): each tool change, the first tool included, is the tool
  note, the lift, then `T<n> M6`. No `M0` and no "set Z zero" note.

**Why.** FluidNC's `M6` acts on a manual ATC (`atc_manual:`), a tool
changer, a spindle `m6_macro:`, and on several spindles chosen by
tool number (`tool_num`). Sources: wiki.fluidnc.com "Supported G-Codes"
(M6 Tool Change, T Tool Number), "A Manual ATC Feature", and the spindle
configuration page. The post cannot see the machine's YAML, so the user
chooses. A plain router without any of these keeps the M0 stop. That is
the default, so no existing program changes.

- The lift stays before `M6`: the manual ATC page tells the user to
  retract from the material before `M6`.
- The first tool gets `M6` too: on a manual ATC, `M6 T<n>` from T0 moves
  to the change position for the first tool. On a multi-spindle machine
  it selects the spindle before the first cut.
- No new Z zero is asked for: the manual ATC sets the tool length offset
  with its tool setter.
- The #3445 rule stays: a tool that is still loaded gets no second `M6`.
  After an operation's M0/M1 stop, the post writes `T<n> M6` again for
  the same tool. FluidNC's manual ATC does nothing for `M6` to the
  current tool, so this is safe.
- Word order is `T<n> M6`, as the grblHAL post writes it. FluidNC reads
  the T word anywhere on the line or before it.
- With `m6`, a `TOOL 0` is refused by name (a counted warning) and no
  `T0 M6` is written. The manual ATC page says that `T0` unloads the
  tool and clears the length offset, so it is not a cutting tool. The
  `m0` choice writes no T word, so it keeps its behaviour. (Found in
  the second review of the PR.)

**Dropped.** `G43.1` from the post (FluidNC has no tool table; the ATC
sets the offset). `M61 Q<n>` at the start (the user sets the first tool
by hand, per the manual ATC workflow). A third choice for an `M6` with a
stop after it: no FluidNC page asks for it.

**Cost to change later.** One option in one post, pinned by five tests in
`crates/post/tests/script_goldens/script_fluidnc.rs`. The default goldens
do not depend on it.
