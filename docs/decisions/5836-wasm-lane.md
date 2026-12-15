## #5836 - wasm build lane outside release.yml

Decided unattended by worker-5836 (effort:low).

- **Where:** a `wasm` job in `post-merge.yml`. AGENTS.md permits only `workflow_dispatch`, the release tag
  push and the post-merge push to main as triggers, with self-hosted jobs only, so a PR lane (the issue's
  first idea) is not allowed without the maintainer. The post-merge job needs no new trigger.
- **Runner:** `[self-hosted, camcraft-post-merge]`, no hosted minutes. The runner needs clang-18, llvm-ar-18,
  curl, tar and sha256sum; the job fails with a named error if clang-18 or llvm-ar-18 is missing. Maintainer
  to confirm or install.
- **Build:** debug (`web/build-app-wasm.sh`, no `--release`), then `web/check-app-page.sh target/web`.
- **Paths:** a push runs it only when it changes `web/`, `vendor/`, `crates/`, `assets/`, `Cargo.lock`,
  `Cargo.toml` or the two workflow files (the shell build compiles most workspace crates); a dispatch always runs.
- **Reporting:** `report` needs `gate`, `verdict` and `wasm`; a red `wasm` job sets the report status to failure, so the
  rolling "main is red" issue opens and the post-merge hold applies, as for a red gate.
- **After the lanes:** `wasm` has `needs: verdict` (the two-lane gate, #6065, joins its lanes there), so it never
  takes a runner next to a lane and "A free runner" (which counts runs) stays right. A red lane or verdict skips
  `wasm`; `report` still goes red.
- **Job budget:** the build step sets `CARGO_BUILD_JOBS` from `CAMCRAFT_GATE_JOBS` when that is set.
- **Dropped:** a PR lane (not a permitted trigger); a separate runner label for `wasm` (needs a new runner).
- **Cost to change later:** low. The job is one block in `post-merge.yml` plus one pin test; moving it to
  its own label or into the `gate` job is a few lines. A PR lane needs the maintainer's trigger decision.
