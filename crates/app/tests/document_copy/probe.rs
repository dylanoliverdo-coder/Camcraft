// Provenance: our own timing probe for the post job (#7054 S2). It reads
// the public API only and changes no product code. Run it with:
// cargo test -p camcraft-app --release --test files_d_to_h -- f0_document_copy::probe --ignored --nocapture --test-threads=1
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Instant;

use camcraft_app::document_copy::Staged;
use camcraft_app::{posting, project};
use flecs_ecs::prelude::World;

use super::support::{open, repo, Folder};

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The median of `runs` timings of `f`, in milliseconds.
fn median(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..runs)
        .map(|_| {
            let s = Instant::now();
            f();
            ms(s)
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// Resident set of this process in kB (Linux file, else `ps`); 0 if unknown.
fn rss_kb() -> u64 {
    if let Ok(text) = std::fs::read_to_string("/proc/self/status") {
        let line = text.lines().find(|l| l.starts_with("VmRSS:"));
        return line.and_then(|l| l.split_whitespace().nth(1)).and_then(|n| n.parse().ok()).unwrap_or(0);
    }
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0)
}

/// Every catalog case, the first-* examples and the guide-* examples.
fn projects() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let root = repo("examples/catalog");
    for family in std::fs::read_dir(&root).expect("catalog").flatten().filter(|e| e.path().is_dir()) {
        for case in std::fs::read_dir(family.path()).expect("family").flatten().filter(|e| e.path().is_dir()) {
            let name = case.file_name().to_string_lossy().into_owned();
            let label = format!("{}/{name}", family.file_name().to_string_lossy());
            out.push((label, case.path().join(format!("{name}.camproj"))));
        }
    }
    for e in std::fs::read_dir(repo("examples")).expect("examples").flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".camproj") {
            out.push((name.trim_end_matches(".camproj").to_owned(), e.path()));
        }
    }
    out.sort();
    out
}

/// The program post of `world` by mounts into a folder of its own.
fn post_ms(world: &World, tag: &str) -> (f64, bool) {
    let dir = Folder::new(tag);
    let s = Instant::now();
    let ok = posting::post_mounts(world, &dir.0.join("job.nc")).is_ok();
    (ms(s), ok)
}

/// The gate of the single-file post through the document's own script
/// (streams, every clause, the stock simulation); the engine run is not in it.
fn gate_ms(world: &World) -> f64 {
    let Ok((label, cps)) = posting::script_of(&posting::post_of(world)) else { return f64::NAN };
    let s = Instant::now();
    drop(posting::program_context(world, &cps, Some(&label)));
    ms(s)
}

fn one(label: &str, path: &std::path::Path) {
    let live = open(path);
    let collect = median(5, || drop(project::collect(&live)));
    let stage = median(5, || drop(Staged::of(&live).expect("stage")));
    let (mut bytes, mut hash) = (0, 0);
    let landing = median(5, || {
        let text = serde_json::to_string(&project::collect(&live)).expect("serialize");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        (bytes, hash) = (text.len(), h.finish());
    });
    let _ = hash;
    // The copy build alone, and the RSS it adds while it lives.
    let mut build = Vec::new();
    let mut extra_kb = 0;
    for _ in 0..3 {
        let staged = Staged::of(&live).expect("stage");
        let before = rss_kb();
        let s = Instant::now();
        let copy = staged.into_world().expect("copy");
        build.push(ms(s));
        extra_kb = extra_kb.max(rss_kb().saturating_sub(before));
        drop(copy);
    }
    build.sort_by(f64::total_cmp);
    // Gate split: each part in a world of its own, all kept alive together.
    let (w_sim, w_report, w_streams, w_post, w_gate) = (open(path), open(path), open(path), open(path), open(path));
    let sim = median(1, || drop(posting::sim_clause(&w_sim)));
    let report = median(1, || drop(posting::verification_report(&w_report)));
    let streams = median(1, || drop(posting::op_streams(&w_streams)));
    let gate = gate_ms(&w_gate);
    let (total, ok) = post_ms(&w_post, "probe-total");
    // The whole job on a worker: stage on this thread, then copy and post there.
    let staged = Staged::of(&live).expect("stage");
    let job = std::thread::scope(|s| {
        s.spawn(move || {
            let started = Instant::now();
            let copy = staged.into_world().expect("copy");
            let built = ms(started);
            let (post, _) = copy.run(|w| post_ms(w, "probe-job"));
            (built, post)
        })
        .join()
        .unwrap_or((f64::NAN, f64::NAN))
    });
    println!(
        "PROBE|{label}|collect {collect:.1}|stage {stage:.1}|landing {landing:.1}|bytes {bytes}|copy {:.1}|copy_rss_kb {extra_kb}|sim {sim:.1}|report {report:.1}|streams {streams:.1}|gate {gate:.1}|post_total {total:.1}|posted {ok}|job_copy {:.1}|job_post {:.1}",
        build[build.len() / 2],
        job.0,
        job.1
    );
}

#[test]
#[ignore = "measurement probe (#7054 S2): run with --release -- --ignored --nocapture --test-threads=1"]
fn probe_the_post_job_costs() {
    println!("PROBE|rss_start_kb {}", rss_kb());
    for (label, path) in projects() {
        one(&label, &path);
    }
    println!("PROBE|rss_end_kb {}", rss_kb());
}
