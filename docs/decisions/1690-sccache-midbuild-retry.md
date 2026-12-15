## #1690 - Retry a gate cargo step once on mid-build sccache transport failure

- **What was decided:**
  - When a non-`expect_fail`, non-stalled gate `cargo` step exits non-zero while `sccache` is active (either set by the gate or inherited via `RUSTC_WRAPPER`), `xtask::cache_probe::run_cargo_with_retry` inspects the step log for a line starting with `sccache: error:` combined with a known transport/shutdown phrase (`Failed to read response header`, `Failed to send data to or receive data from server`, `The server looks like it shut down unexpectedly`, `Connection reset by peer`, `Connection refused`, `Broken pipe`, `unexpected end of file`, `early eof`, `An existing connection was forcibly closed by the remote host`, or `The pipe is being closed`).
  - On a match, the gate marks sccache broken (`BROKEN = true`) for the remainder of the run, preserves the failed attempt's log at `<step>.log.sccache-failed`, and retries that step exactly once with `RUSTC_WRAPPER=""` (`cache_probe::off()`).
  - Both `exec::Run::execute` and `shard_run::Run::list` route through `cache_probe::run_gate_cargo`.
- **Why:**
  - The start-of-step `sccache rustc -vV` probe passes when the daemon is alive at step start, yet the daemon can crash or reset mid-build (runs 47506164727 and 47700871904).
  - Requiring both `sccache: error:` and a transport phrase prevents retrying compiler errors, Clippy diagnostics, or test output that merely quotes an sccache message.
  - Renaming the first attempt's log to `.sccache-failed` (not ending in `.log`) prevents `select::failed_in_dir` from misclassifying a passed retry as failed on `--failed` reruns while keeping the failure log for diagnostics.
- **What was considered and dropped:**
  - Retrying any non-zero exit when `sccache` is active was dropped because it would mask/slow real compiler errors and Clippy failures.
  - Appending the retry into the same `.log` without rotating was dropped because `error: could not compile` from the first attempt would poison `select::log_failed`.
- **Rework 1 (review of #6850):**
  - *Chosen:* `transport_reason` now needs a real sccache client failure: a `sccache: error:` line and the transport phrase on a line that, trimmed, starts with `sccache: ` (the client prints `sccache: error: ...` then `sccache: caused by: ...`). It returns `None` when the log shows that a test harness ran (`running N tests`, `test result:`, cargo's `Running unittests ...`/`Running tests/...` but not a verbose ``Running `rustc ...` `` line, `Doc-tests `, nextest's `Starting N tests`, or a `test <name> ... ok|FAILED|ignored` line), or when it carries a rustc/Clippy diagnostic (an `error[E` line or a `--> ` span line).
  - *Why:* the first version searched the whole log, so a failed test that printed captured client lines was retried and a green retry turned the red step green. Cargo builds every target before it runs any test, so a wrapper failure stops before the harness; rustc and Clippy diagnostics carry spans and sccache client errors do not. A mixed log stays red without a retry: a lost retry costs one rerun, a wrong retry hides a failure.
  - *Dropped:* rejecting on cargo's `error: could not compile` (cargo prints it after a wrapper failure too); matching only `error[E` without the span line (Clippy lints have no `E` code); parsing the JSON message stream instead of the text log (the text log is what every step has).
- **Cost to change later:**
  - Low; localized to `xtask/src/cache_probe.rs`, `xtask/src/exec.rs`, and `xtask/src/shard_run.rs`.
