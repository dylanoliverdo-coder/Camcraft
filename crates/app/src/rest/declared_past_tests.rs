//! Pins of the reading of a declared model (#9245, #9286, #9293, #9308): closed
//! bodies one by one, and all else as the solid outer box. Our own synthetic blocks.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::cube;

type Span = (f64, f64);
/// The corner `i` of an outline at a height.
type Outline<'a> = &'a dyn Fn(usize, f64) -> [f64; 2];
/// How a file writes a number.
type Short = fn(f64) -> f64;

fn block(x: Span, y: Span, z: Span) -> Vec<Triangle> {
    cube(Point3::new(x.0, y.0, z.0), Point3::new(x.1, y.1, z.1)).facets.to_vec()
}

/// A block without its top and its bottom.
fn tube(x: Span, y: Span, z: Span) -> Vec<Triangle> {
    let mut b = block(x, y, z);
    b.retain(|f| [f.b, f.c].iter().any(|p| (p.z - f.a.z).abs() > 1e-9));
    assert_eq!(b.len(), 8);
    b
}

fn inside_out(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

fn two_sided(facets: &[Triangle]) -> Vec<Triangle> {
    [facets.to_vec(), inside_out(facets)].concat()
}

/// Two legs with a hollow from Z10 to Z20, and a wall at X-30.
fn channel() -> Vec<Triangle> {
    [block((-30.0, 30.0), (-30.0, 30.0), (20.0, 30.0)), block((-30.0, 30.0), (-30.0, 30.0), (0.0, 10.0)), block((-30.0, -29.0), (-30.0, 30.0), (10.0, 20.0))]
        .concat()
}

/// The tops of the declared material past `carried`, on columns of 1 mm; `None`
/// for a column with none.
fn read(declared: &[Triangle], carried: &[Triangle]) -> impl Fn(f64, f64) -> Option<f64> + use<> {
    let grid = Dexel::block(-30.0, -30.0, 30.0, 30.0, 30.0, 1.0).expect("grid");
    let gaps = DeclaredGaps::of(&grid, declared, closed_bodies(declared, CLOSE_TOL).as_deref(), carried).expect("readable");
    let left = grid.with_tops(&vec![f64::NEG_INFINITY; grid.nx * grid.ny]);
    let filled = gaps.map(|g| g.fill(&left, Ok).expect("filled"));
    move |x, y| {
        let g = filled.as_ref()?;
        Some(g.top_at(g.col(Point2::new(x, y)).expect("on the grid"))).filter(|t| t.is_finite())
    }
}

/// Each form that a count of walls or of copies did not tell from air.
#[test]
fn a_model_that_is_not_surely_closed_is_solid_through_its_bounds() {
    let z = (0.0, 30.0);
    let one = || tube((-10.0, 10.0), (-10.0, 10.0), z);
    let mirror = |p: Point3| Point3::new(-p.x, p.y, p.z);
    let other_cut = inside_out(&one()).iter().map(|f| Triangle::new(mirror(f.a), mirror(f.c), mirror(f.b))).collect::<Vec<_>>();
    let mut torn = block((-10.0, 10.0), (-10.0, 10.0), z);
    torn.remove(0);
    let nested = [one(), inside_out(&tube((-5.0, 5.0), (-5.0, 5.0), z))].concat();
    let three = [
        inside_out(&tube((-11.69, 4.31), (-3.69, 8.31), z)),
        tube((-7.38, 8.62), (-11.38, 8.62), z),
        tube((-11.07, -7.07), (-3.07, 8.93), z),
    ];
    // Each wall and its copy, cut along the other diagonal, are closed with no volume.
    let loose: Vec<Triangle> = [((-9.0, -10.0), (9.0, -10.0)), ((10.0, -9.0), (10.0, 9.0)), ((9.0, 10.0), (-9.0, 10.0)), ((-10.0, 9.0), (-10.0, -9.0))]
        .iter()
        .flat_map(|((x0, y0), (x1, y1))| {
            let [a, b, c, d] = [(*x0, *y0, 0.0), (*x1, *y1, 0.0), (*x1, *y1, 30.0), (*x0, *y0, 30.0)].map(|(x, y, z)| Point3::new(x, y, z));
            [Triangle::new(a, b, c), Triangle::new(a, c, d), Triangle::new(a, d, b), Triangle::new(b, d, c)]
        })
        .collect();
    let twice = block((-10.0, 10.0), (-10.0, 10.0), z);
    for (what, facets) in [
        ("open at its top and bottom", one()),
        ("one facet missing", torn),
        ("two that overlap, one in", [one(), inside_out(&tube((-4.0, 16.0), (-10.0, 10.0), z))].concat()),
        ("one in the other, the inner one in", nested),
        ("two-sided", two_sided(&one())),
        ("two, two-sided, one corner edge in common", [two_sided(&one()), two_sided(&tube((-10.0, 16.0), (-10.0, 4.0), z))].concat()),
        ("the copy along the other diagonals", [one(), other_cut].concat()),
        ("two-sided, an edge in common with a closed box", [two_sided(&one()), block((10.0, 20.0), (10.0, 20.0), z)].concat()),
        ("three, one in", three.concat()),
        ("one closed body two times", [twice.clone(), twice].concat()),
        ("four two-sided walls that do not touch", loose),
    ] {
        assert!(closed_bodies(&facets, CLOSE_TOL).is_none(), "{what}: not surely closed");
        for (over, carried, top) in [("the channel", channel(), 20.0), ("a low block", block((-30.0, 30.0), (-30.0, 30.0), (0.0, 10.0)), 30.0)] {
            let at = read(&facets, &carried);
            for (x, y) in [(0.5, 0.5), (3.5, 0.5), (-5.5, -2.5), (3.5, 3.5), (-6.5, 6.5)] {
                assert_eq!(at(x, y), Some(top), "{what}, over {over}, at X{x} Y{y}");
            }
            assert_eq!(at(25.5, -25.5), None, "{what}, over {over}: outside its bounds");
        }
        assert_eq!(stands_past(&facets, &channel()), Ok(Past::OuterBox), "{what}");
        assert_eq!(stands_past(&facets, &facets), Ok(Past::Nothing), "{what}: the same mesh");
    }
}

/// Over a convex carried stock, a column starts at the underside of that stock,
/// also where two closed blocks in the model leave a hollow round that underside.
#[test]
fn a_column_over_a_convex_stock_reads_from_its_underside() {
    let carried = block((-30.0, 30.0), (-30.0, 30.0), (20.0, 30.0));
    let high_low = || [block((-2.0, 6.0), (-2.0, 3.0), (22.0, 28.0)), block((-2.0, 6.0), (-2.0, 3.0), (2.0, 5.0))].concat();
    let z = (0.0, 30.0);
    let one = || two_sided(&tube((-10.0, 10.0), (-10.0, 10.0), z));
    let far = two_sided(&tube((22.0, 26.0), (22.0, 26.0), z));
    for (what, facets) in [
        ("two, two-sided, one corner edge in common", [one(), two_sided(&tube((-10.0, 16.0), (-10.0, 4.0), z)), high_low()].concat()),
        ("two-sided, with an edge of a closed box, and one far away", [one(), block((10.0, 20.0), (10.0, 20.0), z), high_low(), far].concat()),
        ("the two closed blocks alone", high_low()),
    ] {
        assert_eq!(read(&facets, &carried)(3.5, 0.5), Some(20.0), "{what}");
    }
}

/// #9212: a path that is cut at two places reads each body, or the outer box, at each of
/// them. The chain of three shows no hollow only when its bodies are read one by one.
#[test]
fn each_place_of_a_path_reads_the_bodies_there() {
    let z = |lo: f64, hi: f64| block((-20.0, -14.0), (-3.0, 3.0), (lo, hi));
    let chain = [z(0.0, 12.0), z(9.0, 23.0), z(20.0, 30.0)].concat();
    let mut torn = chain.clone();
    torn.remove(0);
    let grid = Dexel::block(-30.0, -30.0, 30.0, 30.0, 30.0, 1.0).expect("grid");
    let air = grid.with_tops(&vec![f64::NEG_INFINITY; grid.nx * grid.ny]);
    for (what, declared, closed) in [("a chain of three", chain, true), ("the same, one facet missing", torn, false)] {
        let bodies = closed_bodies(&declared, CLOSE_TOL);
        assert_eq!(bodies.is_some(), closed, "{what}");
        for (copies, there) in [(vec![], None), (vec![[-30.0, 0.0, 0.0]], Some(20.0))] {
            let past = DeclaredPast { declared: declared.clone(), bodies: bodies.clone(), carried: channel(), copies };
            let filled = past.gaps(&grid).expect("readable").expect("a gap").fill(&air, Ok).expect("filled");
            let at = |x: f64| Some(filled.top_at(filled.col(Point2::new(x, 0.5)).expect("on the grid"))).filter(|t| t.is_finite());
            assert_eq!([at(-17.5), at(12.5), at(0.5)], [Some(20.0), there, None], "{what}");
        }
    }
}

/// Closed bodies are read one by one: the air round them and between them stays
/// air, however they are wound, also where they share a face.
#[test]
fn a_closed_model_is_read_body_by_body() {
    let z = (0.0, 30.0);
    let low = block((-30.0, 30.0), (-30.0, 30.0), (0.0, 10.0));
    // Eight boxes round a bore. Each of them shares a face with the next one.
    let (cuts, mut ring) = ([-15.0, -5.0, 5.0, 15.0], Vec::new());
    for (i, j) in (0..9).map(|k| (k % 3, k / 3)).filter(|c| *c != (1, 1)) {
        ring.extend(block((cuts[i], cuts[i + 1]), (cuts[j], cuts[j + 1]), z));
    }
    let apart = [block((-15.0, -5.0), (-15.0, 15.0), z), block((5.0, 15.0), (-15.0, 15.0), z)].concat();
    let one_in = [block((-15.0, -5.0), (-15.0, 15.0), z), inside_out(&block((5.0, 15.0), (-15.0, 15.0), z))].concat();
    for (what, facets, n) in [("a ring of eight", ring.clone(), 8), ("the ring inside out", inside_out(&ring), 8), ("two apart", apart, 2), ("two apart, one in", one_in, 2)] {
        assert_eq!(closed_bodies(&facets, CLOSE_TOL).map(|b| b.len()), Some(n), "{what}");
        let at = read(&facets, &low);
        assert_eq!([at(0.5, 0.5), at(25.5, 0.5)], [None, None], "{what}: air");
        assert_eq!([at(-10.5, 0.5), at(10.5, 0.5)], [Some(30.0), Some(30.0)], "{what}: material");
        assert_eq!(stands_past(&facets, &low), Ok(Past::Material), "{what}");
    }
}

/// A block of 20 by 20 by 30 with a true square bore that is turned by 0.3 rad. Its
/// sides are `low` from the middle at Z0 and `high` at Z30. Its facets do not meet
/// at equal corners: each wall is cut at another height than the wall beside it.
/// The numbers are those of `short`.
fn bored(low: f64, high: f64, short: Short) -> Vec<Triangle> {
    let quad = |c: [[f64; 3]; 4]| {
        let [a, b, c, d] = c.map(|p| Point3::new(short(p[0]), short(p[1]), short(p[2])));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut mesh = Vec::new();
    let rim = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let (sin, cos) = 0.3_f64.sin_cos();
    let outer = |i: usize, _: f64| rim[i % 4].map(|v: f64| v * 10.0);
    let bore = |i: usize, z: f64| {
        let ([x, y], r) = (rim[i % 4], low + (high - low) * z / 30.0);
        [(x * cos - y * sin) * r, (x * sin + y * cos) * r]
    };
    for i in 0..4 {
        for (from, to, on, cut) in [(i, i + 1, &outer as Outline, 7.0), (i + 1, i, &bore, 8.7)] {
            let cut = cut + 3.1 * i as f64;
            for (lo, hi) in [(0.0, cut), (cut, 30.0)] {
                let ([a, b], [c, d], [e, f], [g, h]) = (on(from, lo), on(to, lo), on(to, hi), on(from, hi));
                mesh.extend(quad([[a, b, lo], [c, d, lo], [e, f, hi], [g, h, hi]]));
            }
        }
        for (z, p, q) in [(30.0, i, i + 1), (0.0, i + 1, i)] {
            let ([a, b], [c, d], [e, f], [g, h]) = (outer(p, z), outer(q, z), bore(q, z), bore(p, z));
            mesh.extend(quad([[a, b, z], [c, d, z], [e, f, z], [g, h, z]]));
        }
    }
    mesh
}

/// #9286: a model from a file has unequal corners and short numbers. It is closed all
/// the same, and its bore is air.
#[test]
fn a_bore_of_a_model_with_unequal_corners_stays_air() {
    let low = block((-30.0, 30.0), (-30.0, 30.0), (0.0, 10.0));
    let shorts: [(&str, Short); 3] =
        [("f32", |v| f64::from(v as f32)), ("4 decimals", |v| (v * 1e4).round() / 1e4), ("3 decimals", |v| (v * 1e3).round() / 1e3)];
    for (r0, r1) in [(6.0, 6.0), (6.0, 5.3), (5.3, 6.0), (6.0, 5.95)] {
        for (numbers, short) in shorts {
            for mesh in [bored(r0, r1, short), inside_out(&bored(r0, r1, short))] {
                let what = format!("from {r0} to {r1}, {numbers}");
                assert_eq!(closed_bodies(&mesh, CLOSE_TOL).map(|b| b.len()), Some(1), "{what}");
                let at = read(&mesh, &low);
                for (x, y) in [(0.5, 0.5), (-2.5, 1.5), (1.5, -2.5)] {
                    assert_eq!(at(x, y), None, "{what}: the bore at X{x} Y{y}");
                }
                for (x, y) in [(8.5, 0.5), (0.5, -8.5), (-9.5, 9.5)] {
                    assert_eq!(at(x, y), Some(30.0), "{what}: the block at X{x} Y{y}");
                }
            }
        }
    }
}

/// Random models of closed, open and two-sided boxes, wound out and in, on a grid of
/// places so that they share corners, edges and faces. No column reads less than the
/// union of the boxes. Closed boxes that are all wound one way read no air as
/// material; the one list of `main` can do that where one of them is wound the other way.
#[test]
fn no_column_of_a_random_model_reads_less_than_its_boxes() {
    let mut state = 9293_u64;
    let mut roll = |n: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % n
    };
    let (mut closed, mut boxed) = (0, 0);
    for model in 0..450_usize {
        let (mut facets, mut spans) = (Vec::new(), Vec::new());
        // Closed boxes that are wound one way, closed ones, and all the forms.
        let forms = [1, 2, 6][model % 3];
        for _ in 0..2 + roll(3) {
            let mut span = |step: f64, n: u64| {
                let lo = roll(n - 1);
                let hi = lo + 1 + roll(n - 1 - lo);
                (lo as f64 * step, hi as f64 * step)
            };
            let ((x0, x1), (y0, y1), z) = (span(6.0, 7), span(6.0, 7), span(5.0, 7));
            let (x, y) = ((x0 - 18.0, x1 - 18.0), (y0 - 18.0, y1 - 18.0));
            facets.extend(match roll(forms) {
                0 => block(x, y, z),
                1 => inside_out(&block(x, y, z)),
                2 => tube(x, y, z),
                3 => inside_out(&tube(x, y, z)),
                4 => two_sided(&tube(x, y, z)),
                _ => two_sided(&block(x, y, z)),
            });
            spans.push((x, y, z));
        }
        let whole = closed_bodies(&facets, CLOSE_TOL).is_some();
        *(if whole { &mut closed } else { &mut boxed }) += 1;
        let at = read(&facets, &channel());
        for (x, y) in (-6..6).flat_map(|i| (-6..6).map(move |j| (f64::from(i) * 3.0 + 1.5, f64::from(j) * 3.0 + 1.5))) {
            // The highest material of a box in the hollow of the channel.
            let true_top = spans
                .iter()
                .filter(|(a, b, z)| (a.0..a.1).contains(&x) && (b.0..b.1).contains(&y) && z.0 < 20.0 && z.1 > 10.0)
                .map(|(_, _, z)| z.1.min(20.0))
                .fold(f64::NEG_INFINITY, f64::max);
            let got = at(x, y).unwrap_or(f64::NEG_INFINITY);
            assert!(got >= true_top, "model {model} at X{x} Y{y}: {got}, and the material goes up to {true_top}");
            assert!(!whole || forms > 1 || got <= true_top, "model {model} at X{x} Y{y}: {got}, and there is air over {true_top}");
        }
    }
    assert!(closed > 50 && boxed > 100, "{closed} closed models, {boxed} read as a box");
}

/// #9331: the middle of a column and all of its square read one shape. This shell is closed edge by edge, but a cut in its back is
/// 0.0005 mm wide at its mouth, so it is not surely closed. Its low front ends 0.05 mm past the first block, in a column whose middle
/// is in the two: only the reading of the square sees it, and it must have the height of the outer box and not of the front.
#[test]
fn a_shell_that_is_not_surely_closed_is_its_outer_box_in_the_two_readings() {
    let outline =
        [(-20.0, 0.0), (20.65, 0.0), (20.65, 8.0), (10.0, 8.0), (10.0, 30.0), (-20.0, 30.0), (-20.0, 15.0005), (-10.0, 20.0), (-10.0, 10.0), (-20.0, 15.0)];
    let p = |i: usize, x: f64| Point3::new(x, outline[i % 10].0, outline[i % 10].1);
    let mut shell: Vec<Triangle> =
        (0..10).flat_map(|i| [Triangle::new(p(i, -20.0), p(i + 1, -20.0), p(i + 1, 20.0)), Triangle::new(p(i, -20.0), p(i + 1, 20.0), p(i, 20.0))]).collect();
    for [a, b, c] in [[0, 1, 8], [0, 8, 9], [1, 2, 3], [1, 3, 8], [3, 4, 7], [3, 7, 8], [4, 5, 7], [5, 6, 7]] {
        shell.extend([Triangle::new(p(a, 20.0), p(b, 20.0), p(c, 20.0)), Triangle::new(p(a, -20.0), p(c, -20.0), p(b, -20.0))]);
    }
    assert!(crate::verify::closed_solids(std::slice::from_ref(&shell)) && closed_bodies(&shell, CLOSE_TOL).is_none());
    let grid = Dexel::block(-30.0, -30.0, 30.0, 30.0, 30.0, 1.0).expect("grid");
    let air = grid.with_tops(&vec![f64::NEG_INFINITY; grid.nx * grid.ny]);
    let top = |gaps: Option<DeclaredGaps>| {
        let filled = gaps?.fill(&air, Ok).expect("filled");
        Some(filled.top_at(filled.col(Point2::new(0.5, 20.5)).expect("on the grid"))).filter(|t| t.is_finite())
    };
    let first = block((-20.0, 20.0), (-20.0, 20.6), (0.0, 30.0));
    let read = |first: &[Triangle]| gaps_touched(&grid, &shell, (first, first), || Ok(())).expect("readable");
    assert_eq!(top(gaps_between(&grid, &shell, &first).expect("readable")), None, "the middle of the column is in the first block");
    assert_eq!(top(read(&first)), Some(30.0), "the outer box");
    assert_eq!(top(read(&shell)), None, "the same mesh");
}
