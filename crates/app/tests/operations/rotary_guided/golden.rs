//! Rotary Guided's golden NC on the Tormach 770MX + microARC 4 (#6462),
//! the machine of `wrap_rotary_parallel_microarc4.nc`: the hand-change
//! bar's program through the PathPilot post. The kind emits the same
//! radial pose stream as Rotary Flow, so the post writes it with no new
//! code: wrapped A counting on (never back the long way), and the
//! turning feeds in inverse time. Regenerate an intended change with
//! `WRITE_GOLDEN=1`.
//!
//! The trig of the wrapped A rounds at the last place differently
//! across platforms (#2342), so motion A words may differ by one
//! 0.001-degree step and G93 F words by 0.2 %; every other word is
//! exact.

use camcraft_app::commands::{History, SelectPost};
use camcraft_app::schema::PostRef;

use super::MICROARC;
use crate::common::twisted_bar::{self, guided, hand_change};

const GOLDEN: &str = "crates/app/tests/golden/nc/tormach/rotary_guided_microarc4.nc";

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn num(t: &str) -> Option<f64> {
    t.get(1..).and_then(|s| s.parse().ok())
}

/// Equal but for the platform rounding of the wrapped A (see the head).
fn same(actual: &str, expected: &str) -> Result<(), String> {
    let (a, e): (Vec<_>, Vec<_>) = (actual.lines().collect(), expected.lines().collect());
    if a.len() != e.len() {
        return Err(format!("line count {} != {}", a.len(), e.len()));
    }
    let mut g93 = false;
    for (n, (got, want)) in a.iter().zip(&e).enumerate() {
        let (got, want): (Vec<_>, Vec<_>) = (got.split(' ').collect(), want.split(' ').collect());
        g93 = (g93 || got.contains(&"G93")) && !got.contains(&"G94");
        if got.len() != want.len() {
            return Err(format!("line {}: word count differs", n + 1));
        }
        let turning = got.iter().any(|w| w.starts_with('A')) && (got.contains(&"G0") || got.contains(&"G1"));
        for (g, w) in got.iter().zip(&want) {
            if g == w {
                continue;
            }
            let allow = match (g.chars().next(), num(g), num(w)) {
                (Some('A'), Some(_), Some(_)) if turning => 0.001,
                (Some('F'), Some(x), Some(y)) if g93 && turning && x > 0.0 && y > 0.0 => 0.002 * x.min(y),
                _ => return Err(format!("line {}: {g} != {w}", n + 1)),
            };
            if !matches!((num(g), num(w)), (Some(x), Some(y)) if (x - y).abs() <= allow + 1e-10) {
                return Err(format!("line {}: {g} != {w} (allowance {allow})", n + 1));
            }
        }
    }
    Ok(())
}

#[test]
fn the_guided_program_posts_to_its_microarc_golden() {
    let world = twisted_bar::world_on(0, hand_change, guided(0.0, None), MICROARC);
    twisted_bar::state_pivot(&world);
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    h.execute(&world, camcraft_app::commands::GenerateOperation::new(&world, "OP").expect("generate"));
    let out = std::env::temp_dir().join(format!("camcraft_rotary_guided_{}.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(&world, &out);
    let _ = std::fs::remove_file(&out);
    let nc = posted.unwrap_or_else(|e| panic!("the guided program posts: {e}")).program;
    let golden = repo(GOLDEN);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&golden, &nc).expect("write the golden");
    } else {
        let want = std::fs::read_to_string(&golden).expect("the golden");
        same(&nc, &want).unwrap_or_else(|why| panic!("{}: {why}; regenerate with WRITE_GOLDEN=1", golden.display()));
    }
    // A counts on: consecutive A words never jump the long way round.
    let mut last: Option<f64> = None;
    for l in nc.lines() {
        if let Some(a) = l.split(' ').find(|w| w.starts_with('A')).and_then(num) {
            if let Some(p) = last {
                assert!((a - p).abs() <= 180.0, "A unwrapped: {p} -> {a} at {l}");
            }
            last = Some(a);
        }
    }
    assert!(last.is_some(), "the program turns A");
}
