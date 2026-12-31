# Rough and Finish (3D Pocket, 3D Finish Parallel and Waterline)

A 32 x 32 x 8 mm clean-room aluminum plate with a spherical dome on top
(20 mm base diameter, 6 mm high, top at `Z14`). The stock is a
32 x 32 x 22 mm box, so 8 mm of material is above the dome apex. The model
is small so that the case fits the slow-runner debug budget (#4514).

## What it shows

1. **3D Pocket (`3D Pocket1`, `EM-0600-4FL`):** Roughs the stock down to
   the plate top (`Z8`) in levels of 2 mm or less, with a helical entry.
   The stock to leave is 0.5 mm. The program applies it to the floor too
   (#3669): the last level is at `Z8.5`, and no feed move of the operation
   is lower. On the flanks of the dome it leaves a step of stock for the
   finish passes.
2. **3D Finish, Parallel (`3D Finish Parallel`, `BN-0600`):** A raster of
   parallel passes along +X (direction angle 0) with a 2.0 mm stepover and
   a 0.1 mm tolerance. The ball follows the dome and the plate top.
3. **3D Finish, Waterline (`3D Finish Waterline`, `BN-0600`):** Constant-Z
   loops around the dome. The step between the loops comes from the
   0.1 mm tolerance and the 3 mm ball radius.

## What to look at

- The roughing levels leave steps on the flanks of the dome. The two finish
  passes remove them.
- The case shows three bugs that are fixed. The pinned program shows the
  behaviour of today. A change that moves the program needs a new program
  (`cargo xtask catalog --case 3d/rough-finish`).
  - [#3669](https://github.com/NeoTech/Camcraft/issues/3669) (fixed): the
    3D Pocket applies the stock to leave on the floor too. The last level
    is at `Z8.5`.
  - [#3670](https://github.com/NeoTech/Camcraft/issues/3670) (fixed): a
    re-entry in a level does not plunge into uncut stock. It takes the
    helix entry, or it goes down only where the column is already cleared.
    The test `catalog_3d_rough_finish::pocket_re_entries_never_plunge_into_uncut_stock`
    pins this on the committed project.
  - [#3671](https://github.com/NeoTech/Camcraft/issues/3671) (fixed): the
    rapid between two levels stops at feed height above the last cut floor.
    The lowest `G0` in `3D Pocket1` is at `Z12`.
  - [#5837](https://github.com/NeoTech/Camcraft/issues/5837) (fixed): `3D
    Finish Parallel` and `3D Finish Waterline` never climb to the clearance
    plane (`Z47`) between cuts. Continuous pass steps stay on the surface
    over cleared stock; hops across standing roughing steps clear them at a
    low plane (`Z15`–`Z17`), rapid down to feed height over local stock, and
    only then feed at plunge rate (`F300`). An explicit `retract_z` over
    cleared stock (`17`) is accepted, while one through standing `Z16` prior
    stock (`15`, when `3D Pocket1` stops at `Z16`) is still refused.
- The parallel passes are close on the flat top of the dome and far apart
  on its steep sides. The waterline loops are the opposite: close on the
  steep sides and far apart near the top. The two patterns together give
  an even finish.
- `cam.verify()` must report no finding before the post. The script stops
  if it does.

## Files

- `model/gen_rough_finish_obj.py` — parametric watertight height-field
  generator for the test solid.
- `model/rough-finish.obj` — generated triangle mesh imported by
  `build.camscript`.
- `build.camscript` — headless script that builds `rough-finish.camproj`
  and posts `rough-finish.nc` through CamCraft's undoable commands.
- `rough-finish.camproj` — committed project with generated toolpaths.
- `rough-finish.nc` — committed Fanuc NC program, verified byte for byte in
  `crates/app/tests/example_catalog.rs`.

## Rebuild and verify

From the repository root:

```sh
cargo xtask catalog --case 3d/rough-finish
cargo test -p camcraft-app --test example_catalog catalog_3d_rough_finish
```
