## #6304 - solidcore moves to rev 3e0426aa, the solidcore of SolidCraft 0.59.0

**What was decided.** The six solidcore git pins in `crates/kernel/Cargo.toml`
move from `fa67b3f5` (NeoTech/solidcore main, 24 Nov 2026, #3767) to
`3e0426aadbdd391394c86ea70d4c80a27c1cd22c`. That commit is
tangency-labs/solidcore main of 8 Dec 2026. Its tree is the same as
`solidcore/` in the SolidCraft `v0.59.0` tag (tree `5a8a1ddb38`). Its
`solidcore-record` reads B-rep record versions 4 and 5 and refuses the
others by name. SolidCraft writes version 5 from 0.53.0, so CamCraft refused
each design that 0.53.0 or a later release saved.

**Version 5.** SolidCraft's `docs/native-brep.md`, "Record versions":
version 5 adds the two offset definitions, `offset` and `blend_offset`, as
`blend` face definitions, and a version 5 reader reads a version 4 record
unchanged. The container (`solidcraft-container/1`), the model cache
(`solidcraft-model-cache/10`) and the producer
(`solidcraft-truck-adapter/4`) are the same in 0.58.0 and 0.59.0, so the
reader in `crates/kernel/src/solidcraft/` does not change.

**The URL stays the fork's.** GitHub serves the commit through
`https://github.com/NeoTech/solidcore`, because a fork shares the objects of
its parent. Cargo fetched it that way on 9 Dec 2026. The fork's own main is
1182 commits behind its parent. A sync of the fork (as in #3767) puts the
commit on the fork's main. The build does not need the sync.

**The bump takes only what it forces:**

- `BrepData::from_brep` takes the kernel as its first argument now.
  `write_smb` passes `&k.k`.
- The record has a new surface kind, `Surface::Sweep`. `analytic_distance`
  and `analytic_tri_bound` have no closed form for it and return `None`, as
  for splines, blends and revolutions. The machining mesh then measures
  that face the way it measures a blend face.

**Supply chain.** `Cargo.lock` changes only in packages from the
NeoTech/solidcore git source. Six packages move to the new rev:
`solidcore`, `solidcore-step`, `solidcore-convert`, `solidcore-ops`,
`solidcore-record` and `solidcore-tess`. Thirteen are new, because the
workspace split its kernel into crates: `solidcore-kernel`,
`solidcore-numerics`, `solidcore-sweep`, `solidcore-blend`,
`solidcore-offset`, `solidcore-deform`, `solidcore-forms`,
`solidcore-failure`, `cad-values`, `cad-geom`, `cad-mesh`, `cad-refusals`
and `cad-nurbs`. Each has `license.workspace = true`, and the workspace has
`license = "Apache-2.0"`. No crates.io package is added, removed or moved.
The workspace's LICENSE and NOTICE blobs are the same as at `fa67b3f5`.
`assets/ui/LICENSES.md` (and its site copy) names the new rev and the new
crates.

**Blends built with "Certify geometry" off.** From its design format 77,
SolidCraft builds blends by sampling when the design's "Certify geometry"
setting is off, which is its default. The model cache lists those faces as
`unchecked_faces` on the body's entry in `model.model_bodies`. CamCraft
reads every blend certified, so it proves such a face or refuses the body.
It does not read `unchecked_faces`. Readings on 0.59.0 saves of the
`testdata/models` designs:

| Design saved by 0.59.0 | Unchecked faces of the final body | Import |
|---|---|---|
| `solidcraft_for_beginners` | 6, 7, 8 | Imports: the faces prove |
| `hole_on_pocket_wall` | none | Imports |
| `filleted_block`, "Certify geometry" off | 7 (the variable round) | Refused: "does not certify its net". `prove_unchecked` answers `NotProved` |
| `filleted_block`, "Certify geometry" on | none | Imports with the readings of the 0.48.1 copy |

The two `filleted_block` saves are the fixtures `filleted_block_0_59.sc`
(on) and `filleted_block_0_59_fast.sc` (off).

**Pins.** `crates/kernel/tests/solidcraft_import/record_v5.rs`:

- The certified 0.59.0 save imports with the readings of its 0.48.1 copy:
  record version 5 against 4, volume 23858.637478691864 mm3, 8 faces, the
  block's box, and the same machining mesh (1622 triangles).
- The default 0.59.0 save is refused by name ("does not certify its net").
- A body record of version 6 is refused ("unsupported version"). The test
  changes the version in the encoded bytes, because `native::encode`
  refuses to write a version 6 record.

The other 14 tests of the `solidcraft_import` suite keep their readings.

**STEP readings that moved.** The new solidcore changed six behaviors
that 10 tests saw. Each one was traced to its cause in solidcore.

1. The reader turns an inside-out solid outward itself, and it notes
   "solid turned outward: its shells faced inward". The machining mesh then
   sees a positive volume, so CamCraft's own turn and its #1617 message
   stopped. Now `build_record` takes the reader's note into a new flag,
   `StepSolid::turned_outward`, and the machining mesh reports the turn from
   it. The user sees the same #1617 message as before.
2. The reader certifies the side of each shell of a solid with voids. For
   the box with a void whose outer shell points inward, it turns the outer
   shell alone. The void stays a void, and the volume is the correct 0.875.
   The test that expected a refusal now expects this turn, and the message.
3. The reader raises an edge's tolerance to 3 times its gap in most places,
   and to 1.5 times on the seams. CamCraft divided the tolerance by 1.5, so
   a gap of 0.018 mm read as 0.036 mm, over the 0.02 mm cap, and the file
   was refused. Now each raised edge is measured by the kernel's proved
   bound on how far its trims stand from its curve
   (`Body::edge_trim_gap_bound`). That bound is an upper bound over the
   whole edge, not a sample. Where it is not proved, the edge counts at the
   old estimate. The gap reads 0.018 mm again.
4. The STEP lexer keeps a quote in its string unless `,` or `)` comes next.
   The fixture `bad_entity_mid_data.step` had a missing comma after a
   string, and that now parses as one string. The defect is now a missing
   comma after a reference, which both lexers refuse with the entity and
   the line.
5. The reader keeps the dome of `spline_revolved.step` exact, as the
   revolution of its spline profile. The earlier reader made it a
   RationalSpline surface. The test now asks for two revolutions of spline
   profiles. The sample count of the deviation sweep moved from 101841 to
   102300. The gated figure and the worst face did not move.
6. The volume port takes an accuracy of 0 or -1 and gives the exact volume.
   CamCraft passes its own constant only. The test still refuses NaN and
   infinity, and asks for the exact volume or a refusal at 0 and -1.

**Dropped.**

- The newest tangency-labs/solidcore main (9 Dec 2026). It is past the
  0.59.0 tree, and no SolidCraft release writes its changes yet.
- The first commit with record version 5 (SolidCraft `e64cc4a736`,
  29 Nov 2026). It reads version 5, but no file of 0.59.0 was tested against
  it.
- A git URL to tangency-labs/solidcore. The owner keeps his fork as the
  source (#916, #3767).
- A version 5 reader in CamCraft. The record is the contract of
  `solidcore-record`, and a second reader would drift from it.
- Reading `unchecked_faces` and taking those faces at their stated bounds,
  as SolidCraft's own open does (`to_kernel_unchecked`). CamCraft would then
  machine a face that nobody proved. Under the Prime Directive that is the
  maintainer's decision, so this PR keeps the certified read.

**Cost to change later.** One rev per crate line and a lock update. A sync
of the fork changes nothing in CamCraft.
