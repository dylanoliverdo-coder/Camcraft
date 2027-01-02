//! #7667: the rotary verify reads a program's turns from
//! `cl::posted_words`, not from the posted text. This holds the two
//! together: on every built-in machine with two rotary axes a path that
//! turns three times round and back is posted, and the A and B words of the
//! text are the words of [`PostedWords`], block for block - or both refuse.
//!
//! Provenance: our own machine files, posts and streams.
//!
//! Gate map: covers cl::posted_words, post::tilt_chain (the prelude
//! `chainAngles`), post::dump, assets/posts/fanuc.cps,
//! assets/posts/doosan-dnm.cps, assets/machines.

use super::tilt_chain_joints::{read, POSTS};
use camcraft_post::cl::posted_words::PostedWords;
use camcraft_post::cl::{axis_to_angles, Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{parse_mch, tilt_chain, Machine, RotarySignConvention};
use camcraft_post::post::{cnc, dump, engine, machine::mirror, Dump};
use std::path::Path;

/// Three turns and back in steps of 15 degrees, each pose by its angle.
fn three_turns(axis: impl Fn(f64) -> [f64; 3]) -> Toolpath {
    let turn = (0..=72).chain((0..72).rev()).map(|k| axis(f64::from(k * 15).to_radians()));
    let mut from = None;
    let moves = turn.map(|a| {
        let to = Point3 { x: 60.0 * a[0], y: 60.0 * a[1], z: 60.0 * a[2] };
        let kind = if from.is_none() { MoveKind::Rapid } else { MoveKind::Feed };
        Move::new(kind, from.replace(to).unwrap_or(to), to, Some(500.0)).with_axis(a)
    });
    Toolpath::new(moves.collect())
}

/// About Y, on a cone of 30 degrees about Z and on one about Y.
fn paths() -> [(&'static str, Toolpath); 3] {
    let (s30, c30) = (0.5, 0.75f64.sqrt());
    [
        ("about Y", three_turns(|t| [t.sin(), 0.0, t.cos()])),
        ("a cone about Z", three_turns(|t| [s30 * t.cos(), s30 * t.sin(), c30])),
        ("a cone about Y", three_turns(|t| [s30 * t.sin(), c30, s30 * t.cos()])),
    ]
}

/// The words by the shared rule, a repeated pair once; None when refused.
fn stepped(m: &Machine, path: &Toolpath) -> Option<Vec<[f64; 2]>> {
    let chain = tilt_chain::of_machine(m);
    let mut words = PostedWords::new(&chain);
    let mut all = path.moves.iter().map(|m| words.step(axis_to_angles(m.axis.expect("stated")), m.kind != MoveKind::Rapid)).collect::<Option<Vec<_>>>()?;
    all.dedup();
    Some(all)
}

/// The A and B that hold after each line of `program` that states one.
fn posted(m: &Machine, program: &str) -> Vec<[f64; 2]> {
    let sign = |name: &str| {
        let axis = m.axes.iter().find(|a| a.name == name);
        if m.effective_sign_convention(axis) == RotarySignConvention::TableRh { -1.0 } else { 1.0 }
    };
    let sign = [sign("A"), sign("B")];
    let (mut at, mut all) = ([0.0; 2], Vec::new());
    for line in program.lines().filter(|l| !l.starts_with('(')) {
        let mut stated = false;
        for w in line.split_whitespace() {
            let Some(k) = ["A", "B"].iter().position(|l| w.starts_with(l)) else { continue };
            if let Ok(v) = w[1..].parse::<f64>() {
                at[k] = sign[k] * v + 0.0;
                stated = true;
            }
        }
        if stated && all.last() != Some(&at) {
            all.push(at);
        }
    }
    all
}

/// Post `path` with each G43.4 post and hold the text to the shared rule.
/// The Doosan post asks for the machine's brake codes before it turns.
/// Returns the words, None where both refuse.
fn agree(m: &Machine, what: &str, path: &Toolpath) -> Option<Vec<[f64; 2]>> {
    let want = stepped(m, path);
    let stream = cnc::serialize(&dump(path, &Dump { op_name: "turns", op_kind: "Rotary Contour", setup_name: "Setup 1", tool_kind: "ball", tool_number: 1, tool_name: "T1", rpm: 6000.0, clearance_z: 90.0, ..Dump::default() }));
    for cps in POSTS {
        let out = engine::run_with(&read(cps), &mirror(m), &stream, &serde_json::json!({ "Units": "mm", "rotaryBrake": true }));
        match (&want, out) {
            (Some(want), Ok(out)) => {
                assert!(out.warnings.is_empty(), "{cps}, {what}: {:?}", out.warnings);
                let got = posted(m, &out.program);
                assert!(got.windows(want.len()).any(|w| w == want), "{cps}, {what}:\nwords  {want:?}\nposted {got:?}");
            }
            (None, Err(_)) => {}
            (want, out) => panic!("{cps}, {what}: words {want:?}, posted {:?}", out.map(|o| o.warnings).map_err(|e| e.to_string())),
        }
    }
    want
}

fn widest_b(words: &[[f64; 2]]) -> f64 {
    words.windows(2).map(|w| (w[1][1] - w[0][1]).abs()).fold(0.0, f64::max)
}

#[test]
fn the_shared_words_are_the_posted_ones_on_every_built_in_pair() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let mut files: Vec<_> = std::fs::read_dir(dir).expect("machines").map(|e| e.expect("entry").file_name().into_string().expect("name")).filter(|n| n.ends_with(".mch")).collect();
    files.sort();
    let (mut pairs, mut others) = (Vec::new(), Vec::new());
    for f in files {
        let m = parse_mch(&read(&format!("assets/machines/{f}"))).unwrap_or_else(|e| panic!("{f}: {e}"));
        if m.axes.iter().filter(|a| a.rotary).count() < 2 {
            continue;
        }
        if tilt_chain::of_machine(&m).nest().is_none() {
            others.push(f);
            continue;
        }
        let posts = paths().map(|(what, path)| agree(&m, &format!("{f}, {what}"), &path));
        pairs.push((f, posts.map(|w| w.map(|w| w.iter().map(|w| w[1]).fold(0.0, f64::max).round()))));
    }
    // The highest B of each path: a new machine, or one that turns another
    // way round, has to be looked at here. On the tilt head B rides on A, so
    // a whole turn about Y is out of its reach, and on both cones B only
    // swings by the cone's 30 degrees.
    assert_eq!(pairs, [
        ("horizontal-ab-5axis-g550style.mch".to_owned(), [Some(1080.0), Some(30.0), Some(1080.0)]),
        ("tilthead.mch".to_owned(), [None, Some(30.0), Some(30.0)]),
    ]);
    // An A and a C: the verify reads the pose letters there.
    assert_eq!(others, ["ac-trunnion-mach4.mch"]);
}

#[test]
fn a_b_with_a_stated_travel_posts_the_jump_that_the_words_hold() {
    let mut m = parse_mch(&read("assets/machines/horizontal-ab-5axis-g550style.mch")).expect("parses");
    let [(what, path), ..] = paths();
    let on = agree(&m, what, &path).expect("posts");
    assert!((widest_b(&on) - 15.0).abs() < 0.01, "{on:?}");
    m.axes.iter_mut().filter(|a| a.name == "B").for_each(|a| a.travel = Some((-720.0, 720.0)));
    let jumps = agree(&m, what, &path).expect("posts");
    assert!((widest_b(&jumps) - 345.0).abs() < 0.01, "{jumps:?}");
}
