//! #6323: the Rotary Flow exit leaves the material at feed. The last
//! centre stands on the finished skin; a rapid straight out along the
//! radial crossed every millimetre of stock above it. The law, per
//! link style (Lift, the full-band Spiral, the lap+link SpiralLap):
//! with a stock stated the exit feeds out to the stock's radius plus
//! a tool diameter and rapids from there to clearance; with none it
//! feeds all the way to clearance and never rapids out.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_over,
//! rotary_flow_emit's exit) on this crate's own fixtures.
//!
//! Provenance: radial retract at feed before the traverse is general
//! machining practice; our own fixtures, no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::multiaxis::{rotary_flow, rotary_flow_over, AxisControl, RotaryLinkStyle};

use crate::fixture::*;

/// The proud stock's radius over the r8 band (the clearance is 14).
const STOCK_R: f64 = 10.0;
/// The ball's radius (`ball(2.0)`).
const BALL_R: f64 = 1.0;

const STYLES: [RotaryLinkStyle; 3] = [RotaryLinkStyle::Lift, RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap];

fn band(style: RotaryLinkStyle, stock: Option<f64>) -> Toolpath {
    let facets = prism(12, R_ROOT, 0.0, 4.0);
    let chains = vec![ring(12, R_ROOT, 0.0), ring(12, R_ROOT, 4.0)];
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.link_style = style;
    let path = match stock {
        Some(s) => {
            let block = prism(48, s, -1.0, 5.0);
            rotary_flow_over(&chains, &facets, Some(&block), &stated_axis(), &q, &AxisControl::default())
        }
        None => rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()),
    };
    let path = path.unwrap_or_else(|e| panic!("{style:?}: the band generates: {e}"));
    no_gouge(&path, &facets, BALL_R);
    no_swept_gouge(&path, &facets, BALL_R);
    path
}

/// The ball centre's radius about the stated Z axis at move `i`'s end.
fn centre_r(path: &Toolpath, i: usize) -> f64 {
    let c = center_of(&path.moves[i], BALL_R).expect("every move states its pose");
    cyl(c).1
}

#[test]
fn the_exit_feeds_out_past_the_stated_stock_then_rapids_to_clearance() {
    for style in STYLES {
        let path = band(style, Some(STOCK_R));
        let n = path.moves.len();
        let (feed_out, rapid) = (&path.moves[n - 2], &path.moves[n - 1]);
        assert_eq!(feed_out.kind, MoveKind::Feed, "{style:?}: the exit leaves the stock at feed");
        assert_eq!(rapid.kind, MoveKind::Rapid, "{style:?}: the exit ends on its rapid");
        let out = centre_r(&path, n - 2);
        assert!(
            (out - (STOCK_R + 2.0 * BALL_R)).abs() < 1e-6,
            "{style:?}: the feed leaves the ball centre at {out:.4}, not stock {STOCK_R} + a tool diameter"
        );
        assert!((centre_r(&path, n - 1) - 14.0).abs() < 1e-6, "{style:?}: the rapid ends on clearance");
        // Every rapid of the program starts with the ball wholly
        // outside the stock: the opening pose, the hops (on the
        // clearance cylinder here) and the exit alike.
        for i in 1..n {
            if path.moves[i].kind == MoveKind::Rapid {
                let from = centre_r(&path, i - 1);
                assert!(from >= STOCK_R + BALL_R - 1e-9, "{style:?}: rapid {i} starts at centre radius {from:.4}");
            }
        }
    }
}

#[test]
fn with_no_stock_stated_the_exit_feeds_all_the_way_to_clearance() {
    for style in STYLES {
        let path = band(style, None);
        let last = path.moves.last().expect("moves");
        assert_eq!(last.kind, MoveKind::Feed, "{style:?}: an unknown stock is never rapided through");
        let out = centre_r(&path, path.moves.len() - 1);
        assert!((out - 14.0).abs() < 1e-6, "{style:?}: the exit feed ends on clearance, got {out:.4}");
    }
}

#[test]
fn a_stock_near_clearance_feeds_the_exit_to_clearance_and_stops() {
    // A stock whose radius plus a tool diameter stands past the
    // clearance cylinder: the feed stops on clearance (never past it),
    // and no rapid follows.
    let path = band(RotaryLinkStyle::Lift, Some(13.5));
    let last = path.moves.last().expect("moves");
    assert_eq!(last.kind, MoveKind::Feed, "the exit stays at feed to clearance");
    assert!((centre_r(&path, path.moves.len() - 1) - 14.0).abs() < 1e-6);
}
