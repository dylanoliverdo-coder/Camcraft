## #6552 - The probe spindle-stop pin reads every mill post off its manifest

**What was decided.** The #574 pin
(`crates/post/tests/script_probe/probe_spindle_stop.rs`) no longer has a
hand list of seven mill posts. It reads `assets/posts/*.cps` and keeps
each script whose manifest declares the mill kind, by the rule that the
app uses for a script it cannot name (`posting_serves.rs`):

1. A stated `serves` decides: a mill post names `mill`.
2. Else `wireEdm = true` is a wire EDM post.
3. Else the `capabilities` mask decides: the turning bit is a lathe post,
   the milling bit a mill post. A script that states none of these fails
   the pin by name.

The Tormach plasma post is the one shipped post that states no kind and
whose `capabilities = 1` mask would read it as a mill post; the app
judges a shipped post by its registry name (`PLASMA_POSTS`). The pin
keeps it out of the mill list by name and kind, in a pinned list
(`KIND_BY_NAME`): the only way out of the mill list is a stated non-mill
kind there. An entry whose post later states `serves`, or names no
shipped post, fails the pin; a post that states no kind at all still
fails by name. The plasma post itself is not changed.

The derived list has 18 mill posts. Two refuse a touch-probe section and
are pinned by name with their refusal words: Heidenhain Klartext
("unsupported tool kind touch probe") and RichAuto ("invalid spindle
rpm"). The other 16 must write `M5` after the probe's tool change and
before the first axis move, and a second probe section that keeps the
tool must write `M5` before its first move. Before this change seven
posts failed: Mach3, Carvera, grblHAL, Sinumerik 810M and TinyG wrote no
`M5` after `T<n> M6`; Grbl and FluidNC wrote no `M5` at all.

The fix is the #6510 / #6525 order:

- Mach3, Carvera, grblHAL, Sinumerik 810M, TinyG: `M5` right after the
  tool-change block, before `G43` / `D<n>` / the `M0` pause and any
  move.
- grblHAL and TinyG, when the tool stays loaded (#3445, no `M6`): `M5`
  before the Z lift.
- Grbl and FluidNC write no tool-change word (a manual change is an `M0`
  pause, or a note before the start): `M5` right after the section's
  safe-start block, before the Z lift and before the operator loads the
  probe. The pin opens such a section at its work-offset block.

**Why.** #574 says that every mill post states a probe's spindle stopped
before its first move. The hand list missed doosan-dnm (#1035), LinuxCNC
(#6525) and the posts above. A list read off the manifests cannot miss a
new post. Mach3 M6 macros are written by the user and often do not stop
the spindle.

**Dropped.**
- Reading the kind from the registry (`post_serves` in the app crate):
  the pin is in the post crate, which does not depend on the app.
- Adding `serves = ["plasma"]` to the plasma post (the first draft of
  this PR). Posting output did not change, but `simview check` reads
  `serves` from the file and would then refuse that post on a mill
  machine, where today it passes that gate. That refusal is arguably
  right, but it is a behaviour change outside #6552; it belongs in its
  own issue.
- Holding every probing post to a stop in a probe section that has no
  `TOOL` record (a hand-written or saved stream; the app always writes
  one). Only the Sinumerik 810M's stop is pinned for it: the 810M keeps
  no loaded-tool memory, so any section with a `TOOL` record changes the
  tool again and stops after `T<n> M6`; its `else if (touchProbe)` runs
  exactly when a 0-rpm section arrives with no `TOOL` record. Mach3 writes no `M5` in such a section, and
  Fanuc, Doosan and Mazak write their `G91 G28 Z0` before the `M5`; each
  closes the section before it with an `M5`, so the spindle is already
  stopped.
- Fixing Mach4's refusal of a plain `G01` in a touch-probe section (its
  `probeSection` is set but its feed guard does not read it). It is not
  the stop law. The pin's probe section now only rapids; Mach4's `M5` is
  already in the correct place.

**Reach.** None of the seven posts defines `onProbeMove`, so the engine
refuses a probing move on them by name (`crates/post/src/post/engine.rs`).
The new `M5` therefore reaches only a 0-rpm touch-probe section with
only plain rapids and feeds, no probing move. It is a defensive,
stated stop: it does not make these posts able to probe.

**Cost.** One conditional `M5` block in each of seven preambles. A probe
program on these posts is one line longer. No shipped golden changed.
