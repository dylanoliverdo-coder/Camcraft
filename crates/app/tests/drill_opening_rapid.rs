//! #9651: the first motion of a deep-hole drill job is a rapid over the
//! hole on every mill and lathe post, or the post refuses with a reason.
//! The tests read the posted text. The shared fixtures (the post lists, the
//! world builders, the matrix runner) live in `support.rs`, the G-code word
//! readers and the law of #690 in `words.rs`, the Klartext row's machine
//! and job fixtures in `klartext.rs`; each file of the suite stays under
//! the 400-line law.
//!
//! A drill chain is seeded on the first hole at `clearance.max(r_z)`. With
//! the clearance at or below the R plane the seed already stands on the R
//! plane, and the chain must open with a rapid there (#690's posted-program
//! law: the first motion after the tool call is a rapid, never a feed out
//! of the tool-change position).
//!
//! The rows that carry the job of issue #9651 itself set the deep-hole
//! GROUP (#4095): the app refuses the group on a lathe machine at its
//! command door, so that chain is built by the motion generator and dumped
//! straight to the posts the issue names (`MUST_WRITE`), and one row posts
//! the same group through the app's own path at heights a user can post.
//!
//! The Klartext row is the #9923 review fix: the native Heidenhain cycles
//! post on the qualified machine at every clearance - the opening rapid the
//! generator states at or below R is the cycle's own opening, never a
//! refusal of the hole chain. The last two rows are #10162: the matrix
//! comparison at R against over R (plain drill, deep with no group, tap), and
//! TinyG of the issue's case through the app's posting path.
//!
//! Provenance: our own tests over our own posts and stream format; the
//! posted-program law of #690.
//!
//! Gate map (M4.4): covers motion::drilling (the opening rapid),
//! cl::cycle, camcraft_post (every mill and lathe post), app::posting
//! (the app path and the post refusal).
//! Lane shape: seconds.

use camcraft_app::drilling::CycleChoice;
use camcraft_app::posting;
use camcraft_app::tools::Tool;

#[path = "drill_opening_rapid/support.rs"]
mod support;
#[path = "drill_opening_rapid/writers.rs"]
mod writers;
#[path = "drill_opening_rapid/words.rs"]
mod words;
#[path = "drill_opening_rapid/klartext.rs"]
mod klartext;
#[path = "drill_opening_rapid/tap.rs"]
mod tap;

use support::*;
use writers::*;
use words::*;
use klartext::post_klartext;
use tap::{tap_matrix, tap_tool};

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_mill_post() {
    let world = mill_world(STOCK_TOP);
    let rows = matrix(&world, MILL_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_lathe_post() {
    let world = lathe_world(STOCK_TOP);
    let rows = matrix(&world, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_below_r_opens_with_a_rapid_on_every_post() {
    let mill = mill_world(STOCK_TOP - 5.0);
    let rows = matrix(&mill, MILL_POSTS);
    assert_law(&rows);
    let lathe = lathe_world(STOCK_TOP - 5.0);
    let rows = matrix(&lathe, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_clearance_over_r_control_keeps_the_generators_own_approach() {
    let world = mill_world(STOCK_TOP + 10.0);
    let rows = matrix(&world, &["centroid-mill", "fanuc", "haas"]);
    assert_law(&rows);
    // Above R the fix must not touch the chain the generator states itself:
    // the posted program carries the tool to the clearance height and down
    // to the R plane - the real approach of this case, heights the at-R
    // programs never post. The chain itself (the first move is the
    // generator's own rapid from the clearance down to the R plane, no
    // seed rapid prepended) is pinned move for move by the motion tests in
    // crates/motion/src/drilling/tests_opening_rapid.rs.
    for (stem, row) in &rows {
        let program = match row {
            Ok((program, _)) => program,
            Err(e) => panic!("{stem}: the control post must run the job, it refused: {e}"),
        };
        assert!(
            moves_z_to(program, STOCK_TOP + 10.0),
            "{stem}: above R the posted program never carries the tool to the clearance \
             height - the generator's own approach is not kept (#9651)"
        );
        assert!(
            moves_z_to(program, STOCK_TOP),
            "{stem}: above R the posted program never carries the tool down to the R plane \
             - the generator's own approach is not kept (#9651)"
        );
    }
}

/// #9651 rework decision, point 3: the job of the issue with the deep-hole
/// group set. Every post the issue names must WRITE it - a refusal can no
/// longer turn this test green - and the job it writes must open with a
/// rapid over the hole, never a feed out of the tool-change position. On
/// `main` the chain has no opening rapid and five of the six posted a feed
/// first. Centroid mill is the exception on its first op: the generator's
/// known-position approach states a rapid there, and its feed-first
/// reading appears on the second op of a same-tool two-op job (the round-5
/// review's run, recorded in the decision file).
#[test]
fn the_deep_hole_group_job_is_written_with_a_rapid_first_by_every_post_the_issue_names() {
    let stream = issue_stream();
    assert!(
        !stream.contains("CYCLE"),
        "the dump passed a canned-cycle record to the posts; the group chain must travel as plain moves"
    );
    // One pass collects every post's verdict, so a red run on `main` names
    // each of the six instead of stopping at the first.
    let mut bad: Vec<String> = Vec::new();
    for stem in MUST_WRITE {
        match run_issue_post(stem, &stream) {
            Err(e) => bad.push(format!("{stem}: the post the issue names must write the job, it refused: {e}")),
            Ok((program, warnings)) => match first_motion(&program) {
                Some(line) if !opens_with_a_rapid(&line) => bad.push(format!(
                    "{stem}: the first motion of the group job is a feed, not a rapid (#690, #9651): \
                     {line} (warnings: {warnings:?})"
                )),
                Some(_) => {}
                None => bad.push(format!("{stem}: the post wrote no motion line:\n{program}")),
            },
        }
    }
    assert!(bad.is_empty(), "the posts the issue names must write the job with a rapid first:\n{}", bad.join("\n"));
}

/// #9651 rework decision, point 4: a job a user can post through the app's
/// own path - the group set, R 2 mm over the part's top, the clearance
/// 1 mm over it (over the stock top, so nothing is held). The post must
/// run, write its file, and open with the rapid.
#[test]
fn the_postable_grouped_deep_hole_opens_with_a_rapid_through_the_app_path() {
    let world = postable_world();
    let path = std::env::temp_dir().join(format!("camcraft_drill_9651_postable_{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&world, &path).expect("the job a user can post must post");
    assert!(path.exists(), "the posted file is written");
    let _ = std::fs::remove_file(&path);
    let line = first_motion(&posted.program).expect("the posted job carries a motion line");
    assert!(
        opens_with_a_rapid(&line),
        "the first motion of the postable group job is a feed, not a rapid (#690, #9651): {line}"
    );
}

/// #9923 review fix (round 5, both counted reviews): the native Heidenhain
/// cycles on the qualified machine - Fehlmann Picomax 55 (iTNC 530) with
/// the Heidenhain Klartext post. Every native cycle kind the post writes
/// (200 for the drill kinds, 207 for the rigid tap, 206 for the floating
/// tap) at the clearance over R (the control row), at R and below R: with
/// the clearance at or below R the chain opens with the zero-length rapid
/// the builder states at the seed, and the post consumes it as the opening
/// of the cycle. A job that posts cleanly over R never turns into the
/// refusal "the hole chain is not the motion of ..." at or below R.
#[test]
fn the_native_klartext_cycles_post_at_r_and_below_r_as_over_r() {
    // (label, cycle, tool, the dump's tool kind, the cycle word the program must write)
    type Row = (&'static str, CycleChoice, fn() -> Tool, &'static str, &'static str);
    let rows: [Row; 6] = [
        ("spot", CycleChoice::Spot, drill_tool, "drill", "CYCL DEF 200"),
        ("drill", CycleChoice::Drill, drill_tool, "drill", "CYCL DEF 200"),
        ("one-plunge peck", CycleChoice::Peck, drill_tool, "drill", "CYCL DEF 200"),
        ("one-plunge deep", CycleChoice::Deep, drill_tool, "drill", "CYCL DEF 200"),
        ("rigid tap", CycleChoice::Tap, tap_tool, "tap", "CYCL DEF 207"),
        ("floating tap", CycleChoice::FloatingTap, tap_tool, "tap", "CYCL DEF 206"),
    ];
    for (label, cycle, tool, kind, word) in rows {
        let tool = tool();
        // The control row: over R the job posts cleanly and writes its cycle.
        let over = post_klartext(cycle, &tool, kind, STOCK_TOP + 5.0)
            .unwrap_or_else(|e| panic!("{label}: the control row over R must post, it refused: {e}"));
        assert!(over.contains(word), "{label}: the control row over R never writes {word}:\n{over}");
        // At R and below R the same job: no refusal, the same cycle word.
        for clearance in [STOCK_TOP, STOCK_TOP - 5.0] {
            let under = post_klartext(cycle, &tool, kind, clearance).unwrap_or_else(|e| {
                panic!("{label} at clearance {clearance}: the post refused a job it posts cleanly over R: {e}")
            });
            assert!(
                under.contains(word),
                "{label} at clearance {clearance}: the program never writes {word}:\n{under}"
            );
        }
    }
}

/// #10162 point 3: the matrix of all posts compared at R against over R, for
/// a plain drill, the deep choice with no group and a tap - not one cycle
/// choice only. For every post, a job that posts over R also posts at R: the
/// opening rapid of #9923 never turns a job that posts cleanly into a
/// refusal at R. A row posts only when it is `Ok` with no warnings: a post
/// script refuses with `message()`, the engine returns `Ok` with a warning,
/// and the app refuses the program (`Refusal::by_warnings`) - reading `Ok`
/// alone hid that refusal, the #10202 review BLOCKER. The comparison is
/// stronger than `assert_law` (a refusal of any text satisfies that law): the
/// at-R row must post wherever the over-R row posts. Red with the old reading
/// (the chain before #9923): at R the chain then opened with the plunge, and
/// the posts that check the first cutting move (tinyg's `startXY`) refused the
/// job at R while it posted over R.
///
/// The row also names the posts that post each job over R (the pre-read fix,
/// the #10202 review SHOULD-FIX): the expected-writer list per job stands in
/// `support.rs`, and a post that leaves it - a later change makes it refuse
/// over R - fails here with the actual refusal text of every refusing post, so
/// no line of the suite can go green on a post that stopped writing the job.
/// The at-R rows carry the opening-rapid law of #690 (`assert_law`) as well.
///
/// The plain drill and the deep choice run the world route. The tap runs the
/// generator route (`tap_matrix`): the app's command door refuses a tap on
/// solid stock without a pilot hole (#5180, the tap gate), and the
/// comparison's world builds that stock - the same reason the issue's own
/// chain and the Klartext row go straight from `drilling::drill` to the
/// dump.
#[test]
fn every_post_that_posts_over_r_also_posts_at_r_for_drill_deep_and_tap() {
    let mut bad: Vec<String> = Vec::new();
    for (label, cycle) in [("plain drill", CycleChoice::Drill), ("deep, no group", CycleChoice::Deep)] {
        let over = matrix(&mill_world_cycle(STOCK_TOP + 10.0, cycle), MILL_POSTS);
        let at_r = matrix(&mill_world_cycle(STOCK_TOP, cycle), MILL_POSTS);
        collect_refusals(&mut bad, label, &over, &at_r);
        check_writers_over_r(&mut bad, label, &over);
        assert_law(&at_r);
    }
    let tap_over = tap_matrix(STOCK_TOP + 10.0, MILL_POSTS);
    let tap_at_r = tap_matrix(STOCK_TOP, MILL_POSTS);
    collect_refusals(&mut bad, "tap", &tap_over, &tap_at_r);
    check_writers_over_r(&mut bad, "tap", &tap_over);
    assert_law(&tap_at_r);
    assert!(
        bad.is_empty(),
        "a job that posts over R must post at R too (#9923, #10162 point 3):\n{}",
        bad.join("\n")
    );
}

/// One comparison of the point-3 matrix: every post whose over-R row posted
/// the job must post it at R too; a post that refuses both rows satisfies the
/// law. A row posts only when it is `Ok` with no warnings (`refusal`): a post
/// script refuses with `message()`, which the engine returns as `Ok` with a
/// warning, and the app then refuses the program (`Refusal::by_warnings`).
/// Reading `Ok` alone hid that refusal - the #10202 review BLOCKER.
fn collect_refusals(bad: &mut Vec<String>, label: &str, over: &[Row], at_r: &[Row]) {
    for ((stem_over, over_row), (stem_r, at_row)) in over.iter().zip(at_r.iter()) {
        debug_assert_eq!(stem_over, stem_r, "the two matrices list the same posts in the same order");
        if refusal(over_row).is_none()
            && let Some(e) = refusal(at_row)
        {
            bad.push(format!(
                "{stem_r} ({label}): the job posts over R but is refused at R - the \
                 opening rapid turned a clean job into a refusal (#9923): {e}"
            ));
        }
    }
}

/// One comparison of the point-3 matrix, the pre-read fix: the posts that
/// post over R are the expected list for the job, named in `support.rs`. A
/// row posts only when it is `Ok` with no warnings (`refusal`), so a post that
/// refuses the job with a warning is not on the list. A post that leaves the
/// list fails here with the actual refusal text of every refusing post, so a
/// post that stopped writing the job over R can no longer turn the suite green.
fn check_writers_over_r(bad: &mut Vec<String>, label: &str, over: &[Row]) {
    let expected = expected_writers_over_r(label);
    let wrote: Vec<&str> = over
        .iter()
        .filter(|(_, r)| refusal(r).is_none())
        .map(|(s, _)| s.as_str())
        .collect();
    if wrote != expected {
        let refused: Vec<String> = over
            .iter()
            .filter_map(|(s, r)| refusal(r).map(|text| format!("{s}: {text}")))
            .collect();
        bad.push(format!(
            "{label}: the posts that write over R are not the expected list\n  \
             wrote:    {wrote:?}\n  expected: {expected:?}\n  \
             refusals over R: {}",
            refused.join("; ")
        ));
    }
}

/// #10162 point 2 and the Tests row: TinyG on the EMCO VMC-200 - a machine
/// with a safe retract, the issue's case - through the app's own posting
/// path. At clearance = R = stock top the post writes the job; the EMCO's
/// safe retract lifts first (the program's first motion line), and the
/// chain's opening after the lift is the rapid of #9923 (`main` held it by
/// `startXY` ("the first cutting move must start above the stock"), which the
/// opening rapid bypasses, and the first-traverse law permits the traverse at
/// the stock-top height).
/// Under the stock top the same law refuses the post by name: a Drill is
/// read at its clearance (#9585, `crates/app/src/operation/first_traverse.rs`),
/// so a clearance under the stock top puts the first traverse under the
/// stock. The matrix route bypasses that law (the recorded open risk of the
/// redesign, the decision file), so this row reads the app path; the clamp
/// row of `crates/app/tests/first_traverse.rs` pins the same refusal shape.
#[test]
fn tinyg_posts_at_r_and_is_refused_under_the_stock_top() {
    // At R = stock top: the app path posts. The EMCO states a safe retract:
    // the program's first motion line is the machine's lift, before any move
    // of the chain. Reading that lift as the opening proved nothing - a lift
    // is always a rapid (the pre-read fix) - so the row reads past it: the
    // chain's own opening is the first motion line after the lift, and that
    // is the rapid of #690 and #9923.
    let at_r = tinyg_world(STOCK_TOP);
    let path = std::env::temp_dir().join(format!("camcraft_drill_10162_tinyg_{}_at_r.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&at_r, &path).expect("TinyG at clearance = R = stock top must post, it refused");
    assert!(path.exists(), "the posted file is written");
    let _ = std::fs::remove_file(&path);
    let motions: Vec<String> = posted
        .program
        .lines()
        .filter_map(stripped)
        .filter(|line| is_motion(line))
        .map(str::to_string)
        .collect();
    let lift = motions.first().expect("the TinyG program carries a motion line");
    assert!(
        opens_with_a_rapid(lift),
        "the EMCO safe-retract lift is a rapid (#9651): {lift}"
    );
    let opening = motions
        .get(1)
        .unwrap_or_else(|| panic!("the TinyG program carries no motion line after the safe-retract lift:\n{}", posted.program));
    assert!(
        opens_with_a_rapid(opening),
        "TinyG at clearance = R = stock top: the chain's opening after the safe-retract \
         lift is a feed, not a rapid (#690, #9651, #9923): {opening}"
    );
    // Under the stock top: the app's first-traverse law refuses the post,
    // and the refusal names the operation, the clearance and the stock top.
    let under = tinyg_world(STOCK_TOP - 5.0);
    let err =
        posting::post_setup_unwritten(&under).expect_err("TinyG under the stock top must be refused by name, it posted");
    for text in [
        "Deep Hole",
        "clearance height Z45.000",
        "under the stock top at Z50.000",
        "raise the clearance height above Z50.000",
    ] {
        assert!(err.contains(text), "{text}: {err}");
    }
}
