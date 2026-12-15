//! Provenance: the shard rules of issue #3431 through the real gate runner: the queue checks each green
//! shard log, and a lane record counts the shards of one step as that one planned step (review of PR #5040).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::exec::{Done, Run};
use crate::lane_split::Lane;
use crate::plan::{Plan, Step};
use crate::verdict;

struct Cleanup(PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A committed git checkout at `root` (the gate guard reads HEAD and the tree), with `files` in it.
fn checkout(root: &Path, files: &[(&str, &str)]) {
    let _ = fs::remove_dir_all(root);
    for (path, body) in files {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("fixture dir");
        fs::write(file, body).expect("fixture file");
    }
    for args in [vec!["init", "--quiet"], vec!["add", "."], vec!["-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid", "commit", "--quiet", "-m", "fixture"]] {
        assert!(Command::new("git").args(args).current_dir(root).status().expect("git fixture").success());
    }
}

fn green(name: &str) -> Done {
    Done { name: name.into(), ok: true, stall: false, secs: 1, note: String::new(), built: None }
}

/// The `result` line of the lane record that `verdict::record` writes for `rows` and `planned` steps.
fn recorded(root: &Path, rows: &[&str], planned: usize) -> String {
    let mut run = Run::new(root, "release", false).expect("runner");
    run.done = rows.iter().map(|n| green(n)).collect();
    verdict::record(&run, Lane { index: 1, of: 1 }, planned);
    let text = fs::read_to_string(run.log_dir.join(verdict::RECORD)).expect("lane record");
    let rec = verdict::parse(&text, "fixture").expect("record parses");
    fs::remove_dir_all(&run.log_dir).expect("remove the log dir");
    rec.result
}

#[test]
fn a_lane_record_counts_the_green_shards_of_one_step_as_that_step() {
    let root = std::env::temp_dir().join(format!("xtask-shard-record-{}", std::process::id()));
    let _cleanup = Cleanup(root.clone());
    checkout(&root, &[(".gitignore", "gate-logs/\n"), ("README", "fixture\n")]);
    // One planned step that ran as two green shards: two rows, one step.
    assert_eq!(recorded(&root, &["app suites: x [1/2]", "app suites: x [2/2]"], 1), "green");
    // A shard that did not run leaves the step not run.
    assert_eq!(recorded(&root, &["app suites: x [1/2]"], 1), "red");
    assert_eq!(recorded(&root, &["app suites: x [1/2]", "app suites: y"], 2), "red");
}

#[test]
fn the_queue_makes_a_green_shard_red_when_it_did_not_run_a_name() {
    let root = std::env::temp_dir().join(format!("xtask-shard-queue-{}", std::process::id()));
    let _cleanup = Cleanup(root.clone());
    // The fixture prints a libtest result line for each name after `--exact`, except `gone`: it exits 0,
    // as libtest does for an `--exact` name that matches no test.
    let main = r#"
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let names = args.iter().skip_while(|a| *a != "--exact").skip(1);
    for n in names.filter(|n| *n != "gone") {
        println!("test {n} ... ok");
    }
    println!("\ntest result: ok.");
}
"#;
    checkout(
        &root,
        &[
            ("Cargo.toml", "[package]\nname = \"shard-queue-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n"),
            (".gitignore", "target/\ngate-logs/\n"),
            ("src/main.rs", main),
        ],
    );
    assert!(Command::new(crate::exec::cargo()).args(["build", "--quiet"]).current_dir(&root).status().expect("build fixture").success());
    let shard = |k: usize, name: &str| Step::new(crate::shard::name("fx", k, 2), &["run", "--quiet", "--", "--exact", name], "");
    let run = |steps: Vec<Step>| {
        let mut runner = Run::new(&root, "release", false).expect("runner");
        runner.budget = 6;
        let logs = runner.log_dir.clone();
        runner.plan(&Plan { notes: Vec::new(), steps }).expect("execute fixture");
        (runner.summary(), logs)
    };
    let (code, _) = run(vec![shard(1, "a::one"), shard(2, "a::two")]);
    assert_eq!(code, 0, "each name has its result line: the shards are green");
    let (code, logs) = run(vec![shard(1, "a::one"), shard(2, "gone")]);
    assert_eq!(code, 1, "a green shard that ran no test for `gone` must be red");
    let log = fs::read_to_string(logs.join(crate::exec::log_name(2, "fx [2/2]"))).expect("shard log");
    assert!(log.contains("error: gate shard: shard did not run 1 of its 1 test(s): gone"), "{log}");
}
