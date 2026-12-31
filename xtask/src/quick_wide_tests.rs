//! Pins the limit for wide matches (#3557) on a small tree: what the PR plan runs, what it leaves by name,
//! and that the wide plan runs all of it.
//! Provenance: the maintainer's order on #3557.

use std::path::{Path, PathBuf};

use super::{AFTER, LEFT, LIMIT, gate_maps, named_by, without_suites};
use crate::parse_gate;
use crate::plan::Plan;
use crate::quick::{self, Diff, Quick};

struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Tree {
    fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("fixture directory");
        std::fs::write(p, text).expect("fixture file");
    }
}

/// `suites` app suites that name `cl::cl` and `app::posting` by the module alone, one suite that names
/// `cl::cl::frame`, and one binary of `SLOW_BINARIES` that names `cl::cl`. A suite that names the submodule
/// names the module too: a file of `cl::cl` without a suite of its own matches `suites + 2`.
fn tree(name: &str, suites: usize) -> Tree {
    let t = Tree(std::env::temp_dir().join(format!("xtask-wide-{name}-{}", std::process::id())));
    for n in 0..suites {
        t.write(&format!("crates/app/tests/wide_{n:02}.rs"), "//! Gate map: covers cl::cl, app::posting.\n#[test]\nfn t() {}\n");
    }
    t.write("crates/app/tests/framed.rs", "//! Gate map: covers cl::cl::frame.\n#[test]\nfn t() {}\n");
    t.write("crates/motion/tests/flow.rs", "//! Gate map: covers cl::cl.\n#[test]\nfn t() {}\n");
    for f in ["crates/cl/src/cl/frame.rs", "crates/cl/src/cl/path.rs", "crates/app/src/posting_x.rs", "crates/ui/src/lib.rs"] {
        t.write(f, "pub fn a() {}\n");
    }
    t
}

fn planned(root: &Path, changed: &[&str], wide: bool) -> Plan {
    let changed: Vec<String> = changed.iter().map(|f| (*f).to_string()).collect();
    let diff = Diff { changed: &changed, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
    let Ok(Quick::Plan(p)) = quick::plan_with(root, &diff, false, wide) else { panic!("{changed:?} did not plan") };
    p
}

fn has(p: &Plan, step: &str) -> bool {
    p.steps.iter().any(|s| s.name == step)
}

fn wide_steps(p: &Plan) -> usize {
    p.steps.iter().filter(|s| s.name.starts_with("app suites: wide_")).count()
}

/// The notes that say what does not run.
fn not_run(p: &Plan) -> Vec<&String> {
    p.notes.iter().filter(|n| n.contains("NOT RUN")).collect()
}

#[test]
fn a_shared_source_file_plans_by_gate_map_and_a_submodule_match_runs() {
    let t = tree("submodule", LIMIT + 5);
    let p = planned(&t.0, &["crates/cl/src/cl/frame.rs"], false);
    assert!(has(&p, "cl suites: lib") && has(&p, "app suites: framed"));
    assert_eq!(wide_steps(&p), 0);
    assert!(not_run(&p).is_empty(), "{:?}", p.notes);
    // Each crate uses the shared crates: the lint compiles all of them.
    let lint = p.steps.iter().find(|s| s.name.starts_with("clippy")).expect("the lint step");
    for c in crate::plan::CLIPPY {
        assert!(lint.args.iter().any(|a| *a == crate::plan::pkg(c)), "{c} is not in {:?}", lint.args);
    }
}

#[test]
fn a_wide_module_match_is_left_by_name_and_its_slow_binary_runs() {
    let t = tree("module", LIMIT + 5);
    let p = planned(&t.0, &["crates/cl/src/cl/path.rs"], false);
    assert_eq!(wide_steps(&p), 0);
    assert!(has(&p, "cl suites: lib") && has(&p, "motion suites: flow"), "the slow binary runs: main does not run it");
    let notes = not_run(&p);
    let group = notes.iter().find(|n| n.contains("cl::cl")).expect("the line of the group");
    assert!(group.contains(LEFT) && group.contains(&format!("{} suite(s)", LIMIT + 6)), "{group}");
    let names = notes.iter().find(|n| n.contains("together")).expect("the names");
    for n in 0..LIMIT + 5 {
        assert!(names.contains(&format!("app:wide_{n:02}")), "wide_{n:02} is not named: {names}");
    }
    assert!(names.contains("app:framed") && !names.contains("motion:flow"), "{names}");
    let all = planned(&t.0, &["crates/cl/src/cl/path.rs"], true);
    assert_eq!(wide_steps(&all), LIMIT + 5);
    assert!(has(&all, "motion suites: flow") && not_run(&all).is_empty());
}

/// With `framed` and the slow binary the module has exactly the limit, and all of it runs. One more is left.
#[test]
fn a_module_match_at_the_limit_runs() {
    let t = tree("limit", LIMIT - 2);
    let p = planned(&t.0, &["crates/cl/src/cl/path.rs"], false);
    assert_eq!(wide_steps(&p), LIMIT - 2);
    assert!(has(&p, "app suites: framed") && has(&p, "motion suites: flow"));
    assert!(not_run(&p).is_empty(), "{:?}", p.notes);
    let over = tree("over", LIMIT - 1);
    let p = planned(&over.0, &["crates/cl/src/cl/path.rs"], false);
    assert_eq!(wide_steps(&p), 0);
    assert!(!not_run(&p).is_empty());
}

#[test]
fn a_suite_with_a_reason_of_its_own_runs_and_is_not_named_as_left() {
    let t = tree("own", LIMIT + 5);
    let p = planned(&t.0, &["crates/cl/src/cl/path.rs", "crates/app/tests/wide_03.rs"], false);
    assert!(has(&p, "app suites: wide_03"), "a changed suite runs");
    assert_eq!(wide_steps(&p), 1);
    let names = not_run(&p).into_iter().find(|n| n.contains("together")).expect("the names");
    assert!(!names.contains("app:wide_03") && names.contains("app:wide_04"), "{names}");
}

#[test]
fn the_rule_of_8915_is_left_to_the_wide_plan() {
    let t = tree("posting", LIMIT + 5);
    let p = planned(&t.0, &["crates/app/src/posting_x.rs"], false);
    assert!(has(&p, "app suites: lib") && has(&p, crate::ui_readers::UI) && !has(&p, "ui suites: lib"));
    assert!(!has(&p, "app suites: framed"));
    let line = not_run(&p).into_iter().find(|n| n.contains("#8915")).expect("the line of the rule");
    assert!(line.contains("the whole UI lib suite"), "{line}");
    let all = planned(&t.0, &["crates/app/src/posting_x.rs"], true);
    assert!(has(&all, "app suites: framed") && has(&all, "ui suites: lib") && not_run(&all).is_empty());
}

/// The line with the count of the suites that no plan before the merge runs (#9699).
fn after(p: &Plan) -> Option<String> {
    let lines: Vec<_> = p.notes.iter().filter(|n| n.contains(AFTER)).collect();
    assert!(lines.len() < 2, "{lines:?}");
    lines.first().map(|n| n.trim().to_string())
}

/// The line for `rest` suites. The batch plan has the lib of each crate, `binaries` test binaries of the
/// fixture (less the slow one), and the bins and the doc tests of `ui`.
fn count_line(rest: usize, binaries: usize) -> Option<String> {
    let all = crate::plan::ALL_CRATES.len() + 2 + binaries;
    Some(format!("{AFTER}: {rest} of {all} suite(s) do not run as a whole in the PR plan or in the wide plan - a source file of geometry or cl selects by Gate map. They run on `main` after the merge (#9699)"))
}

/// A changed source file of `geometry` or `cl` gave the batch plan before #3557. Now the two plans say how many
/// of those suites run on `main` only, with the same count, and a group that the wide plan runs is not in it.
#[test]
fn the_suites_that_no_plan_before_the_merge_runs_are_counted() {
    let t = tree("after", LIMIT + 5);
    t.write("crates/geometry/src/geometry/feature.rs", "pub fn a() {}\n");
    t.write("crates/geometry/tests/contact.rs", "//! Gate map: covers geometry::geometry::feature.\n#[test]\nfn t() {}\n");
    // The binaries: `wide_00..`, `framed`, `contact`.
    let (crates, binaries) = (crate::plan::ALL_CRATES.len(), LIMIT + 7);
    for wide in [false, true] {
        // The lib of the crate and one suite run.
        let p = planned(&t.0, &["crates/geometry/src/geometry/feature.rs"], wide);
        assert!(has(&p, "geometry suites: lib") && has(&p, "geometry suites: contact"));
        assert_eq!(after(&p), count_line(crates + 2 + binaries - 2, binaries), "wide {wide}");
        assert!(not_run(&p).is_empty(), "the word of the Wide run rule: {:?}", p.notes);
        // The lib runs, and all but `contact` runs or is named as left.
        let p = planned(&t.0, &["crates/cl/src/cl/path.rs"], wide);
        assert_eq!(wide_steps(&p), if wide { LIMIT + 5 } else { 0 });
        assert_eq!(after(&p), count_line(crates - 1 + 2 + 1, binaries), "wide {wide}");
    }
}

#[test]
fn a_plan_with_all_suites_or_without_a_shared_file_has_no_count() {
    let t = tree("noafter", 3);
    let none = std::collections::BTreeSet::new();
    let mut p = crate::plan::batch(&t.0);
    super::count_after_merge(&t.0, &mut p, Some(&none));
    assert_eq!(after(&p), None, "each suite runs");
    // The control: one suite less, and then the same suite named as left.
    p.steps.retain(|s| s.name != "app suites: framed");
    super::count_after_merge(&t.0, &mut p, Some(&["app suites: framed".to_string()].into()));
    assert_eq!(after(&p), None, "the wide plan runs it");
    super::count_after_merge(&t.0, &mut p, Some(&none));
    assert_eq!(after(&p), count_line(1, 4));
    for wide in [false, true] {
        assert_eq!(after(&planned(&t.0, &["crates/app/src/posting_x.rs"], wide)), None, "no file of a shared crate");
    }
}

/// A golden program below `crates/app/tests`, one suite that reads its folder, and `LIMIT + 5` that do not.
fn golden_tree(name: &str) -> Tree {
    let t = tree(name, LIMIT + 5);
    t.write("crates/app/tests/golden/nc/mach3/drill.nc", "%\n");
    t.write("crates/app/tests/golden/other/lost.nc", "%\n");
    t.write("crates/app/tests/mach3.rs", "//! Gate map: covers post::cnc.\nconst F: &str = \"tests/golden/nc/mach3/drill.nc\";\n#[test]\nfn t() {}\n");
    t
}

#[test]
fn a_changed_golden_file_runs_its_readers_and_leaves_the_other_suites_by_name() {
    let t = golden_tree("golden");
    let file = "crates/app/tests/golden/nc/mach3/drill.nc";
    let p = planned(&t.0, &[file], false);
    assert!(has(&p, "app suites: mach3") && has(&p, "app suites: lib"));
    assert_eq!(wide_steps(&p), 0);
    let line = not_run(&p).into_iter().find(|n| n.contains("a data file below crates/app/tests")).expect("the line of the group");
    assert!(line.contains(LEFT), "{line}");
    let names = not_run(&p).into_iter().find(|n| n.contains("together")).expect("the names");
    assert!(names.contains("app:wide_00") && !names.contains("app:mach3"), "{names}");
    assert_eq!(wide_steps(&planned(&t.0, &[file], true)), LIMIT + 5);
}

/// No suite names the folder of the file, so nothing says which suites read it. Shared test code is no data file.
#[test]
fn an_input_that_no_suite_names_runs_each_suite() {
    let t = golden_tree("unread");
    for file in ["crates/app/tests/golden/other/lost.nc", "crates/app/tests/common/mod.rs", "crates/app/Cargo.toml"] {
        let p = planned(&t.0, &[file], false);
        assert_eq!(wide_steps(&p), LIMIT + 5, "{file}");
        assert!(not_run(&p).is_empty(), "{file}: {:?}", p.notes);
    }
    // A read file next to it does not take the suites away.
    let both = planned(&t.0, &["crates/app/tests/golden/nc/mach3/drill.nc", "crates/app/tests/golden/other/lost.nc"], false);
    assert_eq!(wide_steps(&both), LIMIT + 5);
}

/// Rust code in a fixture folder is no data file: a suite can compile it, so each suite runs (#3557).
#[test]
fn rust_code_in_a_read_fixture_folder_runs_each_suite() {
    let t = tree("code", LIMIT + 5);
    t.write("crates/app/tests/fixtures/part.rs", "pub fn part() {}\n");
    t.write("crates/app/tests/fixtures/part.json", "{}\n");
    t.write("crates/app/tests/reads.rs", "//! Gate map: covers post::cnc.\nconst F: &str = \"tests/fixtures/part.json\";\n#[test]\nfn t() {}\n");
    let code = planned(&t.0, &["crates/app/tests/fixtures/part.rs"], false);
    assert_eq!(wide_steps(&code), LIMIT + 5);
    assert!(not_run(&code).is_empty(), "{:?}", code.notes);
    // The control: a data file of the same folder leaves them.
    assert_eq!(wide_steps(&planned(&t.0, &["crates/app/tests/fixtures/part.json"], false)), 0);
}

/// Only the source files of the shared crates select by Gate map: their other files keep the batch plan.
#[test]
fn a_shared_crate_outside_its_sources_keeps_the_batch_plan() {
    let t = tree("sharedtests", 1);
    t.write("crates/cl/tests/origin.rs", "#[test]\nfn t() {}\n");
    for file in ["crates/cl/tests/origin.rs", "crates/cl/Cargo.toml", "crates/geometry/tests/common/mod.rs"] {
        let changed = ["crates/cl/src/cl/frame.rs".to_string(), file.to_string()];
        let diff = Diff { changed: &changed, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
        for wide in [false, true] {
            assert_eq!(quick::plan_with(&t.0, &diff, false, wide), Ok(Quick::Batch(file.into())), "wide {wide}");
        }
    }
}

/// A source file of a shared crate that no Gate map names has no suite, so it keeps the batch plan, also with
/// `--wide` and next to a file that has suites. A crate root has no module name (review 6531676811).
#[test]
fn a_shared_source_file_without_a_suite_keeps_the_batch_plan() {
    let t = tree("nomap", LIMIT + 5);
    for f in ["crates/geometry/src/lost.rs", "crates/geometry/src/lost/deep.rs", "crates/cl/src/lib.rs"] {
        t.write(f, "pub fn a() {}\n");
        for changed in [vec![f.to_string()], vec!["crates/cl/src/cl/frame.rs".to_string(), f.to_string()]] {
            let diff = Diff { changed: &changed, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
            for wide in [false, true] {
                assert_eq!(quick::plan_with(&t.0, &diff, false, wide), Ok(Quick::Batch(f.into())), "wide {wide}");
            }
        }
    }
    // The control: one suite that names the module is enough.
    t.write("crates/geometry/tests/found.rs", "//! Gate map: covers geometry::lost.\n#[test]\nfn t() {}\n");
    assert!(has(&planned(&t.0, &["crates/geometry/src/lost/deep.rs"], false), "geometry suites: found"));
}

fn files_below(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("source directory").flatten() {
        if e.path().is_dir() { files_below(&e.path(), out) } else { out.push(e.path()) }
    }
}

/// Each source file of the shared crates on disk keeps its suites: one that a Gate map names has each of its
/// suites as a step or by name as left, and each other one gives the batch plan. So a new module cannot fall out.
#[test]
fn each_shared_source_file_on_disk_has_suites_or_the_batch_plan() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace");
    let maps = gate_maps(root).expect("gate maps");
    let (mut mapped, mut bare, mut suites) = (Vec::new(), Vec::new(), std::collections::BTreeSet::new());
    for d in crate::plan::SHARED {
        let mut files = Vec::new();
        files_below(&root.join("crates").join(d).join("src"), &mut files);
        assert!(files.len() > 5, "{d}: {} files", files.len());
        for f in files {
            let rel = f.strip_prefix(root).expect("below the workspace").to_string_lossy().replace('\\', "/");
            let named = named_by(root, &maps, &rel).expect("names");
            if named.is_empty() { bare.push(rel) } else { mapped.push(rel) }
            suites.extend(named);
        }
    }
    assert!(!mapped.is_empty() && bare.contains(&"crates/geometry/src/lib.rs".to_string()), "{bare:?}");
    assert_eq!(without_suites(root, &mapped), Ok(None));
    let files: Vec<&str> = mapped.iter().map(String::as_str).collect();
    for wide in [false, true] {
        let p = planned(root, &files, wide);
        let left = not_run(&p).into_iter().find(|n| n.contains("together")).cloned().unwrap_or_default();
        let left: Vec<&str> = left.split_whitespace().collect();
        assert!(!wide || left.is_empty(), "{left:?}");
        let lost: Vec<_> =
            suites.iter().filter(|k| !has(&p, &k.replacen(':', " suites: ", 1)) && !left.contains(&k.as_str())).collect();
        assert!(lost.is_empty(), "wide {wide}: no step and no line for {lost:?}");
    }
    // One file without a suite gives the batch plan, also next to the others.
    let mut both = mapped;
    both.push(bare[0].clone());
    let diff = Diff { changed: &both, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
    for wide in [false, true] {
        assert_eq!(quick::plan_with(root, &diff, false, wide), Ok(Quick::Batch(bare[0].clone())), "wide {wide}");
    }
}

/// The four pull requests of the issue, each with the kind of file that made its plan long: #3353 a source file of
/// `geometry`, #3363 a manifest, #2515 a post with its golden programs, #3472 turning code with a golden program.
#[test]
fn the_four_cases_of_the_issue_plan_as_ordered() {
    let t = golden_tree("cases");
    t.write("crates/geometry/src/geo2d.rs", "pub fn a() {}\n");
    t.write("crates/geometry/tests/planar.rs", "//! Gate map: covers geometry::geo2d.\n#[test]\nfn t() {}\n");
    t.write("crates/motion/src/turning/stock.rs", "pub fn a() {}\n");
    t.write("crates/app/tests/golden/nc/inch/fanuc-lathe/groove.nc", "%\n");
    t.write("crates/app/tests/lathe.rs", "//! Gate map: covers motion::turning (stock).\nconst D: &str = \"tests/golden/nc/inch\";\n#[test]\nfn t() {}\n");
    let golden = "crates/app/tests/golden/nc/mach3/drill.nc";
    let inch = "crates/app/tests/golden/nc/inch/fanuc-lathe/groove.nc";
    for (pr, files, must) in [
        ("#3353", vec!["crates/geometry/src/geo2d.rs"], "geometry suites: lib"),
        ("#2515", vec!["assets/posts/mach3.cps", golden], "app suites: mach3"),
        ("#3472", vec!["crates/motion/src/turning/stock.rs", inch], "app suites: lathe"),
    ] {
        let p = planned(&t.0, &files, false);
        assert!(has(&p, must), "{pr}: no {must}");
        assert_eq!(wide_steps(&p), 0, "{pr}");
    }
    let changed = ["Cargo.toml".to_string()];
    let diff = Diff { changed: &changed, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
    for wide in [false, true] {
        assert_eq!(quick::plan_with(&t.0, &diff, false, wide), Ok(Quick::Batch("Cargo.toml".into())), "#3363");
    }
}

#[test]
fn a_listed_example_suite_that_does_not_exist_is_named() {
    let t = tree("nosuite", 1);
    t.write("crates/app/tests/example_catalog.rs", "#[test]\nfn t() {}\n");
    let p = planned(&t.0, &["crates/post/src/cnc.rs"], false);
    assert!(has(&p, "app suites: example_catalog"));
    let lost: Vec<_> = p.notes.iter().filter(|n| n.contains("NO SUITE of this name")).collect();
    assert_eq!(lost.len(), crate::example_suites::SUITES.len() - 1, "{lost:?}");
    assert!(!lost.iter().any(|n| n.contains("app:example_catalog:")), "{lost:?}");
}

#[test]
fn wide_is_a_flag_of_the_quick_tier_only() {
    let args = |t: &str| t.split(' ').map(str::to_string).collect::<Vec<_>>();
    assert!(parse_gate(&args("quick --wide --base origin/main")).expect("quick --wide").wide);
    assert!(!parse_gate(&args("quick")).expect("quick").wide);
    assert!(parse_gate(&args("batch --wide")).expect_err("batch has no limit").contains("quick tier only"));
}
