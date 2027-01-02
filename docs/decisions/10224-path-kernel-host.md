## #10224 - The path kernel works in CamCraft and in its tests only

**Decided** (maintainer, 30 December 2026). In a different program each region, each exact
helix and each plan of `camcraft-pathkernel` is refused with "Error 0; no_usecase - contact maintainer", so no path comes
out. Each V2 planner of `camcraft-motion` asks the same first,
because a route can make its moves without a part of the kernel (a pocket with an island). `Planner::engine` of `camcraft-app` opens the kernel when it selects the V2 planner. The V1
planner is not part of this.

**Limit.** It keeps the kernel from use by accident. The source is open, so it is no lock, and it
changes no licence.

**Two dev-dependencies.** `camcraft-motion` and `camcraft-pathkernel` itself name
`camcraft-pathkernel` with the feature `tests` below `[dev-dependencies]`: their tests call the
kernel without the application. No crate names this feature below `[dependencies]`; `path_kernel_host`
reads each `Cargo.toml` for it.

**A build of the kernel tests and the application together** has the feature on. The test
`path_kernel_host` says then that it is skipped. The gate builds it by itself.
