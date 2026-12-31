//! A closed sketch band whose tip offset skips its short legs (#5621, refusal 3).
//! Gate map: covers app::operation (chamfer_sketch, generate), app::verify,
//! app::posting, motion::machining2d::chamfer.
//! Provenance: a synthetic box and a synthetic U band drawn round three of its top edges.

use super::*;

/// A U band round the west, north and east top edges of the box
/// x -10..10, y 0..10: 5 mm wide, its inner side on the edges, and under
/// each arm a leg 1.5 mm wide and 2 mm long in the air past the box.
fn band_dxf() -> String {
    let pts = [
        (-10.0, -5.0), (-10.0, 10.0), (10.0, 10.0), (10.0, -5.0), (11.5, -5.0), (11.5, -3.0),
        (15.0, -3.0), (15.0, 15.0), (-15.0, 15.0), (-15.0, -3.0), (-11.5, -3.0), (-11.5, -5.0),
    ];
    let mut out = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\nrim\n90\n12\n70\n1\n",
    );
    for (x, y) in pts {
        out.push_str(&format!("10\n{x}\n20\n{y}\n"));
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

/// The same U band without its legs: each arm stops at its 5 mm wide end
/// 3 mm past the box. Its tip offset loses no span (it generated before #5621).
fn legless_dxf() -> String {
    band_dxf()
        .replace("10\n11.5\n20\n-5\n10\n11.5\n20\n-3\n", "")
        .replace("10\n-11.5\n20\n-3\n10\n-11.5\n20\n-5\n", "")
        .replace("10\n10\n20\n-5\n", "10\n10\n20\n-3\n")
        .replace("10\n-10\n20\n-5\n", "10\n-10\n20\n-3\n")
        .replace("90\n12\n", "90\n8\n")
}

fn band_params() -> OpParams {
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, minimum_cone_radius, .. } = &mut params {
        *side = Side::Inside;
        *minimum_cone_radius = 1.5;
    }
    params
}

fn add_box(world: &World, history: &mut History) {
    history.execute(world, ImportModel::from_mesh("body", cube(
        Point3::new(-10.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0),
    )));
}

fn skip_notes(path: &camcraft_app::cl::Toolpath) -> Vec<&String> {
    path.notes.iter().filter(|n| n.contains("skips")).collect()
}

#[test]
fn a_band_with_short_legs_generates_verifies_and_posts_naming_the_legs() {
    let (dir, world, mut history) = fixture("closed-chamfer-band-span", &band_dxf(), band_params());
    let path = generate(&world, &mut history);
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let cache = model::toolpath_of(&world, &entity).expect("toolpath");
    assert!(cache.warnings.is_empty(), "{:?}", cache.warnings);
    assert!(posting::verification_gate(&world).is_empty());
    // The skipped legs are named, one note each, and carry no break.
    let skipped = skip_notes(&path);
    assert_eq!(skipped.len(), 2, "{:?}", path.notes);
    assert!(skipped.iter().all(|n| n.contains("tip offset of 1.5 mm")), "{skipped:?}");
    assert!(!path.breaks.is_empty());
    for b in &path.breaks {
        assert!(b.edge.iter().all(|q| q.y > -3.05), "no break on a leg: {:?}", b.edge);
    }
    // The three box edges carry the break.
    for (x, y) in [(-10.0, 5.0), (0.0, 10.0), (10.0, 5.0)] {
        let on = |b: &camcraft_app::cl::EdgeBreak| {
            b.edge.windows(2).any(|w| {
                let (a, c) = (w[0], w[1]);
                let along_x = (a.y - y).abs() < 1e-6 && (c.y - y).abs() < 1e-6
                    && a.x.min(c.x) <= x && x <= a.x.max(c.x);
                let along_y = (a.x - x).abs() < 1e-6 && (c.x - x).abs() < 1e-6
                    && a.y.min(c.y) <= y && y <= a.y.max(c.y);
                along_x || along_y
            })
        };
        assert!(path.breaks.iter().any(on), "a break runs through X{x} Y{y}");
    }
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn a_kept_body_judges_the_partial_band_as_it_judges_the_whole_band() {
    // Sketch chamfers credit no break against a kept body (the #4649 law
    // of closed_chamfer_kept.rs), so both rides that touch the box block.
    // The partial ride must give the same findings, never fewer.
    let mut found = Vec::new();
    for (tag, dxf, notes) in [("legs", band_dxf(), 2), ("legless", legless_dxf(), 0)] {
        let (dir, world, mut history) =
            fixture(&format!("closed-chamfer-band-kept-{tag}"), &dxf, band_params());
        add_box(&world, &mut history);
        run(&world, &mut history, GenerateOperation::new(&world, "Break"), "band chamfer");
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let cache = model::toolpath_of(&world, &entity).expect("toolpath");
        assert_eq!(skip_notes(&cache.path).len(), notes, "{:?}", cache.path.notes);
        assert!(
            !cache.warnings.is_empty() && cache.warnings.iter().all(|w| w.blocks_post()),
            "{:?}",
            cache.warnings
        );
        found.push(format!("{:?}", cache.warnings));
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
    assert_eq!(found[0], found[1], "the partial band is judged as the whole band");
}
