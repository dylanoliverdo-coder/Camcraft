//! Provenance: the shard rules of issue #3431 (`--list` union, command line bound, `timings.tsv` sums).

use std::collections::BTreeSet;

use crate::plan::{Plan, Step};
use crate::{lanes, select, shard};

fn heavy_step() -> Step {
    Step::new(
        "app heavy: shared_face_bodies_finish",
        &["test", "--release", "-j", "6", "-p", "camcraft-app", "--no-fail-fast", "--test", "shared_face_bodies_finish", "--", "--test-threads=6", "--skip", "known::red", "--ignored"],
        "",
    )
}

fn names(n: usize, len: usize) -> Vec<String> {
    (0..n).map(|i| format!("m{:03}::{}", i, "t".repeat(len))).collect()
}

#[test]
fn shards_cover_the_list_names_with_none_missing_or_repeated() {
    // 53 names over 8 shards: an uneven deal, each name in exactly one shard.
    let list = names(53, 12);
    let steps = shard::steps(&heavy_step(), &list, 8).expect("split");
    assert_eq!(steps.len(), 8);
    let mut all: Vec<String> = steps.iter().flat_map(|s| shard::names_of(s).to_vec()).collect();
    assert_eq!(all.len(), list.len(), "no name twice");
    all.sort();
    assert_eq!(all, list, "the union is the `--list` set");
    for (i, s) in steps.iter().enumerate() {
        assert_eq!(s.name, format!("app heavy: shared_face_bodies_finish [{}/8]", i + 1));
        // The step's own args stay in front; the names follow `--exact`.
        assert_eq!(s.args[..heavy_step().args.len()], heavy_step().args[..]);
        assert_eq!(s.args[heavy_step().args.len()], "--exact");
        assert!(!shard::names_of(s).is_empty());
    }
}

#[test]
fn verify_names_a_missing_a_repeated_and_an_unknown_test() {
    let list = names(4, 3);
    let good = shard::partition(&list, 2, shard::MAX_NAME_CHARS);
    assert!(shard::verify(&list, &good).is_ok());
    let mut missing = good.clone();
    let lost = missing[0].remove(0);
    let e = shard::verify(&list, &missing).expect_err("missing");
    assert!(e.contains(&format!("missing [{lost}]")), "{e}");
    let mut twice = good.clone();
    twice[1].push(good[0][0].clone());
    let e = shard::verify(&list, &twice).expect_err("repeated");
    assert!(e.contains(&format!("repeated [{}]", good[0][0])), "{e}");
    let mut unknown = good.clone();
    unknown[0].push("not::listed".into());
    let e = shard::verify(&list, &unknown).expect_err("unknown");
    assert!(e.contains("unknown [not::listed]"), "{e}");
    // A list that names a test twice cannot be covered exactly.
    let mut dup = list.clone();
    dup.push(list[0].clone());
    assert!(shard::verify(&dup, &shard::partition(&dup, 2, shard::MAX_NAME_CHARS)).is_err());
}

#[test]
fn each_shard_command_line_stays_under_the_name_limit() {
    // 1,200 names of 30 characters: about 37 KB, more than `camcraft-motion --lib` (35,086 characters).
    let list = names(1200, 24);
    assert!(shard::name_chars(&list) > 35_086);
    // Two shards are asked for; each would hold about 18.6 KB, so a third is made.
    let steps = shard::steps(&heavy_step(), &list, 2).expect("split");
    assert_eq!(steps.len(), 3);
    for s in &steps {
        assert!(shard::name_chars(shard::names_of(s)) <= shard::MAX_NAME_CHARS, "{}", s.name);
        let line: usize = s.args.iter().map(|a| a.len() + 1).sum();
        assert!(line < 16_384, "{} has a command line of {line} characters", s.name);
    }
    let all: BTreeSet<&String> = steps.iter().flat_map(shard::names_of).collect();
    assert_eq!(all.len(), 1200);
    // The limit is a parameter: a small limit gives more shards, never an empty or a lost one.
    let small = shard::partition(&list, 2, 400);
    assert!(small.iter().all(|s| !s.is_empty() && shard::name_chars(s) <= 400));
    assert!(shard::verify(&list, &small).is_ok());
    // A single name over the limit stays alone; the deal ends.
    let long = vec!["a".repeat(50), "b".repeat(50)];
    assert_eq!(shard::partition(&long, 1, 10).len(), 2);
}

#[test]
fn shard_count_follows_the_tests_the_lanes_and_the_time() {
    assert_eq!(shard::count(3, 8, 600), 3, "few tests: one in each shard");
    assert_eq!(shard::count(100, 8, 600), 8, "no more shards than lanes");
    assert_eq!(shard::count(100, 8, 120), 4, "no shard under SHARD_SECS");
    assert_eq!(shard::count(100, 8, 31), 2);
    assert_eq!(shard::count(100, 1, 600), 1, "one lane: no split");
    assert_eq!(shard::count(1, 8, 600), 1, "one test: no split");
    let three = shard::steps(&heavy_step(), &names(3, 5), shard::count(3, 8, 600)).expect("split");
    assert!(three.iter().all(|s| shard::names_of(s).len() == 1));
    assert!(shard::steps(&heavy_step(), &names(9, 5), 1).expect("whole").is_empty());
    assert!(shard::steps(&heavy_step(), &names(1, 5), 4).expect("whole").is_empty());
}

#[test]
fn timings_of_shards_sum_to_the_base_step() {
    let text = "70\tapp heavy: shared_face_bodies_finish [1/3]\n80\tapp heavy: shared_face_bodies_finish [2/3]\n\
                15\tapp heavy: shared_face_bodies_finish [3/3]\n40\tmotion heavy: lib\n9\tnot a shard [x/3]\n";
    let hist = lanes::parse_timings(text);
    // The base step stays over LONG_SECS, so the next run splits it again.
    assert_eq!(hist.get("app heavy: shared_face_bodies_finish"), Some(&165));
    assert!(hist["app heavy: shared_face_bodies_finish"] >= shard::LONG_SECS);
    // Each shard keeps its own row: the queue orders the shards by them.
    assert_eq!(hist.get("app heavy: shared_face_bodies_finish [2/3]"), Some(&80));
    assert_eq!(hist.get("motion heavy: lib"), Some(&40));
    assert_eq!(hist.get("not a shard"), None);
    // A row of the base step itself is not changed by shard rows.
    let both = lanes::parse_timings("300\tx\n10\tx [1/2]\n10\tx [2/2]\n");
    assert_eq!(both.get("x"), Some(&300));
}

#[test]
fn shards_queue_longest_first_by_their_own_rows() {
    let hist = lanes::parse_timings("15\tapp heavy: a [1/3]\n80\tapp heavy: a [2/3]\n70\tapp heavy: a [3/3]\n60\tmotion heavy: lib\n");
    let list = names(3, 4);
    let mut steps = shard::steps(&Step::new("app heavy: a", &heavy_step().args.iter().map(String::as_str).collect::<Vec<_>>(), ""), &list, 3).expect("split");
    steps.push(Step::new("motion heavy: lib", &["test", "--release", "-p", "camcraft-motion", "--lib", "--", "--ignored"], ""));
    let sched = lanes::schedule(&steps, &hist);
    let order: Vec<&str> = sched.queue.iter().map(|&i| steps[i].name.as_str()).collect();
    assert_eq!(order, ["app heavy: a [2/3]", "app heavy: a [3/3]", "motion heavy: lib", "app heavy: a [1/3]"]);
}

#[test]
fn shard_names_keep_only_failed_and_the_isolated_key() {
    let base = heavy_step();
    let steps = shard::steps(&base, &names(4, 4), 2).expect("split");
    let s = &steps[0];
    assert_eq!(shard::base_of(&s.name), Some(("app heavy: shared_face_bodies_finish", 1, 2)));
    assert_eq!(shard::base_of("app heavy: lib"), None);
    assert_eq!(shard::base_of("x [0/2]"), None);
    assert_eq!(shard::base_of("x [3/2]"), None);
    // `--only "<step name>"` matches a shard name; the ISOLATED key is the key of the base step.
    assert!(select::name_matches(&s.name, "app heavy: shared_face_bodies_finish"));
    assert_eq!(lanes::target_key(s), lanes::target_key(&base));
    assert_eq!(lanes::alone(s), lanes::alone(&base));
    // `--failed`: the log of a red shard selects the base step of the plan.
    let log = crate::exec::log_name(7, &s.name);
    assert_eq!(log, "07-app_heavy_shared_face_bodies_finish_1_2_.log");
    let stems = select::failed_stems(&[(log, "test result: FAILED. 0 passed\n".to_string())]);
    assert_eq!(shard::base_stem(&stems[0]), Some("app_heavy_shared_face_bodies_finish"));
    let plan = Plan { notes: Vec::new(), steps: vec![base.clone(), Step::new("motion heavy: lib", &["test"], "")] };
    let picked = select::apply(plan, &[], Some(&stems)).expect("the base step");
    assert_eq!(picked.steps.len(), 1);
    assert_eq!(picked.steps[0].name, base.name);
    assert_eq!(shard::base_stem("kernel_suites"), None);
    assert_eq!(shard::base_stem("a_b_2_"), None);
}

#[test]
fn shard_rows_are_one_planned_step_in_the_lane_and_wave_verdicts() {
    use crate::heavy_covers::{self, Cover, Trial};
    use crate::lane_split::Lane;
    use crate::verdict::{self, Record, Row};
    assert_eq!(shard::whole_steps(["build", "a [1/3]", "a [2/3]", "a [3/3]", "b"]), 3);
    assert_eq!(shard::whole_steps(["build", "a [1/3]", "a [3/3]"]), 1, "a step with a shard that did not run is not run");
    assert_eq!(shard::whole_steps(["a [1/2]", "a [1/2]"]), 0, "the same shard two times is not the step");
    // Wave record: 3 steps planned; the build and 3 shards of one step ran, the third step did not.
    let t = Trial { covers: vec![Cover { pr: 1, sha: "a".repeat(40) }], tree: "c".repeat(40), base: "main".into(), base_sha: "d".repeat(40) };
    let ok = |name: &str| (name.to_string(), true, 40, String::new());
    let stopped = vec![ok("heavy build (release --no-run)"), ok("app heavy: x [1/3]"), ok("app heavy: x [2/3]"), ok("app heavy: x [3/3]")];
    let text = heavy_covers::record(&t, 3, &stopped, 5.0, false);
    assert!(text.contains("counts: 3 planned, 2 ran, 4 ok, 0 failed\n"), "{text}");
    assert!(text.ends_with("verdict: INCOMPLETE\n"), "4 rows are not 3 steps: {text}");
    let mut all = stopped.clone();
    all.push(ok("motion heavy: lib"));
    assert!(heavy_covers::record(&t, 3, &all, 5.0, false).ends_with("verdict: PASS\n"));
    // Lane verdict: the same counts, read back from a lane record.
    let rows = |names: &[&str]| names.iter().map(|n| Row { ok: true, secs: 1, name: (*n).to_string(), note: String::new() }).collect::<Vec<_>>();
    let lane = |planned: usize, rows: Vec<Row>| Record { lane: Lane { index: 1, of: 1 }, runner: "wopr".into(), result: "green".into(), wall: 60, planned, rows, from: "lane-1".into() };
    let (text, good) = verdict::verdict(&[lane(2, rows(&["debug build: app (--no-run)", "app suites: x [1/2]", "app suites: x [2/2]"]))], &[]);
    assert!(good && text.contains("| 2 of 2 |"), "{text}");
    let (text, good) = verdict::verdict(&[lane(3, rows(&["app suites: x [1/3]", "app suites: x [2/3]", "app suites: y"]))], &[]);
    assert!(!good && text.contains("ran 1 of 3 step(s)"), "{text}");
}

#[test]
fn list_output_gives_exact_names_and_refuses_a_bad_count() {
    // Macro-made tests (`band!`) have no `fn` line in the source; `--list` names them.
    let text = "    Finished `release` profile [optimized] target(s) in 0.31s\n     Running tests/shared_face_bodies_finish.rs (target/release/deps/x-1)\n\
                band_0::finish: test\nband_1::finish: test\nplain: test\n\n3 tests, 0 benchmarks\n";
    assert_eq!(shard::parse_list(text).expect("names"), ["band_0::finish", "band_1::finish", "plain"]);
    assert_eq!(shard::parse_list("one: test\n\n1 test, 0 benchmarks\n").expect("one"), ["one"]);
    let e = shard::parse_list("a: test\n\n2 tests, 0 benchmarks\n").expect_err("count");
    assert!(e.contains("names 1 test(s), its summary says 2"), "{e}");
    assert!(shard::parse_list("a: test\n").expect_err("no summary").contains("0 summary line(s)"));
    let two = shard::parse_list("a: test\n\n1 test, 0 benchmarks\nb: test\n\n1 test, 0 benchmarks\n").expect_err("two executables");
    assert!(two.contains("2 summary line(s)"), "{two}");
    // One test executable and then one with no tests: the first summary matches the names, but the list
    // still comes from two executables and is refused (review of PR #5040).
    let empty_second = shard::parse_list("a: test\n\n1 test, 0 benchmarks\n\n0 tests, 0 benchmarks\n").expect_err("second summary");
    assert!(empty_second.contains("2 summary line(s), not one"), "{empty_second}");
    assert!(shard::parse_list("a: test\nb: benchmark\n\n1 test, 1 benchmark\n").expect_err("bench").contains("benchmark"));
    assert!(shard::parse_list("a: test\na: test\n\n2 tests, 0 benchmarks\n").expect_err("twice").contains("twice"));
    assert!(shard::parse_list("error: could not compile `x`\n").is_err());
}

#[test]
fn only_a_plain_lib_or_test_target_step_is_split() {
    assert!(shard::eligible(&heavy_step()));
    assert!(shard::eligible(&Step::new("motion suites: lib", &["test", "-j", "6", "-p", "camcraft-motion", "--no-fail-fast", "--lib", "--", "--test-threads=6"], "")));
    let no = |name: &str, args: &[&str], dir: &str| assert!(!shard::eligible(&Step::new(name, args, dir)), "{name}");
    no("filter", &["test", "-p", "camcraft-ui", "--lib", "--", "--test-threads=6", "--ignored", "snapshot"], "");
    no("exact", &["test", "-p", "camcraft-app", "--lib", "--", "--exact", "a"], "");
    no("doc", &["test", "-p", "camcraft-app", "--doc", "--", "--test-threads=6"], "");
    no("bins", &["test", "-p", "camcraft-app", "--bins", "--", "--test-threads=6"], "");
    no("build", &["test", "-p", "camcraft-app", "--lib", "--no-run", "--"], "");
    no("no libtest args", &["test", "-p", "camcraft-app", "--lib"], "");
    no("clippy", &["clippy", "--lib", "--"], "");
    no("ui", &["test", "-p", "camcraft-ui", "--lib", "--", "--test-threads=6"], "ui");
    no("skip without a name", &["test", "-p", "camcraft-app", "--lib", "--", "--skip"], "");
    let mut known = heavy_step();
    known.expect_fail = Some(crate::known_fail::KnownFail {
        dir: "app".into(),
        target: "shared_face_bodies_finish".into(),
        test: "known::red".into(),
        issue: 1,
        file: "crates/app/tests/shared_face_bodies_finish.rs".into(),
        line: 1,
        reason: "x".into(),
    });
    assert!(!shard::eligible(&known));
    let mut site = heavy_step();
    site.site = Some(crate::site_step::Missing::Skip);
    assert!(!shard::eligible(&site));
    // A shard is not split again: its `--exact` is a filter of its own.
    let again = shard::steps(&heavy_step(), &names(4, 4), 2).expect("split");
    assert!(!shard::eligible(&again[0]));
}

#[test]
fn a_green_shard_that_did_not_run_a_name_is_found() {
    let list = vec!["a::one".to_string(), "a::two".to_string(), "b::boom".to_string(), "c::four".to_string()];
    let steps = shard::steps(&heavy_step(), &list, 2).expect("split");
    // Shard 1 holds a::one and b::boom; shard 2 holds a::two and c::four.
    let log = "running 2 tests\ntest a::one ... ok\ntest b::boom - should panic ... ok\n\ntest result: ok. 2 passed\n";
    assert!(shard::unrun(&steps[0], log).is_empty());
    let short = "running 1 test\ntest a::two ... ok\ntest c::four has been running for over 60 seconds\n\ntest result: ok. 1 passed\n";
    assert_eq!(shard::unrun(&steps[1], short), ["c::four"]);
    assert_eq!(shard::unrun(&steps[1], "running 0 tests\n\ntest result: ok. 0 passed\n"), ["a::two", "c::four"]);
    // The printed command names the first test and counts the others; the args that run are not changed.
    let mut args = shard::steps(&heavy_step(), &names(40, 4), 2).expect("split")[0].args.clone();
    args.push("--show-output".into());
    let line = shard::shown(&args);
    assert!(line.ends_with("--ignored --exact m000::tttt (+19 test names) --show-output"), "{line}");
    assert_eq!(shard::shown(&heavy_step().args), heavy_step().args.join(" "));
    // A step that is not a shard has no names to check.
    assert!(shard::names_of(&heavy_step()).is_empty());
    assert!(shard::unrun(&heavy_step(), "").is_empty());
}
