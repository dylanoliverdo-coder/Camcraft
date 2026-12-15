## #6316 - Centroid CNC12 / Acorn mill and lathe posts (`centroid-mill.cps`, `centroid-lathe.cps`)

**What was decided:**
1. Added two clean-room posts, `assets/posts/centroid-mill.cps` (`Centroid CNC12 Mill`) and `assets/posts/centroid-lathe.cps` (`Centroid CNC12 Lathe`), sharing one program frame (`;` comments only, no `%`, no `O` word by default, refusal of `O9100`-`O9999`, optional `N` words, one M-function per line, explicit `G20`/`G21` in the first lines, `M05`/`M09`/`M30` on separate lines at program end).
2. Exposed `machine.spindleOrientation` (from `spindle.orientation`) and `machine.workOffsetMax` (from `controller.work_offset_max`) in `crates/post/src/post/machine_installation.rs` so the posts gate `G76` fine bore on explicit spindle orientation and extended work offsets (`G54 P1`-`G54 P12`, offsets 7-18) on an explicit machine option.
3. Implemented CNC12-specific safety and dialect rules:
   - Mill rapid Z order: every rapid that changes both Z and X/Y splits into two lines (Z up first; XY first before Z down).
   - Decimal point rule: every length word, cycle `Q`/`P`/`L`, and `F` word writes a decimal point.
   - Mill canned cycles: `G81`, `G82` (`P` seconds), `G73`, `G83` (`L` dwell in seconds when positive, omitted when zero), `G84`/`G74` (`Q` rigid-tap lead on every hole line), `G85`, `G89`, `G76` (`Q` shift magnitude), `G98`/`G99`, with `X`/`Y` on every hole line. Refuses `G86`/`G87`/`G88`.
   - Lathe motion and cycles: diameter `X`, radius-unit `I`, arcs over 180 degrees split into `<= 180` degree arcs by default (or refused when splitting is off or `useRadiusArcs` is on), tracked `G98`/`G99` feed mode so `G32` threading and `G84` tapping always run in `G99`, refusal of `G84` tapping under CSS (`G96`), `M29 P1` on its own line before left-hand `G84`, `G83`/`G84`/`G85`, and nose-comp state reset in preamble after `G40`.
4. Marked both posts as `drafted` in `site/content/guide/check-and-post/posting.md` and `machines.md`, noting that state changes to `supported` only after a user runs an air cut on a Centroid machine and files a machine support report.

**Why:**
- CNC12 assigns different meanings to `G90`, `G92`, `G94`, `G98`/`G99`, `G73`, `G74`, and `G76` on mill vs. lathe, so two separate scripts keep each word table simple and safe.
- Splitting rapid Z moves makes the posted path match CNC12's real dog-leg rapid motion so simulation and machine behavior agree.
- Gating `G76` and extended WCS on machine-file capabilities prevents posting codes that alarm or misbehave on controllers without those options.

**What was considered and dropped:**
- One combined script with a mill/lathe mode switch: dropped because overlapping G-codes would risk silent cross-mode errors.
- Lathe multi-pass canned turning/threading cycles (`G70`-`G76`, `G90`, `G92`, `G94`) in v1: deferred to a follow-up issue with its own goldens, per #6316; v1 posts profiles as plain moves and threading as `G32` passes.
- Parenthesis `( )` comments: dropped because CNC12 manuals verify `;` internal comments and `:` display comments, not `( )`.

**Cost to change later:**
- Low. Both scripts are self-contained under `assets/posts/`, registered in `posting_files.rs` and `posting.rs`, and pinned by dedicated golden, refusal, and dry-run suites.
