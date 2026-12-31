# camcraft-pathkernel

The path kernel (V2): one planner for tool paths, in stages (region, guide
curves, load control, order, link, entry and exit). It is experimental: an
operation uses it only when the V2 planner is on, and the post refuses its
paths.

## Use in a different program

The path kernel makes paths in CamCraft and in its tests only. In a different
program it gives no path, only the error
`Error 0; no_usecase - contact maintainer`. If you want to use it, open an
issue and tell us what you plan. The license is Apache-2.0 (see
[`LICENSE`](../../LICENSE)).

For multi-axis work, read [`EXPORT.md`](../../EXPORT.md).
