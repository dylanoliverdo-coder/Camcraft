//! #4127: the assembly path of each body of a STEP file, root product
//! first, each level with the name of the occurrence that places it.
//! Provenance: `step_assembly/machine_two_levels.step` is our own file: the
//! two boxes of `two_root_bodies.step` ("Part" #210, "Stock" #394), with the
//! length unit rewritten to the inch and a product structure written by
//! hand from ISO 10303-41/-44: the root product `machine` holds `base`
//! (occurrence `base:1`, with "Part") and the subassembly `axes`
//! (`axes:1`), and `axes` holds `slide` (with "Stock") two times: `slide:1`
//! at the identity, and an occurrence with no name 60 units along x. The
//! other cases are edits of that text, made in the test.
//!
//! Gate map (#4127): covers camcraft_kernel::step_assembly (StepAssembly,
//! read_step_assembly) and camcraft_kernel::solidcore_step (the paths that
//! read_step and import_step hand out).

use camcraft_kernel::KernelError;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::read_step;
use camcraft_kernel::step_assembly::{AssemblyPath, NoAssemblyPath, StepAssembly, read_step_assembly};
use solidcore::kernel::CancelToken;

use super::{fixture, import};

const PART: u64 = 210;
const STOCK: u64 = 394;

fn machine() -> String {
    String::from_utf8_lossy(&fixture("machine_two_levels.step")).into_owned()
}

/// The file with `from` (found one time) replaced by `to`.
#[track_caller]
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "'{from}' is not in the file one time");
    text.replacen(from, to, 1)
}

/// The file without the occurrence that has no name: each body is then
/// placed one time, at the identity.
fn placed_once() -> String {
    let text = machine();
    let (Some(from), Some(to)) = (text.find("#481="), text.find("ENDSEC;\nEND-ISO")) else {
        panic!("machine_two_levels.step has no #481 before its end");
    };
    format!("{}{}", &text[..from], &text[to..])
}

#[track_caller]
fn assembly(text: &str) -> StepAssembly {
    match read_step_assembly(text.as_bytes(), &CancelToken::new()) {
        Ok(a) => a,
        Err(e) => panic!("the assembly was not read: {e}"),
    }
}

/// `product` or `product<instance#occurrence>` for each level, joined by `/`.
fn written(path: &AssemblyPath) -> String {
    let levels: Vec<String> = path
        .levels
        .iter()
        .map(|l| match l.occurrence {
            None => l.product.clone(),
            Some(o) => format!("{}<{}#{o}>", l.product, l.instance),
        })
        .collect();
    levels.join("/")
}

#[track_caller]
fn paths(a: &StepAssembly, item: u64) -> Vec<String> {
    match a.paths(item) {
        Ok(p) => p.iter().map(written).collect(),
        Err(e) => panic!("body #{item}: {e}"),
    }
}

const BASE_PATH: &str = "machine/base<base:1#451>";
const SLIDE_PATHS: [&str; 2] = ["machine/axes<axes:1#461>/slide<slide:1#471>", "machine/axes<axes:1#461>/slide<#481>"];

#[test]
fn each_instance_of_a_body_has_its_own_path_from_the_root() {
    let a = assembly(&machine());
    assert_eq!(a.bodies().collect::<Vec<_>>(), [(PART, "Part"), (STOCK, "Stock")]);
    assert_eq!(paths(&a, PART), [BASE_PATH]);
    // The product used two times: one path for each instance, and the
    // occurrence with no name is an instance like the named one.
    assert_eq!(paths(&a, STOCK), SLIDE_PATHS);
    let unnamed = match a.paths(STOCK) {
        Ok(p) => p[1].levels[2].clone(),
        Err(e) => panic!("{e}"),
    };
    assert_eq!((unnamed.product.as_str(), unnamed.instance.as_str(), unnamed.occurrence), ("slide", "", Some(481)));
}

#[test]
fn a_path_says_which_subassembly_holds_the_body() {
    let a = assembly(&machine());
    let under = |item: u64, name: &str| match a.paths(item) {
        Ok(p) => p.iter().filter(|p| p.names(name)).count(),
        Err(e) => panic!("{e}"),
    };
    assert_eq!((under(PART, "axes"), under(STOCK, "axes")), (0, 2));
    assert_eq!((under(PART, "base:1"), under(STOCK, "slide:1")), (1, 1));
    assert_eq!((under(PART, "machine"), under(STOCK, "machine")), (1, 2));
}

#[test]
fn the_read_keeps_its_refusal_of_placed_copies_and_still_names_each_path() {
    let text = machine();
    // #6707 stands: the body placed two times is not imported.
    match import(text.as_bytes()) {
        Ok(i) => panic!("imported {} solid(s) instead of refusing", i.solids.len()),
        Err(msg) => assert!(
            msg.contains("'Stock' is placed 2 times by the file's assembly: placed copies are not imported yet"),
            "{msg}"
        ),
    }
    let read = match read_step(&mut SolidcoreKernel::default(), text.as_bytes(), &CancelToken::new()) {
        Ok(r) => r,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(read.solids.iter().map(|s| s.item).collect::<Vec<_>>(), [PART]);
    assert_eq!(read.refused.iter().map(|r| r.item).collect::<Vec<_>>(), [STOCK]);
    assert_eq!(paths(&read.assembly, PART), [BASE_PATH]);
    assert_eq!(paths(&read.assembly, STOCK), SLIDE_PATHS);
}

#[test]
fn a_file_placed_one_time_imports_in_millimetres_with_a_path_for_each_solid() {
    let i = match import(placed_once().as_bytes()) {
        Ok(i) => i,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(i.length_units_mm, [25.4], "the file is in inches");
    let mut got: Vec<(String, Vec<String>, [f64; 3])> = i
        .solids
        .iter()
        .map(|s| {
            let size = [0, 1, 2].map(|a| s.measure.max[a] - s.measure.min[a]);
            (s.name.clone(), paths(&i.assembly, s.item), size)
        })
        .collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    let names: Vec<(&str, &[String])> = got.iter().map(|(n, p, _)| (n.as_str(), p.as_slice())).collect();
    assert_eq!(
        names,
        [
            ("Part", &[BASE_PATH.to_string()][..]),
            ("Stock", &["machine/axes<axes:1#461>/slide<slide:1#471>".to_string()][..])
        ]
    );
    // The file writes the boxes as 40 x 30 x 10 and 60 x 50 x 5 inches.
    for ((name, _, size), want) in got.iter().zip([PART_MM, STOCK_MM]) {
        for a in 0..3 {
            assert!((size[a] - want[a]).abs() < 1e-6, "{name}: {size:?} mm, want {want:?} mm");
        }
    }
    // The solids part by subassembly name.
    let in_axes: Vec<&str> = i
        .solids
        .iter()
        .filter(|s| i.assembly.paths(s.item).is_ok_and(|p| p.iter().any(|p| p.names("axes"))))
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(in_axes, ["Stock"]);
}

const PART_MM: [f64; 3] = [1016.0, 762.0, 254.0];
const STOCK_MM: [f64; 3] = [1524.0, 1270.0, 127.0];

#[test]
fn a_file_with_one_product_gives_each_body_one_root_path() {
    let a = assembly(&String::from_utf8_lossy(&fixture("two_root_bodies.step")));
    assert_eq!(paths(&a, PART), ["multi"]);
    assert_eq!(paths(&a, STOCK), ["multi"]);
    let root = match a.paths(PART) {
        Ok(p) => p[0].levels[0].clone(),
        Err(e) => panic!("{e}"),
    };
    assert_eq!((root.instance.as_str(), root.occurrence), ("", None));
}

#[test]
fn a_mapped_item_of_a_shape_that_is_no_products_own_belongs_to_its_product() {
    // `slide` lists its solid's representation by a mapped item, not by a
    // relationship: the solid is still the slide's.
    let text = edit(
        &machine(),
        "#428=SHAPE_REPRESENTATION_RELATIONSHIP('','',#425,#427);",
        "#428=REPRESENTATION_MAP(#13,#427);\n#429=MAPPED_ITEM('',#428,#13);",
    );
    let text = edit(&text, "#425=SHAPE_REPRESENTATION('slide',(#13),#9);", "#425=SHAPE_REPRESENTATION('slide',(#13,#429),#9);");
    let a = assembly(&text);
    assert_eq!(paths(&a, STOCK), SLIDE_PATHS);
    assert_eq!(paths(&a, PART), [BASE_PATH]);
}

#[test]
fn a_body_placed_by_a_mapped_item_of_another_products_shape_has_no_path() {
    // `machine` also places the shape of `slide` by a mapped item.
    let text = edit(&machine(), "#18=SHAPE_REPRESENTATION('machine',(#13),#9);", "#18=SHAPE_REPRESENTATION('machine',(#13,#491),#9);");
    let text = edit(&text, "#430=", "#490=REPRESENTATION_MAP(#13,#425);\n#491=MAPPED_ITEM('',#490,#13);\n#430=");
    let a = assembly(&text);
    assert_eq!(a.paths(STOCK), Err(NoAssemblyPath::MappedAssembly));
    assert_eq!(paths(&a, PART), [BASE_PATH], "the other body keeps its path");
    let said = NoAssemblyPath::MappedAssembly.to_string();
    assert!(said.starts_with("no assembly path: ") && said.contains("mapped item"), "{said}");
}

#[test]
fn a_body_that_no_product_lists_has_no_path() {
    // `base` loses the link from its shape to the solid's representation.
    let text = edit(&machine(), "#408=SHAPE_REPRESENTATION_RELATIONSHIP('','',#405,#407);\n", "");
    let a = assembly(&text);
    assert_eq!(a.paths(PART), Err(NoAssemblyPath::NoProduct));
    assert_eq!(paths(&a, STOCK), SLIDE_PATHS);
    assert_eq!(a.paths(9_999), Err(NoAssemblyPath::NoProduct), "an id that is no body");
    assert_eq!(NoAssemblyPath::NoProduct.to_string(), "no assembly path: no product of the file lists this body");
}

#[test]
fn an_occurrence_of_a_kind_that_is_not_read_leaves_the_file_without_paths() {
    let text = edit(&machine(), "#481=NEXT_ASSEMBLY_USAGE_OCCURRENCE(", "#481=PROMISSORY_USAGE_OCCURRENCE(");
    let a = assembly(&text);
    for item in [PART, STOCK] {
        match a.paths(item) {
            Err(NoAssemblyPath::Unread(why)) => assert_eq!(
                why,
                "#481 is a PROMISSORY_USAGE_OCCURRENCE that the reader does not take as an occurrence"
            ),
            other => panic!("body #{item}: {other:?}"),
        }
    }
}

#[test]
fn an_occurrence_written_as_a_complex_instance_leaves_the_file_without_paths() {
    let text = edit(
        &machine(),
        "#481=NEXT_ASSEMBLY_USAGE_OCCURRENCE('NAUO481','','',#413,#423,$);",
        "#481=(ASSEMBLY_COMPONENT_USAGE($)NEXT_ASSEMBLY_USAGE_OCCURRENCE()PRODUCT_DEFINITION_RELATIONSHIP('NAUO481','','',#413,#423)PRODUCT_DEFINITION_USAGE());",
    );
    let a = assembly(&text);
    for item in [PART, STOCK] {
        match a.paths(item) {
            Err(NoAssemblyPath::Unread(why)) => assert!(!why.is_empty()),
            other => panic!("body #{item}: {other:?}"),
        }
    }
}

#[test]
fn a_structure_that_cannot_be_read_leaves_the_file_without_paths() {
    let text = edit(&machine(), "#485=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#484,", "#485=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION($,");
    let a = assembly(&text);
    match a.paths(STOCK) {
        Err(e @ NoAssemblyPath::Unread(_)) => {
            let said = e.to_string();
            assert!(said.starts_with("no assembly path: the file's assembly structure is not read ("), "{said}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(a.paths(PART), a.paths(STOCK), "no body of the file has a path");
}

#[test]
fn a_higher_usage_occurrence_adds_no_path() {
    let text = edit(
        &machine(),
        "#430=",
        "#495=SPECIFIED_HIGHER_USAGE_OCCURRENCE('top slide','top slide','',#16,#423,$,#461,#471);\n#430=",
    );
    assert_eq!(paths(&assembly(&text), STOCK), SLIDE_PATHS);
}

#[test]
fn a_higher_usage_occurrence_over_a_subassembly_adds_no_rootless_path() {
    // The SHUO names `axes`, which holds `slide`: the instances below it are
    // not placed by the tree, so they give no path with a missing root.
    let text = edit(
        &machine(),
        "#430=",
        "#495=SPECIFIED_HIGHER_USAGE_OCCURRENCE('top axes','top axes','',#16,#413,$,#461,#471);\n#430=",
    );
    let a = assembly(&text);
    assert_eq!(paths(&a, STOCK), SLIDE_PATHS);
    assert_eq!(paths(&a, PART), [BASE_PATH]);
}

#[test]
fn a_body_that_two_products_list_has_its_paths_in_the_order_of_the_tree() {
    // The root also places `slide` before `base` (the lower occurrence id),
    // and `base` also lists "Stock": the instances of `base` and `slide`
    // come out in the order of the tree, not grouped by product.
    let text = edit(&machine(), "#411=", "#409=NEXT_ASSEMBLY_USAGE_OCCURRENCE('slide:top','slide:top','',#16,#423,$);\n#411=");
    let text = edit(&text, "('base',(#210,#13),#9)", "('base',(#210,#394,#13),#9)");
    let a = assembly(&text);
    assert_eq!(paths(&a, STOCK), ["machine/slide<slide:top#409>", BASE_PATH, SLIDE_PATHS[0], SLIDE_PATHS[1]]);
}

#[test]
fn the_root_level_is_named_by_its_product_only() {
    // The root has no occurrence, so its empty instance name names nothing;
    // an occurrence with no name is still named by its empty name.
    let a = assembly(&machine());
    let empty = |item: u64| match a.paths(item) {
        Ok(p) => p.iter().map(|p| p.names("")).collect::<Vec<_>>(),
        Err(e) => panic!("{e}"),
    };
    assert_eq!(empty(PART), [false]);
    assert_eq!(empty(STOCK), [false, true]);
}

#[test]
fn the_path_read_keeps_the_bounds_of_the_step_read() {
    let stop = CancelToken::new();
    match read_step_assembly(b"", &stop) {
        Err(KernelError::InvalidInput { op: "read_step_assembly", detail }) => assert_eq!(detail, "empty file"),
        other => panic!("{other:?}"),
    }
    match read_step_assembly(b"ISO-10303-21;\nHEADER;\nnot a header", &stop) {
        Err(KernelError::InvalidInput { op: "read_step_assembly", .. }) => {}
        other => panic!("{other:?}"),
    }
    match read_step_assembly(b"ISO-10303-21;\nHEADER;\n\xff", &stop) {
        Err(KernelError::InvalidInput { op: "read_step_assembly", detail }) => {
            assert!(detail.starts_with("not valid UTF-8 text ("), "{detail}")
        }
        other => panic!("{other:?}"),
    }
    let over = vec![b' '; camcraft_kernel::solidcore_step::MAX_STEP_BYTES + 1];
    match read_step_assembly(&over, &stop) {
        Err(KernelError::InvalidInput { op: "read_step_assembly", detail }) => {
            assert_eq!(detail, "67108865 bytes is past the 67108864-byte limit")
        }
        other => panic!("{other:?}"),
    }
    stop.cancel();
    match read_step_assembly(machine().as_bytes(), &stop) {
        Err(KernelError::TimedOut { op: "read_step_assembly", stage }) => assert_eq!(stage, "before parsing"),
        other => panic!("{other:?}"),
    }
}
