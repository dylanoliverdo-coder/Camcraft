//! #9590: a low rapid takes the cutter past the sharp corner of a leaning,
//! turned block in metal, between the stations and rim samples of #9376.
//! Provenance: our own synthetic 60 mm cube fixture; the job of the issue.

use camcraft_app::geometry::Mesh;
use camcraft_app::schema::Location;

use super::*;

/// Over every stock here so the first rapid is clear of the top.
const OVER: f64 = 200.0;

/// Quaternion for rotation `about_x` degrees about X, then `about_z` degrees about Z.
fn rot_xz(about_x: f64, about_z: f64) -> [f64; 4] {
    let ((sx, cx), (sz, cz)) = ((about_x.to_radians() * 0.5).sin_cos(), (about_z.to_radians() * 0.5).sin_cos());
    [cz * sx, sz * sx, sz * cx, cz * cx]
}

/// A 60 mm cube turned `about_x` degrees about X and then `about_z` degrees about Z,
/// lifted in Z so `corner.z - 20.0` stays well above the drill holes' `top_z`.
fn declared_cube(about_x: f64, about_z: f64) -> Doc {
    let at = Location { pos: Point3::new(0.0, 0.0, 50.0), rot: rot_xz(about_x, about_z) };
    let mut d = Doc::carrying(None, full(60.0, 60.0, 60.0), at);
    d.activate("Setup1");
    d
}

/// The stock of `d` as a raw `FromModel` blank (not the finished part).
fn raw_model(d: &Doc) -> Doc {
    let facets = camcraft_app::setup_stock::effective_stock_facets(&d.world, Some("Setup1")).expect("stock");
    let mesh = Mesh::from_facets(facets.to_vec());
    let mut out = Doc::carrying(Some(mesh), StockShape::FromModel { source: "blank".into() }, Location::default());
    out.activate("Setup1");
    let w = &out.world;
    out.history.execute(w, camcraft_app::commands::SetStockSourceOnly::new(w, true).expect("raw stock"));
    out
}

/// The corner of Setup1's stock that is farthest in +Y.
fn farthest_corner(d: &Doc) -> Point3 {
    let stock = camcraft_app::setup_stock::effective_stock_facets(&d.world, Some("Setup1")).expect("stock");
    stock
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a corner")
}

/// A Drill with two holes past both sides of the block, shifted by `shift` along X,
/// hopping at `tip` Z with the cutter `deep` mm past `edge_y` in Y.
fn hop_past_corner(
    d: &mut Doc,
    dia: f64,
    (edge_y, tip, deep, shift): (f64, f64, f64, f64),
) -> (Vec<Warning>, usize, Result<(), String>) {
    let w = &d.world;
    let r = dia * 0.5;
    let tool = Tool {
        diameter: dia,
        flute_len: 40.0,
        shank_d: dia,
        shank_len: 20.0,
        holder_d: dia,
        holder_len: 25.0,
        ..catalog_tool("DR-0600")
    };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, tip, r);
    if let OpParams::Drill { holes, clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(OVER);
        for (hole, x) in holes.iter_mut().zip([-80.0 + shift, 80.0 + shift]) {
            hole.xy = Point2::new(x, edge_y + r - deep);
        }
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 20.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let m = &tp.path.moves[link];
    assert!((m.from.z - tip).abs() < 1e-6 && (m.to.z - tip).abs() < 1e-6, "hop at Z{}, expected Z{tip}", m.from.z);
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn assert_held(what: &str, (warns, link, posted): (Vec<Warning>, usize, Result<(), String>)) {
    assert_eq!(warns, vec![Warning::RapidInStock { at: link }], "{what}");
    assert!(posted.is_err_and(|e| e.contains(&format!("rapid move {link} travels through stock"))), "{what}");
}

fn assert_clear(what: &str, (warns, _, posted): (Vec<Warning>, usize, Result<(), String>)) {
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

#[test]
fn leaning_turned_cube_holds_low_rapids_past_sharp_corner_for_all_tools() {
    let base = raw_model(&declared_cube(45.0, 45.0));
    let corner = farthest_corner(&base);
    let tip = corner.z - 20.0;

    for dia in [6.0, 20.0, 50.0] {
        for deep in [0.05, 0.15, 0.5, 1.5] {
            for shift in [0.0, 1.37, 3.91] {
                let mut d = raw_model(&declared_cube(45.0, 45.0));
                assert_held(
                    &format!("dia {dia}, deep {deep}, shift {shift}"),
                    hop_past_corner(&mut d, dia, (corner.y, tip, deep, shift)),
                );
            }
        }
        let mut d = raw_model(&declared_cube(45.0, 45.0));
        assert_clear(&format!("dia {dia}, 0.1 mm clear"), hop_past_corner(&mut d, dia, (corner.y, tip, -0.1, 0.0)));
    }
}

#[test]
fn leaning_turned_cube_clears_hop_over_corner_and_under_drill_point() {
    let base = raw_model(&declared_cube(45.0, 45.0));
    let corner = farthest_corner(&base);

    // Hop over the corner: clear in Z even though deep = 0.5 mm past corner.y.
    let mut d = raw_model(&declared_cube(45.0, 45.0));
    assert_clear("over the corner", hop_past_corner(&mut d, 20.0, (corner.y, corner.z + 2.0, 0.5, 0.0)));

    // 20 mm drill with tip 2 mm under the corner: the 118-degree point lifts ~6 mm at the rim.
    let mut d = raw_model(&declared_cube(45.0, 45.0));
    assert_clear("20 mm drill point clears corner", hop_past_corner(&mut d, 20.0, (corner.y, corner.z - 2.0, 0.5, 0.0)));
}

#[test]
fn upright_turned_model_and_box_keep_their_results() {
    for (label, as_raw) in [("upright model", true), ("upright box", false)] {
        for dia in [6.0, 20.0] {
            let make = || {
                let d = declared_cube(0.0, 45.0);
                if as_raw { raw_model(&d) } else { d }
            };
            let corner = farthest_corner(&make());
            let tip = corner.z - 20.0;
            assert_held(
                &format!("{label}, dia {dia}, 0.05 mm in metal"),
                hop_past_corner(&mut make(), dia, (corner.y, tip, 0.05, 1.37)),
            );
            assert_clear(
                &format!("{label}, dia {dia}, 0.1 mm clear"),
                hop_past_corner(&mut make(), dia, (corner.y, tip, -0.1, 0.0)),
            );
        }
    }
}

/// Point 3: the 10-degree leaning, 45-degree turned raw model row from #9590
/// holds low rapids at 0.05 mm depth for 6 and 20 mm tools and clears at 0.1 mm.
#[test]
fn leaning_10deg_turned_45deg_model_holds_0_05mm_and_clears_0_1mm() {
    let base = raw_model(&declared_cube(10.0, 45.0));
    let corner = farthest_corner(&base);
    let tip = corner.z - 20.0;

    for dia in [6.0, 20.0] {
        for shift in [0.0, 1.37, 3.91] {
            let mut d = raw_model(&declared_cube(10.0, 45.0));
            assert_held(
                &format!("10/45 dia {dia}, 0.05 mm, shift {shift}"),
                hop_past_corner(&mut d, dia, (corner.y, tip, 0.05, shift)),
            );
        }
        let mut d = raw_model(&declared_cube(10.0, 45.0));
        assert_clear(&format!("10/45 dia {dia}, 0.1 mm clear"), hop_past_corner(&mut d, dia, (corner.y, tip, -0.1, 0.0)));
    }
}
