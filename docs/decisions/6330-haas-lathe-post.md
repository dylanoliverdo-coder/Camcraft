## #6330 - Haas lathe post (classic and NGC)

**What was decided.** Add `assets/posts/haas-lathe.cps`, registered as
`Haas Lathe` in `BUILTINS` and `LATHE_POSTS`, built as a Haas dialect layer
over CamCraft's Fanuc lathe conventions (`fanuc-lathe.cps`). One script
serves both the classic control (`control: "classic"`) and the Next
Generation Control (`control: "ngc"`), resolving from `machine.haasControl`
when `control` is `"machine"` (defaulting to NGC when unstated). Both
variants are marked `drafted` in the posting guide until a user with the
machine reports an air cut through the Machine support report form.

Key dialect choices:
- **Program frame and safe start:** `%` fences, `O` with 5 digits by default
  (4 digits optional for older classic controls), program name comment
  directly after the `O` line, and `M30`. Each section writes a safe start
  line (`G00 G18 G20/G21 G40 G80 G99`, plus `G172` on NGC).
- **Decimal points and integer words:** every length, feed, arc `I`/`K`,
  cycle `R`/`Q`/`K` and dwell `P` (in seconds) carries a decimal point so
  Settings 162 and 77 cannot alter the value. `G76 A` (0-120), `G76 P`
  (`P1`-`P4`), and thread start angle `Q` (0-360000) remain integer-only.
- **Arcs:** always `I`/`K` centre increments (never `R`), fitted to the
  output resolution (`0.001 mm` / `0.0001 in`) via `arcCentreFit`. Full-
  circle meridian arcs are refused on `classic` and split into two
  180-degree arcs on `ngc`.
- **Spindle, coolant and single-M discipline:** `G50 S` stands alone in its
  block before `G96`; `G97` is restored at section end after `G96`. Every
  block has at most one M code, and `M89` cancels `M88` before any turret
  index. Through-tool coolant is refused.
- **Cycles and threading:** on-axis `G81`, `G82` (decimal `P` seconds),
  `G83 Q` (with `R` on both variants), `G84` (requires `rigidTapping`),
  `G85`/`G89`, optional `G74` centre-line peck (`X0.`, `K`, no `I`/`D`),
  `G32` passes (default), and Haas one-block `G76` (`K`, `D`, `A`, `P1`-`P4`,
  `F`, optional `Q`, preceded by `M23`/`M24`).
- **Refusals:** live tooling, C-axis, Y-axis, secondary spindle, left-hand
  tapping, YASNAC Setting 33, unstated/mismatched Setting 9, NGC radius
  Setting 285 without `G172`, work offsets > 105 (or > 6 on classic without
  software v5.02+), turret station above capacity, offset > 50, G02/G03 on
  nose-comp engage/cancel, nose-comp departure shorter than twice the nose
  radius, threading in `G96` or above 300 in/min, zero/negative peck, G70-G73
  in DNC mode, and blocks exceeding `maxBlockLength`.

**Why.** Haas lathe G-code follows Fanuc lathe system A (`X`/`Z` absolute,
`G18`, `G96`/`G97`/`G50`, `G98`/`G99`, `Txxyy`) with specific Haas safety
rules (one M code per block, `G04 P` seconds vs milliseconds, integer `G76
A`/`P`/`Q`, `M89` before turret index, and classic vs NGC differences).
Keeping all unconfirmed or out-of-scope features behind explicit refusals
prevents silent misinterpretation on a real control.

**What was considered and dropped.**
- Extending `haas.cps` (mill post) for lathe work: dropped because the mill
  post has no diameter `X`, `G98`/`G99` feed modes, turning cycles, or
  `Txxyy` tool/offset words.
- Emitting `G70`-`G73` stock removal cycles in v1: dropped per issue #6330;
  CamCraft emits explicit `G00`/`G01`/`G02`/`G03` passes and refuses
  `G70`-`G73` (including DNC mode).

**Cost to change later.** Low. Adding `G70`-`G73` behind an option, live
tooling, or dedicated Haas lathe `.mch` files is additive in
`haas-lathe.cps` and `assets/machines/`.
