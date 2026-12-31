//! #9581 and #9592: a rapid down that is in metal which a cut ahead left. The grid of the cuts ahead has one height for a cell, so
//! a contact thinner than about half a cell had no column under the tool, and the program posted.
//! Provenance: our own synthetic fixtures; the jobs of the two issues.

use camcraft_app::geometry::Triangle;

use super::*;

/// A bar along X with this outline in Y and Z, counterclockwise. Each corner is seen from the first one.
fn bar(outline: &[(f64, f64)]) -> Vec<Triangle> {
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let tri = |a, b, c| Triangle { a, b, c };
    let ends = (1..outline.len() - 1).flat_map(|k| {
        let (a, b, c) = (outline[0], outline[k], outline[k + 1]);
        [tri(at(50.0, a), at(50.0, b), at(50.0, c)), tri(at(-50.0, a), at(-50.0, c), at(-50.0, b))]
    });
    let sides = (0..outline.len()).flat_map(|k| {
        let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
        [tri(at(-50.0, p), at(-50.0, q), at(50.0, q)), tri(at(-50.0, p), at(50.0, q), at(50.0, p))]
    });
    ends.chain(sides).collect()
}

/// `facets` as a model that is the raw stock.
fn raw(facets: Vec<Triangle>) -> Doc {
    let mut d = Doc::carrying(Some(Mesh::from_facets(facets)), StockShape::FromModel { source: "blank".into() }, Location::default());
    d.activate("Setup1");
    let w = &d.world;
    d.history.execute(w, camcraft_app::commands::SetStockSourceOnly::new(w, true).expect("raw stock"));
    d
}

/// An upright block with its side at Y`half`, of one section, or with a step at Z40 on the far side.
fn upright(half: f64, stepped: bool) -> Vec<Triangle> {
    if stepped {
        bar(&[(-20.0, 40.0), (-half, 40.0), (-half, 0.0), (half, 0.0), (half, 60.0), (-20.0, 60.0)])
    } else {
        bar(&[(-half, 0.0), (half, 0.0), (half, 60.0), (-half, 60.0)])
    }
}

/// The block on its edge with its widest lines at Z26, and its middle at Y`y`.
fn ridge(y: f64) -> Vec<Triangle> {
    bar(&[(y, 26.0 - EDGE), (y + EDGE, 26.0), (y, 26.0 + EDGE), (y - EDGE, 26.0)])
}

const HELD: (bool, bool) = (true, true);
const POSTS: (bool, bool) = (false, false);

/// The side of the block that no cut has touched. The second width is not a round number: the place of the side in its cell counts.
#[test]
fn a_rapid_down_into_an_uncut_side_is_held() {
    for (half, stepped, dia) in [(30.0, false, 6.0), (30.07, false, 20.0), (30.07, true, 6.0), (30.0, true, 20.0)] {
        let run = |deep: f64| {
            let mut d = raw(upright(half, stepped));
            pass(&mut d, "Ahead", 6.0, (0.0, 6.0), (65.0, 60.0, 57.0));
            pass(&mut d, "Disc", dia, (half + dia * 0.5 - deep, dia), (HOP, HOP - 1.0, HOP - 2.0));
            down(&d)
        };
        for deep in [0.02, 0.05, 0.1, 0.15, 0.25] {
            assert_eq!(run(deep), HELD, "side at {half}, step {stepped}, mill {dia}, {deep} mm in it");
        }
        assert_eq!(run(-0.05), POSTS, "side at {half}, step {stepped}, mill {dia}, clear");
    }
}

/// The upright block with a mesh that does not meet bit for bit, as an STL file can have it: an edge of the top that is divided on
/// one side only, or one corner of one facet that is `off` mm out of its place.
fn not_bit_closed(off: Option<f64>) -> Vec<Triangle> {
    let mut mesh = upright(30.0, false);
    let k = mesh.iter().position(|t| [t.a, t.b, t.c].iter().all(|p| p.z == 60.0)).expect("a facet of the top");
    let Triangle { a, b, c } = mesh[k];
    match off {
        Some(off) => mesh[k].a.y += if a.y > 0.0 { -off } else { off },
        None => {
            let m = Point3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, (a.z + b.z) * 0.5);
            mesh.splice(k..=k, [Triangle { a, b: m, c }, Triangle { a: m, b, c }]);
        }
    }
    mesh
}

/// The review of #9621: the law of the post calls such a mesh closed, so a clear rapid over it posts. Each contact stays held.
/// The cut ahead takes a step along the side at Y30, 10 mm deep and to 1 mm past the side. Its wall is at Y`wall`.
fn reads_as_closed(mesh: &[Triangle]) {
    let run = |ahead: f64, dia: f64, y: f64, rapid: f64| {
        let mut d = raw(mesh.to_vec());
        pass(&mut d, "Ahead", ahead, (31.0 - ahead * 0.5, ahead), (65.0, 60.0, 50.0));
        pass(&mut d, "Disc", dia, (y, dia), (rapid, rapid - 1.0, rapid - 2.0));
        down(&d)
    };
    for (ahead, dia) in [(20.0, 6.0), (20.0, 16.0), (6.0, 10.0)] {
        let wall = 31.0 - ahead;
        let clear = f64::max(wall + dia * 0.5 + 0.05, 28.0);
        for over in [0.5, 8.0] {
            assert_eq!(run(ahead, dia, clear, 50.0 + over), POSTS, "mills {ahead} and {dia}, {over} mm over the step");
        }
        assert_eq!(run(ahead, dia, 30.0 + dia * 0.5 + 0.05, 44.0), POSTS, "mills {ahead} and {dia}, beside the block");
        for deep in [0.02, 0.4] {
            assert_eq!(run(ahead, dia, wall + dia * 0.5 - deep, 52.0), HELD, "mills {ahead} and {dia}, {deep} mm in the wall");
            assert_eq!(run(ahead, dia, 30.0 + dia * 0.5 - deep, 44.0), HELD, "mills {ahead} and {dia}, {deep} mm in the uncut side");
        }
        assert_eq!(run(ahead, dia, clear, 49.9), HELD, "mills {ahead} and {dia}, under the floor of the step");
    }
}

#[test]
fn a_closed_mesh_posts_a_clear_rapid_and_holds_a_contact() {
    reads_as_closed(&upright(30.0, false));
}

#[test]
fn a_mesh_with_a_t_junction_reads_as_a_closed_one() {
    reads_as_closed(&not_bit_closed(None));
}

#[test]
fn a_mesh_with_a_corner_a_little_off_reads_as_a_closed_one() {
    reads_as_closed(&not_bit_closed(Some(1e-5)));
}

#[test]
fn a_mesh_with_the_largest_gap_that_the_post_accepts_reads_as_a_closed_one() {
    reads_as_closed(&not_bit_closed(Some(9e-4)));
}

/// A rapid down in a channel that is `wider` than the tool, `deep` mm in its wall. The wall moves by 1/8 of a cell with `k`.
fn at_wall(stock: usize, dia: f64, wider: f64, deep: f64, k: u32) -> (bool, bool) {
    let mut d = match stock {
        0 => standing(full(100.0, 60.0, 60.0), 0.0, Point3::ZERO, "Setup1"),
        1 => raw(upright(30.0, false)),
        _ => raw(ridge(0.0)),
    };
    let (y, ahead, rapid) = if stock == 2 { (30.0, (55.0, 50.0, 20.0), 24.0) } else { (0.0, (65.0, 60.0, 40.0), 44.0) };
    let y = y + f64::from(k) * dia / 128.0;
    pass(&mut d, "Ahead", dia, (y, dia + wider), ahead);
    pass(&mut d, "Disc", dia, (y + wider * 0.5 + deep, dia), (rapid, rapid - 1.0, rapid - 2.0));
    down(&d)
}

const STOCKS: [&str; 3] = ["a declared box", "a model", "a model on its edge"];

fn walls(dia: f64, contacts: &[f64]) {
    for (s, stock) in STOCKS.into_iter().enumerate() {
        for k in 0..8 {
            // The box runs each contact, the two models the least one and the largest one.
            for (_, &deep) in contacts.iter().enumerate().filter(|(i, _)| s == 0 || *i == 0 || *i + 1 == contacts.len()) {
                assert_eq!(at_wall(s, dia, 2.0, deep, k), HELD, "{stock}, mill {dia}, place {k}, {deep} mm in the wall");
            }
            assert_eq!(at_wall(s, dia, 2.0, -0.05, k), POSTS, "{stock}, mill {dia}, place {k}, 0.05 mm clear of the wall");
            assert_eq!(at_wall(s, dia, 0.4, -0.2, k), POSTS, "{stock}, mill {dia}, place {k}, in the middle of a narrow channel");
        }
    }
}

#[test]
fn a_rapid_down_into_the_wall_of_a_channel_is_held_6mm() {
    walls(6.0, &[0.05, 0.1, 0.15]);
}

#[test]
fn a_rapid_down_into_the_wall_of_a_channel_is_held_20mm() {
    walls(20.0, &[0.05, 0.1, 0.15, 0.45]);
}

/// #9592, set A: the cut ahead took the edge of one ridge. The tool goes down over that, and into the edge of the ridge beside it.
#[test]
fn a_cut_at_one_ridge_does_not_clear_the_ridge_beside_it() {
    for (ahead, dia) in [(6.0, 10.0), (6.0, 20.0), (20.0, 10.0), (20.0, 20.0)] {
        for k in 0..3 {
            let gap = dia - 3.5 + f64::from(k) * 0.13;
            let deep_in_first = f64::max(6.0, ahead - gap + 0.3);
            let run = |deep: f64| {
                let mut d = raw(ridge(0.0).into_iter().chain(ridge(EDGE * 2.0 + gap)).collect());
                pass(&mut d, "Ahead", ahead, (EDGE - deep_in_first + ahead * 0.5, ahead), (65.0, 60.0, 20.0));
                pass(&mut d, "Disc", dia, (EDGE + gap + deep - dia * 0.5, dia), (HOP, HOP - 1.0, HOP - 2.0));
                down(&d)
            };
            for deep in [0.05, 0.2, 0.4, 0.8] {
                assert_eq!(run(deep), HELD, "mills {ahead} and {dia}, gap {gap}, {deep} mm in the second ridge");
            }
            assert_eq!(run(-0.1), POSTS, "mills {ahead} and {dia}, gap {gap}, clear of the second ridge");
        }
    }
}

/// #9592, set B: the cut ahead goes along the widest line and ends beside the tool. `part` of the half contact in X is cut.
#[test]
fn a_cut_that_ends_beside_the_tool_does_not_clear_the_rest_of_the_contact() {
    for (ahead, dia) in [(6.0, 20.0), (16.0, 20.0), (16.0, 50.0)] {
        for deep in [0.05, 0.15, 0.35, 0.6] {
            for (part, expected) in [(-0.5, HELD), (0.0, HELD), (0.5, HELD), (1.3, POSTS)] {
                let mut d = raw(ridge(0.0));
                let end = -20.0 + part * f64::sqrt(dia * deep) - ahead * 0.5;
                pass_from(&mut d, "Ahead", ahead, (-70.0, end), (EDGE, ahead), (65.0, 60.0, 20.0));
                pass(&mut d, "Disc", dia, (EDGE + dia * 0.5 - deep, dia), (HOP, HOP - 1.0, HOP - 2.0));
                assert_eq!(down(&d), expected, "mills {ahead} and {dia}, {deep} mm in the edge, {part} of it cut");
            }
        }
    }
}

/// The answer does not come from what the store of grids holds: a second generation reads the same moves.
#[test]
fn a_second_generation_gives_the_same_answer() {
    for (deep, expected) in [(0.05, HELD), (-0.05, POSTS)] {
        let mut d = raw(upright(30.0, false));
        pass(&mut d, "Ahead", 6.0, (0.0, 8.0), (65.0, 60.0, 40.0));
        pass(&mut d, "Disc", 6.0, (1.0 + deep, 6.0), (44.0, 43.0, 42.0));
        assert_eq!(down(&d), expected, "{deep}, first");
        d.history.execute(&d.world, camcraft_app::commands::GenerateOperation::new(&d.world, "Disc").expect("again"));
        assert_eq!(down(&d), expected, "{deep}, second");
    }
}
