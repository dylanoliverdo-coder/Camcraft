//! #7409: Rotary Guided's radial stock to leave at the kernel: every
//! ball centre stands `r + s` off the cylinder, swept between moves,
//! and 0 is `rotary_guided` itself, move for move and note for note.
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::multiaxis::{rotary_guided_leave, AxisControl};

use super::parts::*;

fn guided(s: Option<f64>) -> Toolpath {
    let (facets, tool) = (cylinder(), ball(4.0));
    let p = params(&tool, Some(2.0));
    let guide = [helix(10.0, 80.0, 0.0, 40.0)];
    match s {
        None => plan(&guide, &facets, &p),
        Some(s) => rotary_guided_leave(&guide, &facets, &stated_axis(), &p, &AxisControl::default(), s),
    }
    .expect("the cylinder plans")
}

#[test]
fn zero_is_rotary_guided_itself() {
    assert_eq!(guided(Some(0.0)), guided(None));
}

#[test]
fn the_ball_keeps_the_allowance_on_the_cylinder() {
    let (s, r) = (0.4, 2.0);
    let path = guided(Some(s));
    let gaps = crate::leave::centre_gaps(&path, &cylinder(), r);
    let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(low >= r + s - 1e-6, "the swept ball comes {:.6} mm off the part, inside the allowance", low - r);
    let on = gaps.iter().filter(|g| **g <= r + s + 0.05).count();
    assert!(gaps.len() > 20 && on * 2 > gaps.len(), "{on} of {} cut moves ride the offset skin", gaps.len());
}
