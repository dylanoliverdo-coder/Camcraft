//! The I/O of the shards (#3431, rules in `shard`): after the builds, each long queued step lists its
//! test names with its own command and `--list`, and becomes `<step name> [k/n]` steps; after a shard
//! ran, its log must hold a result line for each of its names.
//! Provenance: our own build law (AGENTS.md "Three gate tiers"); libtest's `--list` flag as documented
//! in the rustc book ("Tests"); drives only the public cargo / libtest CLI.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use crate::exec::{Done, Run, cargo, gate_cache_env, log_name};
use crate::plan::Step;
use crate::{budget, direct, lanes, shard, watchdog};

impl Run {
    /// `steps` with the shards of each long step of `queue` added at the end, and the queue that names
    /// them in place of that step, longest first. A step is long when `history` gives it
    /// `shard::LONG_SECS` or more. A step that cannot be listed or split runs whole, with a line that
    /// says why: no test is dropped. A dry run lists nothing and names the steps that a run would split.
    pub(crate) fn sharded(&self, steps: &[Step], queue: &[usize], history: &HashMap<String, u64>) -> (Vec<Step>, Vec<usize>) {
        let lanes = budget::lane_limit(self.budget);
        let secs_of = |i: usize| history.get(&steps[i].name).copied().unwrap_or(0);
        let long = |i: usize| secs_of(i) >= shard::LONG_SECS && shard::eligible(&steps[i]);
        let mut out = steps.to_vec();
        if lanes < 2 || shard::opted_out() || !queue.iter().any(|&i| long(i)) {
            return (out, queue.to_vec());
        }
        let mut hist = history.clone();
        let mut pulled = Vec::with_capacity(queue.len());
        for &i in queue {
            let (s, secs) = (&steps[i], secs_of(i));
            if !long(i) {
                pulled.push(i);
                continue;
            }
            if self.dry {
                println!("-- shards: {} ({secs}s in the last run) is split by its `--list` names after the build; a dry run does not list", s.name);
                pulled.push(i);
                continue;
            }
            let split = self.list(i + 1, s).and_then(|names| {
                let parts = shard::steps(s, &names, shard::count(names.len(), lanes, secs))?;
                Ok((names.len(), parts))
            });
            match split {
                Ok((tests, parts)) if !parts.is_empty() => {
                    println!("-- shards: {} ({secs}s in the last run, {tests} test(s)) runs as {} shard(s)", s.name, parts.len());
                    // A shard without a row of its own (a new shard count) gets an even part of the step.
                    let each = secs / u64::try_from(parts.len()).unwrap_or(1).max(1);
                    for p in parts {
                        hist.entry(p.name.clone()).or_insert(each);
                        pulled.push(out.len());
                        out.push(p);
                    }
                }
                Ok((tests, _)) => {
                    println!("-- shards: {} ({secs}s in the last run) has {tests} test(s): it runs as one step", s.name);
                    pulled.push(i);
                }
                Err(e) => {
                    println!("     note: {} runs as one step: {e}", s.name);
                    pulled.push(i);
                }
            }
        }
        lanes::order(&mut pulled, &out, &hist);
        (out, pulled)
    }

    /// The test names of `s`: its own command with `--list` (the recorded test executable when the run
    /// has one, else cargo), output in the log `NN-<step>_list.log`. The step's `--ignored` and `--skip`
    /// args stay, so the list is exactly what the step runs.
    fn list(&self, n: usize, s: &Step) -> Result<Vec<String>, String> {
        let mut args = crate::roots::rewrite(&self.root, &budget::scale(&s.args, self.budget))?;
        args.push("--list".into());
        let log = self.log_dir.join(log_name(n, &format!("{} list", s.name)));
        let limit = watchdog::limit_for(&args, watchdog::from_env().0);
        let (code, stalled, text) = match direct::chosen(s, &args, &self.built, &cargo()) {
            Some(d) if d.exes.len() == 1 => {
                let file = File::create(&log).map_err(|e| format!("create {}: {e}", log.display()))?;
                let (code, stalled) = direct::run(&d, &self.root, file, limit)?;
                let text = std::fs::read_to_string(&log).unwrap_or_default();
                (code, stalled, text)
            }
            Some(d) => return Err(format!("it has {} test executables, not one", d.exes.len())),
            None => {
                let out = crate::cache_probe::run_gate_cargo(
                    &format!("{} list", s.name),
                    crate::cache_probe::CargoCall {
                        cargo_bin: &cargo(),
                        env: gate_cache_env(),
                        sccache_active: false,
                        expect_fail: false,
                        args: &args,
                        dir: &self.root,
                        log_path: &log,
                        capture: None,
                        limit,
                    },
                )?;
                (out.code, out.stalled, out.log)
            }
        };
        if stalled || code != 0 {
            return Err(format!("its `--list` call ended with code {code} (log {})", log.display()));
        }
        shard::parse_list(&text)
    }
}

/// `d`, the result of `step` (log number `n` in `logs`). A green shard whose log has no result line for
/// one of its names becomes red: `--exact` runs nothing for a name that libtest does not match, and that
/// must never read as a pass. The log gets an `error:` line, so `--failed` selects the step again.
pub(crate) fn checked(logs: &Path, n: usize, step: &Step, mut d: Done) -> Done {
    let names = shard::names_of(step);
    if !d.ok || names.is_empty() {
        return d;
    }
    let log = logs.join(log_name(n, &step.name));
    let note = match std::fs::read_to_string(&log) {
        Ok(text) => {
            let unrun = shard::unrun(step, &text);
            if unrun.is_empty() {
                return d;
            }
            format!("shard did not run {} of its {} test(s): {}", unrun.len(), names.len(), unrun.join(", "))
        }
        Err(e) => format!("shard log {} not read ({e}): its tests are not confirmed", log.display()),
    };
    match std::fs::OpenOptions::new().append(true).open(&log) {
        Ok(mut f) => {
            if let Err(e) = writeln!(f, "error: gate shard: {note}") {
                println!("     note: could not write {}: {e}", log.display());
            }
        }
        Err(e) => println!("     note: could not open {}: {e}", log.display()),
    }
    println!("     FAIL {}: {note}", step.name);
    d.ok = false;
    d.note = note;
    d
}
