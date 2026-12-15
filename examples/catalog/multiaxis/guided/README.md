# Rotary Guided: a bar whose twist changes hand

This original example shows Rotary Guided on a twisted bar on the A axis.
The passes run the length of the bar, one way, and each pass bends with the
twist of the picked guides.

The model is a hexagonal bar along X, 32 mm long, from X−16 to X16, with a
6 mm corner radius. Its section turns along X by phi(x) = 0.08 x² / 32 rad.
The corners wind one way on the X− half, run straight along X at X0 and wind
the other way on the X+ half: a left-hand helix that becomes a right-hand
one. The generator checks that the mesh is closed and that each facet faces
out.

The built-in `Tormach 770MX + microARC 4` machine supplies the A axis along X.
The setup `Twist` posts with the `Tormach PathPilot` post.
The script sets a cylinder stock along X and fits it to the model with a
0.2 mm margin. The operation uses the 6 mm ball end mill `BN-0600`, without a
holder.

| Order | Operation | Kind | What it does |
| --- | --- | --- | --- |
| 1 | Twist finish | Rotary Guided | Passes along X, steered by two corner edges, all the way round the bar |

The guides are the edge chains of two opposite corners. The script finds
them with `list_features` and picks them with `set_operation_geometry`.
Chains that meet end to end join into one guide, so the two corners are
Guide 1 and Guide 2. The guides steer the passes; they do not bound the
area. The passes cover the whole bar along X and all the way round.

`Twist finish` uses a 1.5 mm stepover between neighbouring ball centres, a
clearance radius of 20 mm and a retract radius of 12 mm. The recorded notes
say that the two guides steer 37 passes from X−16 to X16, spaced unevenly
(4.8 to 10.4 degrees apart) to hold the stepover on the flat flanks, with
the largest ball-centre radius at 9.010 mm. Every pass cuts climb in the
same direction along X and lifts to the retract radius to return. The notes
also say that the twist changes hand at X0 (the note prints -0.000), where
the A axis reverses within each pass.

Inspect the toolpath and the A words in `guided.nc`. The post writes each
cutting move that turns A in inverse-time feed (`G93`), then goes back to
`G94`.

The script requires a clean verification result before it saves the project
or posts the program. Stock simulation cannot judge a rotary program; the
radial checks at generation and the gouge and collision checks still run.
No physical CNC machine was run. The example has no chuck or fixture model.

From the repository root, regenerate the model and rebuild the case:

```sh
python3 examples/catalog/multiaxis/guided/model/gen_guided_obj.py
cargo xtask catalog --case multiaxis/guided
```

Check the catalog and its project tests:

```sh
cargo xtask catalog --check
cargo test -p camcraft-app --test example_catalog catalog_multiaxis_guided
```
