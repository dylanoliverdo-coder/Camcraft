//! #9373: a stock from a model has a narrow rib with a level top, Setup1 cuts
//! beside it, and Setup2 takes the stock. Where the rib stood between two grid
//! columns, a hop at Z29 went 1 mm deep through it with no finding, and the job
//! posted. The block is 80 x 80 mm with its top at Z28, and the rib stands to Z30.
//! The shank and the holder of the drill are as thin as the cutter.
//!
//! Provenance: the job of the issue, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9373): covers app::rest (across, round_rim, unseen), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock, SetStockSourceOnly,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The top of the block, and the bottom of it.
pub(super) const LAND: f64 = 28.0;

/// Something that stands on the block: x0, x1, y0, y1, top.
pub(super) type On = [f64; 5];

/// A pin with three sides and one triangle as its top, Z28 to Z30, 0.6 mm wide. It is a
/// shell of its own that goes 1 mm down into the block.
fn pin(at: (f64, f64)) -> Vec<Triangle> {
    pin_to(at, [30.0; 3])
}

/// The same pin with a height for each corner of its top.
pub(super) fn pin_to((x, y): (f64, f64), tops: [f64; 3]) -> Vec<Triangle> {
    let ring = [(-0.3, -0.25), (0.3, -0.25), (0.0, 0.3)];
    let p = |i: usize, z: f64| Point3::new(x + ring[i % 3].0, y + ring[i % 3].1, z);
    let low = LAND - 1.0;
    let mut t = vec![Triangle::new(p(0, tops[0]), p(1, tops[1]), p(2, tops[2])), Triangle::new(p(0, low), p(2, low), p(1, low))];
    t.extend((0..3).flat_map(|i| [Triangle::new(p(i, low), p(i + 1, low), p(i + 1, tops[(i + 1) % 3])), Triangle::new(p(i, low), p(i + 1, tops[(i + 1) % 3]), p(i, tops[i]))]));
    t
}

/// One closed solid: the block with `on` it. The tops of the grid of all edges are
/// joined by walls where they differ.
fn blank(on: &[On]) -> Mesh {
    let lines = |i: usize| {
        let mut v: Vec<f64> = on.iter().flat_map(|b| [b[i], b[i + 1]]).chain([-40.0, 40.0]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    let (xs, ys) = (lines(0), lines(2));
    let (nx, ny) = (xs.len() as i32 - 1, ys.len() as i32 - 1);
    let top = |i: i32, j: i32| {
        if i < 0 || j < 0 || i >= nx || j >= ny {
            return 0.0;
        }
        let (x, y) = ((xs[i as usize] + xs[i as usize + 1]) / 2.0, (ys[j as usize] + ys[j as usize + 1]) / 2.0);
        on.iter().filter(|b| x > b[0] && x < b[1] && y > b[2] && y < b[3]).map(|b| b[4]).fold(LAND, f64::max)
    };
    let mut heights: Vec<f64> = on.iter().map(|b| b[4]).chain([0.0, LAND]).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut t = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for i in 0..nx {
        for j in 0..ny {
            let (x0, x1, y0, y1) = (xs[i as usize], xs[i as usize + 1], ys[j as usize], ys[j as usize + 1]);
            let z = top(i, j);
            let p = Point3::new;
            quad(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z));
            quad(p(x0, y0, 0.0), p(x0, y1, 0.0), p(x1, y1, 0.0), p(x1, y0, 0.0));
            for (di, dj, a, b) in [(1, 0, (x1, y0), (x1, y1)), (-1, 0, (x0, y1), (x0, y0)), (0, 1, (x1, y1), (x0, y1)), (0, -1, (x0, y0), (x1, y0))] {
                // One wall for each step of height, so that no edge ends in a side.
                for w in heights.windows(2).filter(|w| w[0] >= top(i + di, j + dj) && w[1] <= z) {
                    quad(p(a.0, a.1, w[0]), p(b.0, b.1, w[0]), p(b.0, b.1, w[1]), p(a.0, a.1, w[1]));
                }
            }
        }
    }
    Mesh::from_facets(t)
}

pub(super) struct Job {
    pub(super) on: Vec<On>,
    /// The slots of Setup1: x, width, bottom.
    pub(super) cuts: Vec<(f64, f64, f64)>,
    pub(super) cutter: f64,
    pub(super) turn: [f64; 3],
    /// The places of the drill in a pattern folder, along Y.
    pub(super) copies: u32,
    /// The place of a [`pin`].
    pub(super) pin: Option<(f64, f64)>,
    /// One more closed shell of the stock.
    pub(super) shell: Vec<Triangle>,
    /// Setup2 cuts the boss at X15 to X25, Y0 to Y20 away, and the drill is in a Setup3
    /// that takes that stock.
    pub(super) third: bool,
    /// So many of the first `cuts` run with a bull mill.
    pub(super) bull: usize,
    /// The same for a ball mill, before the ones of the bull mill.
    pub(super) ball: usize,
    /// The place of a hole that the drill makes in Setup1, down to Z20: no cut of its
    /// point is a proof of air.
    pub(super) hole: Option<(f64, f64)>,
    /// The point angle of the drill; 180 is a flat end.
    pub(super) point: f64,
}

impl Job {
    pub(super) fn new(cutter: f64, on: &[On]) -> Self {
        Job { on: on.to_vec(), cuts: vec![(20.0, cutter, 10.0)], cutter, turn: [0.0; 3], copies: 1, pin: None, shell: Vec::new(), third: false, bull: 0, ball: 0, hole: None, point: 118.0 }
    }

    /// A drill that hops at `z` from `a` to `b` in Setup2: is the hop named as a rapid
    /// in stock, and is the post refused?
    pub(super) fn hop(&self, z: f64, a: Point2, b: Point2) -> (bool, bool) {
        let w = camcraft_app::world::new_world();
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("blank", Mesh::from_facets(blank(&self.on).facets.iter().copied().chain(self.pin.into_iter().flat_map(pin)).chain(self.shell.iter().copied()).collect())));
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
        h.execute(&w, SetStockSourceOnly::new(&w, true).expect("raw stock only"));
        let d = self.cutter;
        let thin = Tool { diameter: d, flute_len: 30.0, shank_d: d, shank_len: 30.0, holder_d: d, holder_len: 25.0, tip_angle: self.point, ..catalog_tool("DR-0600") };
        let mill = Tool { diameter: d, shank_d: d, ..long_mill() };
        for (name, tool) in [("Drill", thin), ("Bull", Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..mill.clone() }), ("Ball", Tool { kind: ToolKind::BallNose, corner_r: d / 2.0, ..mill.clone() }), ("Mill", mill)] {
            h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
        }
        h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
        for (i, (x, width, bottom)) in self.cuts.iter().enumerate() {
            let mut p = slot(*x, *width);
            let OpParams::Slot { a, b, bottom_z, top_z, floor_radius, .. } = &mut p else { panic!("a slot") };
            if i < self.ball {
                *floor_radius = d / 2.0;
            }
            *bottom_z = Height::fixed(*bottom);
            *top_z = Height::fixed(self.on.iter().map(|o| o[4]).fold(30.0, f64::max));
            if *bottom > 10.0 {
                // A slot that takes the whole length of the rib.
                (a.y, b.y) = (-50.0, 50.0);
            }
            let name = format!("Slot{}", i + 1);
            h.execute(&w, CreateOperation::new(&w, &name, if i < self.ball { "Ball" } else if i < self.ball + self.bull { "Bull" } else { "Mill" }, SrcRef::Stock, p).expect("slot"));
            h.execute(&w, GenerateOperation::new(&w, &name).expect("slot path"));
        }
        if let Some((x, y)) = self.hole {
            let mut p = drill(y, 34.0, d / 2.0);
            let OpParams::Drill { holes, top_z, .. } = &mut p else { panic!("a drill") };
            *top_z = Height::fixed(33.0);
            holes.truncate(1);
            (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(x, y), 33.0, 20.0);
            h.execute(&w, CreateOperation::new(&w, "Hole", "Drill", SrcRef::Stock, p).expect("hole"));
            h.execute(&w, GenerateOperation::new(&w, "Hole").expect("hole path"));
        }
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        if self.turn == [0.0; 3] {
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        } else {
            h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", self.turn).expect("turn"));
        }
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        if self.third {
            let (s, c) = self.turn[2].to_radians().sin_cos();
            let mut p = slot(20.0, self.cutter);
            let OpParams::Slot { a, b, .. } = &mut p else { panic!("a slot") };
            (*a, *b) = (Point2::new(c * 20.0, s * 20.0), Point2::new(c * 20.0 - s * 20.0, s * 20.0 + c * 20.0));
            h.execute(&w, CreateOperation::new(&w, "Boss", "Mill", SrcRef::Stock, p).expect("slot"));
            h.execute(&w, GenerateOperation::new(&w, "Boss").expect("slot path"));
            h.execute(&w, CreateSetup::new(&w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
            h.execute(&w, SetSetupStockSource::new(&w, "Setup3", StockSource::FromPrevious).expect("carry"));
            h.execute(&w, ActivateSetup::new(&w, Some("Setup3")).expect("activate"));
        }
        let mut params = drill(-30.0, z, 3.0);
        let OpParams::Drill { holes, top_z, clearance_z, .. } = &mut params else { panic!("a drill") };
        *top_z = Height::fixed(z);
        (holes[0].xy, holes[1].xy) = (a, b);
        if self.turn[0] != 0.0 {
            // The part stands on its edge, with its top at Z55: the holes stay over it, and
            // the first rapid is over the stock (#9330).
            *clearance_z = Height::fixed(60.0);
            holes.iter_mut().for_each(|h| (h.entry_z, h.floor_z) = (z - 1.0, z - 2.0));
        }
        h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        if self.copies > 1 {
            let row = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: self.copies, spacing: 4.0 };
            h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &["Drill1".to_owned()]).expect("folder"));
            // A folder of a later setup makes the paths before it stale (#9356).
            for i in 1..=self.cuts.len() {
                h.execute(&w, GenerateOperation::new(&w, &format!("Slot{i}")).expect("slot path again"));
            }
        }
        h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("drill path"));
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
        let far = |m: &camcraft_app::cl::Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 20.0 && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9;
        let at = tp.path.moves.iter().position(|m| m.kind == MoveKind::Rapid && far(m)).expect("the hop");
        (tp.warnings.contains(&Warning::RapidInStock { at }), posting::post_setup_unwritten(&w).is_err())
    }

    /// The hop of the issue, across the rib.
    pub(super) fn across(&self, z: f64) -> (bool, bool) {
        self.hop(z, Point2::new(-30.0, -30.0), Point2::new(30.0, -30.0))
    }
}

pub(super) const HELD: (bool, bool) = (true, true);
pub(super) const POSTS: (bool, bool) = (false, false);

fn rib(x: f64, width: f64) -> On {
    [x, x + width, -40.0, 40.0, 30.0]
}

/// Each place of the rib on the grid, the four places of the issue that posted
/// among them, and the hop over it.
#[test]
fn a_low_rapid_through_a_narrow_rib_is_held_at_each_place() {
    for (cutter, width) in [(12.0, 0.6), (6.0, 0.3), (12.0, 1.6)] {
        for step in 0..8 {
            let x = -0.4 + 0.125 * f64::from(step);
            assert_eq!(Job::new(cutter, &[rib(x, width)]).across(29.0), HELD, "{cutter} mm cutters, a rib of {width} mm at {x}");
        }
        assert_eq!(Job::new(cutter, &[rib(0.225, width)]).across(30.05), POSTS, "{cutter} mm cutters, {width} mm, over the rib");
    }
}

/// A wide boss of the same height, or a higher one, that Setup1 cuts away says
/// nothing about the rib.
#[test]
fn a_boss_that_was_cut_away_does_not_hide_the_rib() {
    for top in [30.0, 32.0] {
        let job = Job::new(12.0, &[rib(0.225, 0.6), [15.0, 25.0, 0.0, 20.0, top]]);
        assert_eq!(job.across(29.0), HELD, "a boss to Z{top}");
        assert_eq!(job.across(30.05), POSTS, "a boss to Z{top}, over the rib");
    }
}

/// What Setup1 took away is not in the box: the boss with no rib, and the rib itself.
/// A rib that is cut lower keeps the height that is left.
#[test]
fn a_rib_that_was_cut_away_is_not_held() {
    assert_eq!(Job::new(12.0, &[[15.0, 25.0, 0.0, 20.0, 30.0]]).across(29.0), POSTS, "the boss alone");
    let cut = |bottom: f64| Job { cuts: vec![(0.5, 12.0, bottom)], ..Job::new(12.0, &[rib(0.225, 0.6)]) };
    assert_eq!(cut(27.0).across(29.0), POSTS, "the rib and the block beside it");
    assert_eq!(cut(LAND).across(29.0), POSTS, "the rib alone");
    assert_eq!(cut(29.0).across(28.5), HELD, "1 mm of the rib is left");
    assert_eq!(cut(29.0).across(29.05), POSTS, "over what is left");
}

/// Setup2 is turned about Z by an angle that is no quarter turn: that turn keeps
/// the columns alone.
#[test]
fn a_narrow_rib_is_held_after_a_turn() {
    let turned = |deg: f64| Job { turn: [0.0, 0.0, deg], ..Job::new(12.0, &[rib(0.225, 0.6), [15.0, 25.0, 0.0, 20.0, 30.0]]) };
    for deg in [30.0, 90.0] {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
        let hop = |z: f64| turned(deg).hop(z, at(-25.0, -20.0), at(25.0, -20.0));
        assert_eq!(hop(29.0), HELD, "{deg} degrees");
        assert_eq!(hop(30.05), POSTS, "{deg} degrees, over the rib");
    }
}

/// The same turn, where Setup1 took the metal away: only what is left is in the box.
#[test]
fn a_boss_that_was_cut_away_is_not_held_after_a_turn() {
    let (s, c) = f64::to_radians(30.0).sin_cos();
    let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
    let hop = |on: &[On], z: f64| Job { turn: [0.0, 0.0, 30.0], ..Job::new(12.0, on) }.hop(z, at(-25.0, -20.0), at(25.0, -20.0));
    let boss = |top: f64| [15.0, 25.0, 0.0, 20.0, top];
    assert_eq!(hop(&[boss(30.0)], 29.0), POSTS, "the boss alone");
    assert_eq!(hop(&[rib(0.225, 0.6), boss(32.0)], 30.05), POSTS, "over the rib, under the top that the boss had");
    assert_eq!(hop(&[rib(0.225, 0.6), boss(32.0)], 29.0), HELD, "through the rib");
}

/// A known refusal on the safe side (#9398): what a turned setup cut off still counts as stock
/// in the setup after it. With no turn it does not, and a hop over the raw top is clear.
#[test]
fn a_cut_of_a_turned_setup_still_counts_as_stock() {
    let hop = |deg: f64, z: f64| {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
        let boss = [15.0, 25.0, 0.0, 20.0, 30.0];
        let job = Job { cuts: vec![(-20.0, 12.0, 10.0)], turn: [0.0, 0.0, deg], third: true, ..Job::new(12.0, &[boss]) };
        job.hop(z, at(-25.0, -20.0), at(25.0, -20.0))
    };
    assert_eq!(hop(0.0, 29.0), POSTS, "no turn: the boss is gone");
    assert_eq!(hop(30.0, 29.0), HELD, "30 degrees: the boss still counts");
    assert_eq!(hop(30.0, 30.05), POSTS, "30 degrees, over the raw top");
}

/// A pin in one cell, with one triangle as its top: the column before the turn has
/// it, and the columns after the turn can have their centres beside it.
#[test]
fn a_pin_over_an_old_centre_is_held_after_a_turn() {
    let (s, c) = f64::to_radians(30.0).sin_cos();
    let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
    // The first two were missed where the cells with a covered centre are not asked.
    for (x, y) in [(0.1, -19.4), (0.2, -19.4), (0.0, -20.0), (0.4, -19.7)] {
        let job = Job { turn: [0.0, 0.0, 30.0], pin: Some((x, y)), ..Job::new(12.0, &[]) };
        assert_eq!(job.hop(29.0, at(-25.0, -20.0), at(25.0, -20.0)), HELD, "a pin at {x}, {y}");
        assert_eq!(job.hop(30.05, at(-25.0, -20.0), at(25.0, -20.0)), POSTS, "a pin at {x}, {y}, over it");
    }
}

/// Setup2 stands the block on its edge: the rib is a fin on its -Y side then, and
/// the boss that Setup1 cut away stood there too.
#[test]
fn a_narrow_fin_on_a_side_is_held() {
    for step in 0..8 {
        let x = -0.4 + 0.125 * f64::from(step);
        let job = Job { turn: [90.0, 0.0, 0.0], ..Job::new(12.0, &[rib(x, 0.6), [15.0, 25.0, 0.0, 20.0, 30.0]]) };
        // The turn is about the middle of the two models, at Z15: the fin ends at Y-15.
        let along = |deep: f64| job.hop(40.0, Point2::new(-60.0, -21.0 + deep), Point2::new(60.0, -21.0 + deep));
        assert_eq!(along(1.0), HELD, "1 mm in the fin at {x}");
        assert_eq!(along(0.05), HELD, "0.05 mm in the fin at {x}");
        assert_eq!(along(-0.05), POSTS, "beside the fin at {x}");
    }
}

/// In a pattern folder the box is that of all copies: the rib is in it, and the boss
/// that Setup1 cut away is not.
#[test]
fn a_narrow_rib_is_held_for_the_copies_of_a_folder() {
    // Short enough that the slot takes it away at each copy.
    let boss = [15.0, 25.0, 5.0, 15.0, 30.0];
    let job = |on: &[On]| Job { copies: 2, ..Job::new(12.0, on) };
    assert_eq!(job(&[rib(0.225, 0.6), boss]).across(29.0), HELD);
    assert_eq!(job(&[rib(0.225, 0.6), boss]).across(30.05), POSTS, "over the rib");
    assert_eq!(job(&[boss]).across(29.0), POSTS, "the boss alone");
}
