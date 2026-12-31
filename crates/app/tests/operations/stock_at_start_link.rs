//! #7370: a lower level read does not make the level link Auto stay down.
//! With one lead-out at the bottom only, the tool leaves the ring through
//! stock that no level cut. The pin measures the axial engagement of each
//! move on its own height grid.
//! Provenance: original synthetic boss (the fixture of `stock_at_start_lead`).
//! Gate map: covers app::operation (generate, top_stock::level_stock),
//! motion::machining2d (contour_stay_default).

use super::*;

#[path = "stock_at_start_arc.rs"]
mod arc;
#[path = "stock_at_start_picks.rs"]
mod picks;

/// A square stock to Z47, `n` cells of 0.5 mm wide, centred on the origin:
/// one height for each cell.
struct Heights {
    n: usize,
    z: Vec<f64>,
}

impl Heights {
    fn new(wide: usize) -> Self {
        let n = wide * 2;
        Self { n, z: vec![47.0; n * n] }
    }

    /// Cuts `path` with the R3 tool. The deepest axial engagement of each move.
    fn cut(&mut self, path: &ClPath) -> Vec<f64> {
        path.moves.iter().map(|m| {
            m.segments3(0.01).into_iter().map(|(a, b)| self.chord(a, b)).fold(0.0, f64::max)
        }).collect()
    }

    /// The steps follow XY only: an axial move is one bite, its whole depth.
    fn chord(&mut self, a: Point3, b: Point3) -> f64 {
        let steps = ((b.x - a.x).hypot(b.y - a.y) / 0.25).ceil().max(1.0) as usize;
        let (n, half) = (self.n, self.n as f64 * 0.25);
        let cell = |v: f64| (((v + half) / 0.5).floor().max(0.0) as usize).min(n);
        let mut deepest = 0.0_f64;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (x, y, z) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
            for iy in cell(y - 3.0)..(cell(y + 3.0) + 1).min(n) {
                for ix in cell(x - 3.0)..(cell(x + 3.0) + 1).min(n) {
                    let (cx, cy) = (0.25 - half + ix as f64 * 0.5, 0.25 - half + iy as f64 * 0.5);
                    let h = &mut self.z[iy * n + ix];
                    let d = (cx - x).hypot(cy - y);
                    if d <= 3.0 && *h > z {
                        // The steps leave a scallop of 0.003 mm at the rim:
                        // a cell there is cut, but it is no bite.
                        deepest = deepest.max(if d <= 2.99 { *h - z } else { 0.0 });
                        *h = z;
                    }
                }
            }
        }
        deepest
    }
}

/// A round boss, faced to Z36.5, with a band of 5 mm past the ring cleared
/// to Z36.5. The ring then cuts to Z26 with a stepdown of 4 mm, an 8 mm lead
/// and a ramp. Its levels start under Top, and no move cuts deeper than the
/// stepdown. The box of the path holds stock at Z47, 21 mm over the bottom:
/// more than the 15 mm of flute, so Auto lifts between the levels.
#[test]
fn a_lower_level_read_does_not_make_auto_stay_down() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", round_boss()));
    let wide = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    assert_eq!(catalog_tool(TOOL).flute_len, 15.0);
    let source = pocket_source(&world);
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    let ring = |leave: f64, shape: Lead, level: Link, ent: Entry3D, (top, bottom, step): (f64, f64, f64)| {
        let mut p = ring_params(leave, shape, level);
        if let OpParams::Contour { top_z, bottom_z, stepdown, entry, .. } = &mut p {
            (*top_z, *bottom_z, *stepdown, *entry) = (Height::fixed(top), Height::fixed(bottom), step, ent);
        }
        p
    };
    let clear = |leave: f64| ring(leave, Lead::None, Link::Clearance, Entry3D::Plunge, (47.0, 36.5, 20.0));
    let mut stock = Heights::new(100);
    stock.cut(&run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face));
    stock.cut(&run(&world, &mut history, "Clear", source.clone(), clear(0.0)));
    stock.cut(&run(&world, &mut history, "Clear5", source.clone(), clear(5.0)));
    let lead = Lead::Linear { length: 8.0 };
    let path = run(&world, &mut history, "Lead", source, ring(0.0, lead, Link::Auto, Entry3D::Ramp, (36.5, 26.0, 4.0)));
    assert_eq!(levels(&path), vec![32.5, 28.5, 26.0], "no level at Top: {:?}", path.notes);
    let depths = stock.cut(&path);
    for (k, (m, depth)) in path.moves.iter().zip(&depths).enumerate() {
        let allowed = if m.kind == MoveKind::Feed { 4.0 + 1e-6 } else { 0.0 };
        assert!(*depth <= allowed, "move {k} of {} cuts {depth:.3} mm deep: {m:?}", path.moves.len());
    }
    let deepest = depths.iter().copied().fold(0.0, f64::max);
    assert!(deepest > 3.9, "the first level cuts the whole stepdown: {deepest}");
    // The stock of the box is 21 mm over the bottom: more than the flute.
    // After the last cut of each level the tool lifts, and does not stay down.
    for z in levels(&path) {
        let at = |p: Point3| (p.z - z).abs() < 1e-6;
        let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed && at(m.from) && at(m.to)).expect("a cut at the level");
        let next = path.moves.get(last + 1).expect("a move after the level");
        assert!(next.kind == MoveKind::Rapid && next.to.z > z + 1.0, "no lift after the level Z{z}: {next:?}");
    }
    let rapids = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
    assert_eq!(rapids, 9, "three rapids for each level");
}

/// A 2D Adaptive plan has thousands of short moves. A round top D60 is
/// cleared to Top Z44 on R33: the corner of the plan's box (R42) stands at
/// Z47, off its sweep. The level at Top goes, and no note says that the
/// path was too long to read.
#[test]
fn a_long_adaptive_plan_reads_its_sweep() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", round_boss()));
    let wide = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let source = pocket_source(&world);
    let mut disc = circular(PassStart::Auto);
    if let OpParams::Circular { radius, top_z, bottom_z, .. } = &mut disc {
        (*radius, *top_z, *bottom_z) = (33.0, Height::fixed(47.0), Height::fixed(44.0));
    }
    run(&world, &mut history, "Disc", SrcRef::Entity("part".into()), disc);
    let mut params = adaptive(AdaptiveMethod::Spiral);
    if let OpParams::Adaptive2D { top_z, bottom_z, stepdown, optimal_load, entry, .. } = &mut params {
        *entry = Entry3D::Helix;
        (*top_z, *bottom_z, *stepdown, *optimal_load) = (Height::fixed(44.0), Height::fixed(36.0), 4.0, camcraft_app::load::DEFAULT_OPTIMAL_LOAD);
    }
    let path = run(&world, &mut history, "Adaptive", source, params);
    assert!(path.moves.len() > 4000, "a long plan: {} moves", path.moves.len());
    let at_top = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == 44.0 && m.to.z == 44.0).count();
    assert_eq!(at_top, 0, "no pass at Top Z44");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.from.z == 40.0 && m.to.z == 40.0), "the first level is Z40");
    assert!(no_note(&path.notes), "{:?}", path.notes);
    // A fitted arc is long and flat: its few chords stand near it.
    assert!(path.moves.iter().any(|m| m.arc.is_some()), "the plan holds fitted arcs");
}
