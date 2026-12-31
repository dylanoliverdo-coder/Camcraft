# Flecs Rust wrapper patch for CamCraft issue #5510

This directory contains the published `flecs_ecs` 0.2.2 package from
<https://static.crates.io/crates/flecs_ecs/flecs_ecs-0.2.2.crate>.
Archive SHA-256:

```text
933ab0b8128b5046f73e3d3ce2e5fda35f7e442a4b295799ebc0ad0371fac56a
```

The package is MIT-licensed; its original `LICENSE` is retained. Its recorded
source repository is <https://github.com/Indra-db/Flecs-Rust>, release tag
`0.2.2`, commit `5c599339ff8cf26dbfbcf82d5ee8e858b5674048`. The published
`.cargo_vcs_info.json` marks that release source tree as dirty, so the crate
archive checksum above identifies the exact imported artifact.

The only upstream source change is in `src/addons/module/world.rs`:
`World::import` casts the NUL-terminated symbol buffer to
`*const core::ffi::c_char` instead of `*const i8`. The C character type is
target-dependent. The existing buffer, terminator and lifetime are preserved.
This allows the same FFI call on Linux aarch64 and signed-character targets.
Upstream fixed the same mismatch in
[commit e7464a8f](https://github.com/Indra-db/Flecs-Rust/commit/e7464a8f2d681c6463169b46b20313ee4e337898).
That commit is not the imported artifact: it also follows unrelated changes
that this patch avoids.

The root workspace uses this wrapper through `[patch.crates-io]`. The locked
registry `flecs_ecs_sys` 0.2.1 and `flecs_ecs_derive` 0.2.0 are unchanged. No C
source or generated binding is patched. Upstream files, including their
existing lengths and license text, are otherwise preserved. This file is
CamCraft's provenance record and is additional to the published package.

The patch was authorized for a draft only in
[the maintainer record](https://github.com/NeoTech/Camcraft/issues/5510#issuecomment-7411393017).
It needs the maintainer's own word before merge or `merge-ready`. An aarch64
review cannot count validation using this branch while it remains unmerged.

The vendored files break the **400-line files** rule: 54 imported Rust files
exceed 400 lines. The maintainer session authorized publication of the draft
with the exact source in
[the scope answer](https://github.com/NeoTech/Camcraft/issues/5510#issuecomment-7412130633).
That grants no exemption and changes no process file. The maintainer decides
the rule scope with the dependency before any merge.
