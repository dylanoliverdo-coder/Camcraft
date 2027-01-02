## #8881 - A posted 3D Pocket ring arc that the verifier convicts posts as lines

**Decided:** The ring levels of the 3-D rough (Offset rings, Waterline) fit their arcs and read the crossing law as before. After that, `verify` itself reads the arcs that are left and that can cut past the finish surface (`machining3d::ring_arc_hold`). It reads them with the level's own model, footprint, height and radial leave, and with the tool's true tip. An arc that it convicts of a cut past the finish surface or the footprint posts as the lines of its own vertices. Then the crossing law reads the level again, because those lines are new to it. The fit and `verify` do not change.

- The cause on the issue's boss: the fit (`fit_arcs_sided`) bounds each chord's bow at the fit tolerance, 0.01 mm, which is the verifier's whole gouge allowance. Where the ring runs along a corner of the area seen from outside it, the arc bows out of the area toward the part. On the boss that bow was 0.009 mm; the offset's round join chords already stand up to 0.005 mm inside the true offset, so the cut reached 0.0136 mm past the finish surface and `verify` held moves 95 and 111 (Waterline at stepover 1.2: moves 72 and 87).
- **Which arcs are read.** An arc within 0.02 mm of an edge of the level's cutter-centre area (`RING_ARC_REACH`, twice the fit tolerance) that bows more than 0.004 mm off its own chords. The chords stand at most 0.005 mm past the surface, so an arc that bows less keeps inside the allowance. A radial leave of 0.02 mm or more holds the bow by itself, so nothing is read there.
- **Only arcs that are posted are read.** The crossing law speaks first, because an arc that it gives up is not in the program. A shell level walks its points and posts none of these arcs. Under an engagement limit the first pass of a level settles on its points, so that pass is not read: if the limit's stretch ends before the pass starts, a convicted arc there stays and `verify` holds the program, as on main.
- **The arc's vertices** come from the fit, which hands over the index of the vertex that each piece ends on. A pass can run through one point twice, so the arc's end point does not name its vertex.
- **What `verify` cannot judge stays an arc.** Only a conviction puts an arc back. The check of the posted program rules on each level again, so an arc that stays is never unread.
- The level's arc note counts a held arc with the arcs that "could not be proved inside the cutter-centre area", the words the HSM arcs already use.
- A verdict needs the tool. Multi-Axis Rough and Rotary Offset run the same ladder and state no tool tip there, and the verdict on a Multi-Axis Rough program is the swept ball's. With no tool stated, no arc is read and none is held, so both post as before.

**Why:** Main posts the arcs of a round wall with a clean verify, and those arcs are correct. A rule of its own that is stricter than the verifier takes them away; a looser one needs a second proof of the verifier's laws. The verifier's own verdict on the arcs that are posted is neither.

**Why a second reading of the crossing law changes no other job:** It runs only when an arc was held. It would also change nothing without that condition: the law ends when no arc crosses, or with no arc left, and a second reading of either finds nothing.

**Probe.** Both are release builds, this branch merged locally with main `c5b7ad708f` (not pushed) against that main:

| Probe | Jobs | Identical | Both post, differ | Main posts, this is held | Main held, this posts clean | Held or refused alike |
|---|---|---|---|---|---|---|
| Second pre-read's sets A, B, C, N: MCP, generate to Grbl post | 5872 | 5622 | 0 | 0 | 45 | 205 |
| Engagement limits and negative leaves, MCP | 672 | 468 | 0 | 0 | 9 | 195 |
| MCP, leaves 0 / 0.01 / 0.3 | 384 | 330 | 0 | 0 | 6 | 48 |
| MCP, leaves 0 / 0.005 / 0.015 / 0.02 | 256 | 218 | 0 | 0 | 6 | 32 |
| 3D Pocket, motion API with `verify`, 9 shapes, 7 leaves | 1512 | 1498 | 0 | 0 | - | 14 |
| Round pockets and a round island, motion API | 64 | 64 | 0 | 0 | - | 0 |
| Multi-Axis Rough, motion API | 168 | 168 | 0 | 0 | - | 0 |
| Multi-Axis Rough, MCP with `verify` | 96 | 62 | 0 | 0 | - | 34 |
| Rotary Offset, motion API | 180 | 108 | 0 | 0 | - | 72 |

Each job that main held and that posts now is at leave 0, was held for "cuts past the finish surface" and has a clean verify. No job of the MCP sets keeps that finding at this change. In two of the jobs that stay held, main had that finding and a crossing; the crossing remains, with its move numbers one higher.

One job is different: Waterline, helix entry, engagement limit 0.8, leave 0. There main holds the post for 20 arcs past the finish surface. This change posts those arcs as lines, and `verify` then finds 3 crossings that main does not report. The job stays held on both, and only its reason changes.

**Considered and dropped:**

- The hold before the crossing law (an earlier form of this fix): two jobs that main posts clean posted another program. An arc that crosses another one, and that the crossing law gives up together with it, was held first; then its neighbour crossed nothing and stayed an arc.
- The end of an arc found by its end point (the same earlier form): on a pass that runs through that point twice it stopped at the first copy, and then every arc of the pass went back to lines.
- Each arc of a level held when `verify` cannot judge it (the same earlier form): this reading takes the model as one mesh, and the check of the posted program reads its separate bodies, so it can judge a level that this one cannot.
- A trace of each arc against the area with a slack of 0.001 mm (the first form): the wall ring of a round pocket runs along the mesh's chords and always bows past them by the ring's own sagitta. At leave 0 it turned those walls to facets (r 20 mm with 140 sides: 90 to 430 moves) where main posts arcs with a clean verify, and it changed the tilts of 24 Multi-Axis Rough jobs.
- A larger slack in that trace: a slack that keeps the round walls has no proof on a corner, where the join chords add to the bow.
- A tighter fit tolerance for all ring arcs: it drops arcs where no bow leaves the area, and still does not bound the bow against the area's own rounding.
- The HSM arcs' proof (`arc_proof::proved`): its hull leaves the area wherever a ring arc touches the wall, so it refuses nearly every wall arc of a ring.
- A change to `verify`: the verifier was right.

**Stamp:** A saved 3D Pocket with Offset rings or Waterline and a radial leave under `RING_ARC_REACH` (0.02 mm) reads Stale one time (`stamp_8881`). The salt reads the generator's own constant. A program whose arcs all stayed reads Stale too, because the parameters do not show the bow. Each other operation keeps its stamp. The salt's text still says `ring-arc-in-area`, from the first form: it is an opaque key, and a new text would only make the drafts of this change read Stale again.

**Not covered:**

- The generator asks with the full allowance of 0.01 mm. Where the check of the posted program uses a smaller one, because the model is coarser than the importer promises, an arc between the two is still held by `verify`, as on main.
- The generator reads the model as one mesh. The check of the posted program also knows its separate bodies (`verify_bodies`), and slices each by itself. The ladder has no list of bodies, and to hand it one means a new parameter through each entry of the 3-D rough. The solid law reads the whole mesh in both. The tangency law can differ only on a level where touching bodies slice in another way than their union.

**Cost:** Processor time to generate at leave 0, the least of 3 runs each, against main: +3.0% to +4.5% on a wall of 20,000 facets, +1.3% to +2.5% at 57,000 facets (instructions: +6.5% to +7.5% and +3.3% to +3.6%, the steadier reading on a shared host). Without the two limits on which arcs are read (their bow, and the arc's own box) the 20,000-facet job ran 26.5% more instructions. At a leave of 0.02 mm or more nothing is read.

**Cost to change later:** One module, one call in `ring_arcs`, one index in the fit's result and one scoped salt. No stored field, no project format and no parameter changes.
