//! #4127: the assembly paths that the STEP model import hands out with its
//! solids, and the paths of a file that the import refuses.
//! Provenance: our own test design over `step_assembly/machine_two_levels.step`
//! (our own file, in inches: the root product `machine` holds `base` with
//! the box "Part" and the subassembly `axes`, which holds `slide` with the
//! box "Stock" two times, the second occurrence with no name and moved).
//!
//! Gate map (#4127): covers camcraft_geometry::step::assembly and
//! camcraft_geometry::step (StepMesh::solid_paths).

use super::{BodyAssembly, paths};
use crate::step::{ADVICE, StepError, parse};

const MACHINE: &str = include_str!("../../../../../testdata/models/step_assembly/machine_two_levels.step");
const BUDGET: usize = 1_000_000;
const CHORD: f64 = 0.005;

/// The file without its last occurrence (the one with no name): each body
/// is then placed one time, at the identity, and the file imports.
fn placed_once() -> String {
    let (Some(from), Some(to)) = (MACHINE.find("#481="), MACHINE.find("ENDSEC;\nEND-ISO")) else {
        panic!("machine_two_levels.step has no #481 before its end");
    };
    format!("{}{}", &MACHINE[..from], &MACHINE[to..])
}

/// `product` or `product<instance#occurrence>` for each level, joined by `/`.
fn written(body: &BodyAssembly) -> Vec<String> {
    let paths = match &body.paths {
        Ok(paths) => paths,
        Err(why) => panic!("body #{} '{}': {why}", body.item, body.name),
    };
    paths
        .iter()
        .map(|p| {
            let levels: Vec<String> = p
                .levels
                .iter()
                .map(|l| match l.occurrence {
                    None => l.product.clone(),
                    Some(o) => format!("{}<{}#{o}>", l.product, l.instance),
                })
                .collect();
            levels.join("/")
        })
        .collect()
}

#[test]
fn the_model_import_names_the_path_of_each_solid_and_parts_them_by_subassembly() {
    let read = match parse(placed_once().as_bytes(), BUDGET, CHORD) {
        Ok(read) => read,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(read.length_units_mm, [25.4], "the file is in inches");
    let ranges = read.mesh.solid_ranges();
    assert_eq!((ranges.len(), read.solid_paths.len()), (2, 2), "one entry for each solid range");
    let named: Vec<(&str, Vec<String>)> = read.solid_paths.iter().map(|b| (b.name.as_str(), written(b))).collect();
    assert_eq!(
        named,
        [
            ("Part", vec!["machine/base<base:1#451>".to_string()]),
            ("Stock", vec!["machine/axes<axes:1#461>/slide<slide:1#471>".to_string()]),
        ]
    );
    // The facets of the subassembly `axes` are those of the box "Stock":
    // 60 x 50 x 5 inches, so 1524 x 1270 x 127 mm.
    let in_axes: Vec<usize> = (0..ranges.len()).filter(|&i| read.solid_paths[i].under("axes")).collect();
    assert_eq!(in_axes, [1]);
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in &read.mesh.facets[ranges[1].clone()] {
        for p in [t.a, t.b, t.c] {
            for (a, c) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[a] = lo[a].min(c);
                hi[a] = hi[a].max(c);
            }
        }
    }
    for (a, want) in [1524.0, 1270.0, 127.0].into_iter().enumerate() {
        assert!((hi[a] - lo[a] - want).abs() < 1e-6, "axis {a}: {} mm, want {want} mm", hi[a] - lo[a]);
    }
    assert!(read.solid_paths[0].under("base:1") && !read.solid_paths[0].under("axes"));
}

#[test]
fn a_file_that_the_import_refuses_still_gives_each_instance_its_path() {
    // The import's refusal is the one of #6707, word for word.
    match parse(MACHINE.as_bytes(), BUDGET, CHORD) {
        Err(StepError::Refused(msg)) => assert_eq!(
            msg,
            format!(
                "solidcore: import_step produced an invalid result: 1 of 2 solid item(s) refused; first #394 at \
                 read: body #394 'Stock' is placed 2 times by the file's assembly: placed copies are not imported \
                 yet - {ADVICE}"
            )
        ),
        other => panic!("{other:?}"),
    }
    let bodies = match paths(MACHINE.as_bytes()) {
        Ok(bodies) => bodies,
        Err(e) => panic!("{e}"),
    };
    let named: Vec<(u64, &str, Vec<String>)> = bodies.iter().map(|b| (b.item, b.name.as_str(), written(b))).collect();
    assert_eq!(
        named,
        [
            (210, "Part", vec!["machine/base<base:1#451>".to_string()]),
            (
                394,
                "Stock",
                vec![
                    "machine/axes<axes:1#461>/slide<slide:1#471>".to_string(),
                    "machine/axes<axes:1#461>/slide<#481>".to_string(),
                ]
            ),
        ]
    );
    // The root's empty instance name names nothing; the occurrence with no
    // name does.
    assert!(!bodies[0].under("") && bodies[1].under(""));
}

#[test]
fn a_form_that_is_not_read_gives_the_named_reason_and_stands_under_nothing() {
    // `machine` also places the shape of `slide` by a mapped item.
    let text = MACHINE
        .replacen("#18=SHAPE_REPRESENTATION('machine',(#13),#9);", "#18=SHAPE_REPRESENTATION('machine',(#13,#491),#9);", 1)
        .replacen("#430=", "#490=REPRESENTATION_MAP(#13,#425);\n#491=MAPPED_ITEM('',#490,#13);\n#430=", 1);
    let bodies = match paths(text.as_bytes()) {
        Ok(bodies) => bodies,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(written(&bodies[0]), ["machine/base<base:1#451>"]);
    assert_eq!(
        bodies[1].paths,
        Err("no assembly path: the body is placed by a mapped item of another product's shape, and mapped-item \
             assemblies are not read into paths"
            .to_string())
    );
    assert!(!bodies[1].under("machine") && !bodies[1].under("slide"));
}

#[test]
fn a_file_that_cannot_be_parsed_is_refused() {
    match paths(b"ISO-10303-21;\nHEADER;\nnot a header") {
        Err(StepError::Refused(msg)) => assert!(msg.starts_with("read_step_assembly: invalid input: "), "{msg}"),
        other => panic!("{other:?}"),
    }
}
