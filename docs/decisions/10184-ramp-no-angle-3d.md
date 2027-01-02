## #10184 - 3D Pocket: entry Ramp with no ramp angle holds the default 3 deg

**What was decided.** The 3D ladder (each strategy of 3D Pocket and 3D
Adaptive, rest roughing after an earlier operation, offset shells, Multi-Axis
Rough) takes the law that 2D Pocket has since #5612 for an entry Ramp with no
ramp angle:

1. The one chord from where the tool stands is kept only where it is proved
   and no steeper than `links::DEFAULT_RAMP_ANGLE`. Never on a lifted shell:
   the pass start there can stand a stepdown under the level, and the last
   drop onto it went down at up to 27 deg, or straight.
2. Else the ramp zig-zags along the first cut at that angle, at the entry's
   ramp feed.
3. Else a helix stands in, named in the path note.
4. Else the operation is refused by name (`approach::NO_RAMP_NO_HELIX`).
   A straight dive stands in only down a column that is proved clear.

**A helix on a lifted shell must end at the pass start.** It lands on the tip
of a disc that is wider than the tool, so it can end up to one stepdown over
the pass start. The link or the first cut then took that drop at up to 89 deg.
`descent_ramp::last_drop` walks the link and the first tool diameter of the
first cut on a copy, and reads each feed into stock that is steeper than the
default ramp angle:

- A Ramp with no angle takes no such helix: the operation is refused by name.
- Each other entry keeps its motion, and a note gives the drop, the angle and
  the place. To refuse there too would stop jobs with an entry that the user
  chose, and those jobs are the same on `main`.

Two more dives of a shell or a rest level are named now, with no change of
motion: the hop over an earlier cut of a shell, for each entry, and the dive of
a rest level, for a Ramp with no angle.

**A tool that is not centre-cutting, on a shell.** Its Ramp with no angle is
refused where the one steep chord fed it down before (`chord_fed`). Such a tool
gets no new way onto a shell, because the steps between the rings of a shell
are steep too (#10235). Where a helix fed it down before, the helix stays.

What was refused before stays refused. The first form of this rule had a gap:
in some jobs the chord itself was refused before, and a helix stood in, so the
operation posted with a step of 24 to 51 deg between two rings. Two places
close it, both only for such a tool on a shell with this entry:

- `chord_refused` walks the last part of that chord down to the pass start on
  a copy, as it was posted then. Where that part was refused as a plunge, the
  operation is refused.
- `chord_from` takes a keep-down link to the place where that chord began, not
  to the helix. The chord and the helix are then asked from the same place as
  before.

Measured on 10,500 random shell jobs, `main` against the change: the jobs that
`main` refuses and the change posts go from 104 to 0. Most of the 104 were clean
to the judge: 2 had a steep feed and 24 a dive. The price: 22 jobs that `main`
posts are refused too. On `main` 21 of them have a steep feed or a dive, but the
first form posted 18 of the 22 cleanly.

The refusal names the way out: turn Offset shells off. When #10235 ends the
steep steps, this limit can go.

**Such a tool with no shell: no plunge that the old chord did not post.**
The 3 degree ramp also gets into levels where the steep chord was refused. In
some of those jobs a later pass start of the same path then plunged beside its
cleared core (#3885), up to 3.8 mm into stock, with a note only. So a path with
that plunge is planned once more with the old chord (`held_refusal`). Where
that run is refused, or posts with no such plunge, the operation is refused,
and the text names a centre-cutting tool as the way out. Where it posts with
one too, the path stands with its note, and #10393 asks for a limit for this
plunge.

- One job of the review: at one pass start the chord was blocked, and the
  helix that stood in ended in solid. The plunge of 2.37 mm is at another pass
  start of the same level. So the cause of the old refusal is the entry.
- The whole operation is asked, its own rest passes included, not one level:
  the refusal and the plunge can be at different places.
- The old chord is code that only asks. It never posts. It gave the same moves
  or the same refusal as `main` in 5,908 of 5,908 random jobs with no shell.
- Of 6,000 random jobs with stepped stock and tools that are not
  centre-cutting, the jobs that `main` refuses and the change posts go from 183
  (26 with that plunge) to 154 (0). In 5,024 mixed jobs they go from 20 (1) to
  19 (0). The judge's cells are 0.1 mm here: the plunge can take a ring at the
  rim that is narrower than 0.5 mm, and coarse cells do not see it.
- The price: 3 of the 30 jobs that are refused again are clean to the judge.
  They hold the note, but the plunge takes no stock that it can see.
- Posted by `main` with no plunge, and by the change with one: 4 of 7,500
  random jobs with stepped or open stock (1.8 to 3.2 mm), now 0. A repair does
  not make a new fault of the kind that it repairs. In one of the 4 `main` has
  a steep feed (7.8 deg) in its place; the first count left it out and said 3.
- The price of that: 6 jobs that `main` posts are refused. 5 of them plunge
  with the change, one by 0.63 mm that only cells of 0.1 mm show. 1 is clean to
  the judge, and `main` feeds down at 8.8 deg in it. All 6 post with no plunge
  and no steep feed with a centre-cutting tool.
- Open, on a shell: the rule does not ask there. In 17,024 other random and
  fixed jobs, 2 shell jobs post a named dive (5.0 and 3.2 mm) where `main`
  posts a feed of 42 and 59 deg into stock and no dive (#10393).
- Dropped: to refuse all jobs that `main` refuses. 173 jobs with a clean path
  would stop. Dropped: to refuse each such plunge. That changes the law of
  #3885 for jobs that `main` posts, which is #10393.

**The dialog.** The 3D dialogs show Helix radius for a Ramp with no angle: the
helix stands in there, and the refusal names that field.

**The way out in the refusal.** 2D Pocket's text says "or another entry". In
3D that leads to the dive that was refused, so the 3D text has its own way
out (`descent_ramp::refuse`): turn Offset shells off where they are on, else
the Waterline strategy or a smaller helix radius. Each keeps the Ramp with no
angle, so it holds 3 deg or is refused again. The text then says what the
other ways do and to look at the path first. It was followed to its end on
350 refused random jobs: each has a way out with no dive and no steep feed.

The same holds where a pass starts again inside a level (`reentry`). The two
ladders share the angle test (`links::gentle_ramp`) and the angle
(`Approach::ramp_angle_or_default`), so there is one law and not two.

Paths saved before this change read Stale one time (`stamp_10184`, only for
3D Pocket and Multi-Axis Rough with this entry). Else a saved project would
post the steep feed without a new generation.

**Why.** The chord went down at the angle that its length gave: 72 deg in the
report, at the cutting feed, with Verify silent. A blocked chord became a
straight dive into the stock with a note only.

**Consequence.** Some jobs that posted before are now refused by name: a pass
start in the stock where no ramp and no helix fits. The tests show five: a
rest rough in a thin corner, and offset shells over a slab, over a dome, over
the floor of a blind hole, and beside a protected pad. A lifted shell has no proof for a zig-zag ramp, so there the
helix or the refusal is the usual result. 2D Pocket refuses the same restarts.

**What was considered and dropped.**
- To keep the named dive for a centre-cutting tool: that is the plunge into
  solid that #5612 removed from 2D Pocket.
- To always zig-zag: it changes each gentle chord too.
- To use the level link's ramp angle for an entry that sets none: that number
  is for another motion, and it can be steep.
- To prove a zig-zag ramp onto a lifted shell: new motion, a wider change.
- To measure the shell's chord down to the pass start: it keeps a second
  rule for few jobs, and the link behind the chord can still dive (#10238).
- To lower the helix onto the pass start: a lower helix can cut into the part,
  because the wider disc is what proves its orbit clear of the model.
- To refuse each tool that is not centre-cutting on a shell: it stopped jobs
  that are cut cleanly.
- To refuse also where that chord was posted down to the pass start: in 3,000
  random jobs it stopped 14 that `main` cuts cleanly.
- To refuse where the tool's stated maximum ramp angle is under 3 deg: 2D
  Pocket does not do it either. Verify names such an entry (#5447).

**Not changed.** A ramp with its angle set. A level link with its own Ramp.
Rotary Offset, which states an angle for each level itself. The closing
levels of the operation's own rest passes, which dive whatever the entry is
(#8610), now with a note. A pass that starts again inside such a
level takes the 3 deg ramp where it fits, else that same dive, named. A deeper
one is refused. The first form of this change refused each such restart: that
stopped a rest rough of a stepped cube for a dive of at most 0.75 mm.

**Cost to change later.** Small: `machining3d::descent_ramp` holds the rule,
`descent::fallback_no_angle` the stand-ins, and `reentry` one refusal. A
change of the angle also changes 2D Pocket.
