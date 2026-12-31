//! #6555 (S1b): pins of the stock at the start of one operation - each
//! grid is cut at most once, a refusal reads as unknown, and the
//! first-level law cuts nothing while the raw top is at the op's Top.

use super::*;
use crate::geo2d::Loop;
use std::cell::Cell;

/// A program ahead that counts its cuts; `fail` refuses each cut.
struct Counted {
    left: Cell<usize>,
    sure: Cell<usize>,
    fail: bool,
    z: f64,
}

impl Counted {
    fn new(z: f64, fail: bool) -> Self {
        Self { left: Cell::new(0), sure: Cell::new(0), fail, z }
    }

    fn grid(&self) -> Result<Dexel, String> {
        if self.fail {
            return Err("a posed op ahead".into());
        }
        Dexel::block(0.0, 0.0, 10.0, 10.0, self.z, 0.5).map_err(|e| e.to_string())
    }
}

impl ProgramAhead for Counted {
    fn left(&self) -> Result<Dexel, String> {
        self.left.set(self.left.get() + 1);
        self.grid()
    }

    fn sure(&self) -> Result<Dexel, String> {
        self.sure.set(self.sure.get() + 1);
        self.grid()
    }
}

fn square(x0: f64, x1: f64) -> Region {
    let pts = vec![Point2::new(x0, x0), Point2::new(x1, x0), Point2::new(x1, x1), Point2::new(x0, x1)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn cuts(s: &StockAtStart<Counted>) -> (usize, usize) {
    let p = s.ahead.as_ref().expect("a program ahead");
    (p.left.get(), p.sure.get())
}

#[test]
fn each_grid_is_cut_once_and_only_when_read() {
    let mut s = StockAtStart::new(Some(Counted::new(4.0, false)));
    assert_eq!(cuts(&s), (0, 0), "making the stock cuts nothing");
    assert_eq!(s.left().map(|d| d.stock_z), Some(4.0));
    assert!(s.left().is_some());
    assert_eq!(cuts(&s), (1, 0), "the left grid is cut once, the sure grid not at all");
    assert!(s.sure().is_some());
    assert!(s.sure().is_some());
    assert_eq!(cuts(&s), (1, 1));
}

#[test]
fn a_refused_program_is_unknown_and_is_not_cut_again() {
    let mut s = StockAtStart::new(Some(Counted::new(4.0, true)));
    assert!(s.left().is_none(), "a refusal is unknown, never air");
    assert!(s.left().is_none());
    assert_eq!(s.lowered_top(9.0, &square(2.0, 4.0)), None);
    assert_eq!(cuts(&s), (1, 0));
    let mut none = StockAtStart::<Counted>::new(None);
    assert!(none.left().is_none() && none.sure().is_none());
}

#[test]
fn a_yaw_reads_the_turned_copy_and_clearing_it_reads_the_setup_frame() {
    let origin = Point2::new(5.0, 5.0);
    let mut s = StockAtStart::new(Some(Counted::new(4.0, false)));
    let plain = s.left().cloned().expect("grid");
    s.set_yaw(origin, 0.3);
    let want = plain.rotated_z_conservative(origin, 0.3).expect("turned");
    let got = s.left().expect("turned grid");
    assert_eq!((got.x0.to_bits(), got.y0.to_bits(), got.nx, got.ny), (want.x0.to_bits(), want.y0.to_bits(), want.nx, want.ny));
    s.set_yaw(origin, 1.1);
    let want = plain.rotated_z_conservative(origin, 1.1).expect("turned");
    let got = s.left().expect("turned grid");
    assert_eq!((got.x0.to_bits(), got.y0.to_bits()), (want.x0.to_bits(), want.y0.to_bits()), "a new yaw turns again");
    s.clear_yaw();
    let back = s.left().expect("grid");
    assert_eq!((back.x0.to_bits(), back.nx), (plain.x0.to_bits(), plain.nx));
    assert_eq!(cuts(&s), (1, 0), "a yaw turns the grid already cut");
}

#[test]
fn the_first_level_law_reads_and_cuts_only_what_it_needs() {
    let tol = 1e-6;
    let read = Cell::new(0);
    let raw = |z: f64| {
        let read = &read;
        move || {
            read.set(read.get() + 1);
            Some(z)
        }
    };
    let never = |_: f64| -> Option<f64> { panic!("the program ahead must not be cut") };
    // No finite Top: the raw stock is not read.
    assert_eq!(first_level_top(None, raw(9.0), tol, never), None);
    assert_eq!(first_level_top(Some(f64::NAN), raw(9.0), tol, never), None);
    assert_eq!(read.get(), 0);
    // The raw top at the Top (within tol): nothing stands above, nothing is cut.
    assert_eq!(first_level_top(Some(9.0), raw(9.0 + tol / 2.0), tol, never), None);
    assert_eq!(read.get(), 1);
    // Unknown removal keeps the raw top.
    assert_eq!(first_level_top(Some(5.0), raw(9.0), tol, |_| None), Some(9.0));
    // A cut ahead lowers it, but never to the Top or under it.
    assert_eq!(first_level_top(Some(5.0), raw(9.0), tol, |r| Some(r.min(7.0))), Some(7.0));
    assert_eq!(first_level_top(Some(5.0), raw(9.0), tol, |_| Some(5.0)), None);
}

#[test]
fn carry_top_at_the_raw_top_cuts_nothing_and_over_it_lowers_once() {
    let region = square(2.0, 4.0);
    let mut s = StockAtStart::new(Some(Counted::new(6.0, false)));
    assert_eq!(s.carry_top(Some(9.0), || Some(9.0), &region, 1e-6), None);
    assert_eq!(cuts(&s), (0, 0), "Top at the raw top: 0 cuts");
    assert_eq!(s.carry_top(Some(5.0), || Some(9.0), &region, 1e-6), Some(6.0));
    assert_eq!(s.carry_top(Some(5.0), || Some(9.0), &region, 1e-6), Some(6.0));
    assert_eq!(s.lowered_top(5.5, &region), Some(5.5), "the raw top caps the grid");
    assert_eq!(cuts(&s), (1, 0));
}

#[test]
fn of_grids_reads_the_given_grids_and_cuts_nothing() {
    let g = Dexel::block(0.0, 0.0, 10.0, 10.0, 3.0, 0.5).expect("grid");
    let mut s = StockAtStart::<Counted>::of_grids(Some(g), None);
    assert_eq!(s.lowered_top(8.0, &square(2.0, 4.0)), Some(3.0));
    assert!(s.sure().is_none(), "a missing sure grid stays unknown");
    assert_eq!(s.lowered_top(8.0, &square(40.0, 44.0)), None, "no sampled cell is unknown");
}

#[test]
fn a_cell_with_no_verdict_makes_the_region_unknown() {
    let mut g = Dexel::block(0.0, 0.0, 10.0, 10.0, 3.0, 0.5).expect("grid");
    let k = g.col(Point2::new(3.0, 3.0)).expect("cell");
    g.set(k, f64::NAN);
    let cols = Columns::of_grid(&g);
    assert_eq!(region_top(&square(2.0, 4.0), &cols), None, "NaN is unknown, never air");
    assert_eq!(region_top(&square(6.0, 8.0), &cols), Some(3.0));
}
