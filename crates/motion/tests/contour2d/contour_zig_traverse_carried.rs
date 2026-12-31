//! #8647 pins: on the bore side, where the zig-zag or the fed stand-in
//! takes a lower level instead of the straight chord, no chord cuts the
//! core away, so it stands at the carried stock's top. No rapid crosses it
//! under that top (#8840, `ContourParams::carried_hop`): not the traverse
//! to the lead-in's start of the zig-zag or of the stand-in, and not a
//! tabbed level's below them. Each pin reads every move on a height grid of
//! the stock that starts at the carried top (a feed's disc lowers it): the
//! deepest stock that a rapid meets, and the deepest axial engagement of a
//! feed or a plunge.
//! The pins continue in `contour_zig_traverse_lifted`,
//! `contour_zig_traverse_rings` and `contour_zig_traverse_tabs`, on this
//! file's grid and cases.
//!
//! Gate map (#8647): covers camcraft_motion::machining2d
//! (contour_step, start_plane, contour_params, tab_leads).
//! Provenance: our own height-grid reading of the path; the inputs are
//! cases of a seeded probe of the issue's class; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

pub(super) const PITCH: f64 = 0.2;
pub(super) const INSET: f64 = 0.05;
/// How deep a rapid may graze the grid (its cells sit on a 0.2 mm pitch).
pub(super) const RAPID_SLACK: f64 = 0.02;

pub(super) struct Grid {
    pub(super) lo: f64,
    pub(super) n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new(lo: f64, hi: f64, top: f64) -> Self {
        let n = ((hi - lo) / PITCH).ceil() as usize + 1;
        Self { lo, n, h: vec![top; n * n] }
    }

    fn disc(&self, c: Point2, r: f64) -> Vec<usize> {
        let idx = |v: f64| ((v - self.lo) / PITCH).round().clamp(0.0, (self.n - 1) as f64) as usize;
        let mut out = Vec::new();
        for j in idx(c.y - r)..=idx(c.y + r) {
            for i in idx(c.x - r)..=idx(c.x + r) {
                let (x, y) = (self.lo + i as f64 * PITCH, self.lo + j as f64 * PITCH);
                if (x - c.x).hypot(y - c.y) <= r {
                    out.push(j * self.n + i);
                }
            }
        }
        out
    }

    fn meet(&mut self, c: Point2, z: f64, r: f64, cut: bool) -> f64 {
        let deep = self.disc(c, r - INSET).iter().map(|&k| self.h[k] - z).fold(0.0_f64, f64::max);
        if cut {
            for k in self.disc(c, r) {
                self.h[k] = self.h[k].min(z);
            }
        }
        deep
    }
}

/// `(deepest feed or plunge engagement, deepest stock a rapid meets, that rapid's index)`.
pub(super) fn read(tp: &Toolpath, r: f64, half: f64, top: f64) -> (f64, f64, usize) {
    let mut g = Grid::new(-half, half, top);
    let (mut feed, mut rapid, mut at) = (0.0_f64, 0.0_f64, usize::MAX);
    for (i, m) in tp.moves.iter().enumerate() {
        let is_rapid = m.kind == MoveKind::Rapid;
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let d = g.meet(c, a.z + (b.z - a.z) * t, r, !is_rapid);
                if is_rapid {
                    if d > rapid {
                        (rapid, at) = (d, i);
                    }
                } else {
                    feed = feed.max(d);
                }
            }
        }
    }
    (feed, rapid, at)
}

pub(super) fn square(h: f64) -> Region {
    let pts = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(pts.to_vec()).expect("loop")]).expect("region")
}

pub(super) fn circle(r: f64) -> Region {
    let pts = (0..64)
        .map(|k| {
            let t = f64::from(k) / 64.0 * std::f64::consts::TAU;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// A slot of half length `h` and radius `w` (a stadium along X).
pub(super) fn slot(h: f64, w: f64) -> Region {
    let mut v = Vec::new();
    for (cx, a0) in [(h, -std::f64::consts::FRAC_PI_2), (-h, std::f64::consts::FRAC_PI_2)] {
        for i in 0..=16 {
            let a = a0 + std::f64::consts::PI * f64::from(i) / 16.0;
            v.push(Point2::new(cx + w * a.cos(), w * a.sin()));
        }
    }
    Region::new(vec![Loop::new(v).expect("loop")]).expect("region")
}

/// The probe's inside contour: carried stock, a Retract level link and a
/// Ramp transition at `ramp_angle`.
pub(super) struct Case {
    pub(super) tool: f64,
    pub(super) top: f64,
    pub(super) step: f64,
    pub(super) depth: f64,
    pub(super) material: f64,
    pub(super) retract: f64,
    pub(super) clearance: f64,
    pub(super) entry: Entry3D,
    pub(super) ramp_angle: f64,
    pub(super) ramp_max_len: f64,
    pub(super) plunge_height: f64,
    pub(super) overlap: f64,
    pub(super) lead: Lead,
    pub(super) tabs: bool,
    pub(super) stock_to_leave: f64,
    pub(super) helix_radius: f64,
    pub(super) pass: Link,
}

impl Case {
    pub(super) fn params(&self) -> ContourParams {
        let mut links = Links { level: Link::Retract, pass: self.pass, ..Links::PLANAR };
        links.transition = Some(Entry3D::Ramp);
        links.ramp_angle = self.ramp_angle;
        let a = &mut links.approach;
        a.center_cutting = true;
        a.material_top = Some(self.material);
        a.ramp_max_len = self.ramp_max_len;
        a.plunge_height = self.plunge_height;
        a.overlap = self.overlap;
        ContourParams {
            tool_diameter: self.tool,
            stock_to_leave: self.stock_to_leave,
            clearance_z: self.clearance,
            retract_z: self.retract,
            top_z: self.top,
            bottom_z: self.top - self.depth,
            stepdown: self.step,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            side: Side::Inside,
            lead: self.lead,
            tolerance: 0.01,
            tab_count: if self.tabs { 2 } else { 0 },
            tab_width: 4.0,
            tab_height: 1.0f64.min(self.depth * 0.5),
            entry: self.entry,
            helix_radius: self.helix_radius,
            blend_turns: false,
            blend_radius: None,
            links,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        }
    }
}

/// A square bore of half side `h` with a round island of radius `r` at
/// `(cx, cy)` (the probe's `island1`: 72 points, clockwise).
pub(super) fn island(h: f64, r: f64, cx: f64, cy: f64) -> Region {
    let outer = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let hole = (0..72)
        .rev()
        .map(|k| {
            let t = f64::from(k) / 72.0 * std::f64::consts::TAU;
            Point2::new(cx + r * t.cos(), cy + r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(outer).expect("outer"), Loop::new(hole).expect("island")]).expect("region")
}

/// The deepest stock each move meets (rapids) or engages (feeds), by index.
pub(super) fn per_move(tp: &Toolpath, r: f64, half: f64, top: f64) -> Vec<f64> {
    let mut g = Grid::new(-half, half, top);
    tp.moves
        .iter()
        .map(|m| {
            let is_rapid = m.kind == MoveKind::Rapid;
            let mut deep = 0.0_f64;
            for (a, b) in m.segments3(0.01) {
                let steps = ((b.x - a.x).hypot(b.y - a.y) / PITCH).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    let t = s as f64 / steps as f64;
                    let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    deep = deep.max(g.meet(c, a.z + (b.z - a.z) * t, r, !is_rapid));
                }
            }
            deep
        })
        .collect()
}

/// The horizontal rapids under clearance that end over `to` (within
/// 1 um): `(index, Z)` of each, after the first cut.
pub(super) fn traverses_to(tp: &Toolpath, to: Point2, clearance: f64) -> Vec<(usize, f64)> {
    let cut = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(tp.moves.len());
    tp.moves
        .iter()
        .enumerate()
        .skip(cut)
        .filter(|(_, m)| {
            m.kind == MoveKind::Rapid
                && (m.to.z - m.from.z).abs() < 1e-9
                && m.to.z < clearance - 1e-9
                && (m.to.x - to.x).hypot(m.to.y - to.y) < 1e-3
                && (m.from.x - to.x).hypot(m.from.y - to.y) > 1e-3
        })
        .map(|(i, m)| (i, m.to.z))
        .collect()
}

/// A square bore, D2, transition 25 deg, the retract plane 7.7 mm under
/// the carried top. Each lower level's chord meets the core, so the fed
/// stand-in and the zig-zag on the lead-in take it; their traverse from
/// the ring's end to the lead-in's start crossed the core at the retract
/// plane before #8840, 7.72 mm into the carried stock.
#[test]
fn the_zig_zag_traverse_never_crosses_the_carried_core() {
    let c = Case {
        tool: 2.0,
        top: 28.24176356526127,
        step: 1.3809737592075289,
        depth: 4.719401705240623,
        material: 36.2080492407296,
        retract: 28.487760259345794,
        clearance: 39.267455886327724,
        entry: Entry3D::Ramp,
        ramp_angle: 25.0,
        ramp_max_len: 0.0,
        plunge_height: 1.0,
        overlap: 1.0,
        lead: Lead::Arc { radius: 2.493666672923686 },
        tabs: false,
        stock_to_leave: 0.5,
        helix_radius: 2.6140604899467768,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&square(20.224321714865503), &p).expect("the contour posts");
    let (feed, rapid, at) = read(&tp, c.tool / 2.0, 40.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
    // #8398 holds: no lower level feeds across the core (the first level's
    // ring meets the carried stock over the top of the cut, 9.35 mm).
    assert!(feed <= 9.4, "a feed engages {feed:.3} mm");
}

/// A tabbed circle bore, D6: the untabbed levels zig-zag on the lead-in,
/// so the core still stands at the carried top when the tabbed levels
/// come. Their axial dive at the lead-in's start traversed to it at the
/// retract plane before #8840, 5.39 mm into that stock.
#[test]
fn a_tabbed_level_after_a_zig_zag_traverses_over_the_carried_core() {
    let c = Case {
        tool: 6.0,
        top: 19.62722897999772,
        step: 1.6279199520092447,
        depth: 3.2496102512401968,
        material: 26.159148669415213,
        retract: 20.770506852615082,
        clearance: 33.98219037479269,
        entry: Entry3D::Ramp,
        ramp_angle: 15.0,
        ramp_max_len: 26.771216929039383,
        plunge_height: 1.0,
        overlap: 3.0,
        lead: Lead::Tangential { radius: 2.7217506145878216 },
        tabs: true,
        stock_to_leave: 0.5,
        helix_radius: 1.6249748354285352,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&circle(15.589288079139779), &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}

/// A tabbed circle bore, D6, Plunge entry, transition 15 deg: the whole
/// levels zig-zag on the lead-in, so no chord opens the core. Under #8425
/// alone the tabbed level's lead-out arc left the ring into that core and
/// fed 15.19 mm deep (the parent's worst: 3.69). #8369 drops a tabbed
/// level's lead-out under whole levels, named: the tool lifts off the wall.
#[test]
fn a_tabbed_lead_out_never_feeds_into_the_core_a_zig_zag_left() {
    let c = Case {
        tool: 6.0,
        top: 15.444583260444142,
        step: 0.9271937720706017,
        depth: 14.242160021611532,
        material: 16.724778071409023,
        retract: 20.664950033897167,
        clearance: 26.123197199566473,
        entry: Entry3D::Plunge,
        ramp_angle: 15.0,
        ramp_max_len: 0.0,
        plunge_height: 0.5,
        overlap: 1.0,
        lead: Lead::Arc { radius: 1.7007605274406916 },
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 0.6087195483955716,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&circle(9.983970076021496), &p).expect("the contour posts");
    let (feed, rapid, at) = read(&tp, c.tool / 2.0, 25.0, c.material);
    assert!(feed <= 3.7, "a feed engages {feed:.3} mm (the parent's worst: 3.69)");
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
    assert!(tp.notes.iter().any(|n| n.starts_with("tabs: the tabbed levels have no lead-out")), "the tabbed lead-out is dropped by name: {:?}", tp.notes);
}
