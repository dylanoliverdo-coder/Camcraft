//! #6655: two bodies in one file, each in a representation context that
//! states its own tolerance, as SolidCraft writes bodies of unequal
//! accuracy. Each solid keeps the vertex gap limit of its own contexts
//! (the least when more than one representation lists it).
//! Gate map (M4.4): covers camcraft_kernel::solidcore_step (import_step),
//! camcraft_kernel::step_vertex_gap (VertexGapLimit::for_item) and
//! camcraft_kernel::step_length_units (LengthUnits::contexts).

use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use solidcore::kernel::CancelToken;

use super::{BOX, names_limit};

/// Which of the two bodies of [`two_body_box`] has the moved vertex.
#[derive(Clone, Copy)]
enum Moved {
    /// The body of the file's first context (`#10`, items `#16`...).
    Loose,
    /// The body of its own, second context (`#1010`, items `#1016`...).
    Fine,
}

/// Each entity reference `#n` of `line` as `#(n + by)`.
fn shift_ids(line: &str, by: u64) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut rest = line;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let n: u64 = rest[..digits].parse().expect("an entity id after #");
        out.push_str(&(n + by).to_string());
        rest = &rest[digits..];
    }
    out.push_str(rest);
    out
}

/// The unit box twice in one mm file, as SolidCraft writes bodies of
/// unequal accuracy (#6655): the first body sits in the file's context,
/// which states `loose` mm (no uncertainty when `None`), and a copy moved
/// 2 mm in +X sits in a second context of its own, which states `fine` mm.
/// One corner vertex of the `moved` body sits `gap_mm` off its edge ends
/// (in -Y). Our own modification of box.step (ISO 10303-21, -42, -43).
fn two_body_box(gap_mm: f64, loose: Option<f64>, fine: f64, moved: Moved) -> String {
    two_body_box_with(gap_mm, loose, fine, moved, "")
}

/// [`two_body_box`] with `extra` entity lines added to the data section.
fn two_body_box_with(
    gap_mm: f64,
    loose: Option<f64>,
    fine: f64,
    moved: Moved,
    extra: &str,
) -> String {
    let y = -gap_mm;
    let data: Vec<&str> = BOX.lines().collect();
    let start = data
        .iter()
        .position(|l| l.starts_with("#16 ="))
        .expect("the solid's first entity");
    let end = data
        .iter()
        .position(|l| l.starts_with("#165 ="))
        .expect("the last entity")
        + 1;
    let mut copy = Vec::new();
    for line in &data[start..end] {
        let line = shift_ids(line, 1000);
        // Move the copy 2 mm in +X: every point; directions stay.
        let line = match line.split_once("CARTESIAN_POINT('', (") {
            Some((head, tail)) => {
                let (x, rest) = tail.split_once(',').expect("a point's x");
                let x: f64 = x.trim().parse().expect("a real x");
                format!("{head}CARTESIAN_POINT('', ({:?},{rest}", x + 2.0)
            }
            None => line,
        };
        copy.push(line);
    }
    let mut copy = copy.join("\n");
    let corner = "#1158 = CARTESIAN_POINT('', (2.0, 0.0, 0.0));";
    assert!(copy.contains(corner), "the copy's corner");
    let mut t = BOX.to_string();
    match moved {
        Moved::Loose => {
            let from = "#158 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));";
            assert!(t.contains(from), "the corner edit applies");
            t = t.replace(
                from,
                &format!("#158 = CARTESIAN_POINT('', (0.0, {y:?}, 0.0));"),
            );
        }
        Moved::Fine => {
            copy = copy.replace(
                corner,
                &format!("#1158 = CARTESIAN_POINT('', (2.0, {y:?}, 0.0));"),
            );
        }
    }
    let t = match loose {
        Some(l) => t.replace("1.0E-6, #12", &format!("{l:?}, #12")),
        None => {
            let u = t.replace("    GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#15))\n", "");
            assert_ne!(u, t, "the uncertainty edit applies");
            u
        }
    };
    let second = format!(
        "#1010 = ADVANCED_BREP_SHAPE_REPRESENTATION('', (#1016), #1011);\n\
         #1011 = (\n    GEOMETRIC_REPRESENTATION_CONTEXT(3)\n    GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#1015))\n    \
         GLOBAL_UNIT_ASSIGNED_CONTEXT((#12, #13, #14))\n    REPRESENTATION_CONTEXT('Context #2', '3D Context with UNIT and UNCERTAINTY')\n);\n\
         #1015 = UNCERTAINTY_MEASURE_WITH_UNIT({fine:?}, #12, 'distance_accuracy_value','confusion accuracy');\n\
         #1003 = SHAPE_REPRESENTATION_RELATIONSHIP('', '', #10, #1010);\n{extra}{copy}\nENDSEC;"
    );
    let (head, tail) = t.rsplit_once("ENDSEC;").expect("the data section ends");
    format!("{head}{second}{tail}")
}

/// [`two_body_box`] imported: the vertex gap of each body, in item order,
/// or the refusal.
fn import_two(
    gap_mm: f64,
    loose: Option<f64>,
    fine: f64,
    moved: Moved,
) -> Result<Vec<f64>, String> {
    import_text(&two_body_box(gap_mm, loose, fine, moved))
}

/// A two-body file imported: the vertex gap of each body, in item order,
/// or the refusal.
fn import_text(bytes: &str) -> Result<Vec<f64>, String> {
    let imported = import_step(
        &mut SolidcoreKernel::default(),
        bytes.as_bytes(),
        &CancelToken::new(),
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(imported.solids.len(), 2, "both bodies");
    Ok(imported.solids.iter().map(|s| s.vertex_gap).collect())
}

/// The fine body's own tolerance, as SolidCraft states it (#6655).
const FINE: f64 = 1e-5;

#[test]
fn a_body_keeps_the_limit_that_its_own_context_states() {
    // #6655: a loose body (its context states 0.003 mm) with a gap of
    // 0.0022 mm beside a fine one (1e-5 mm) was held to the fine one's
    // limit (0.001 mm), the least of the file.
    let gaps = import_two(0.0022, Some(0.003), FINE, Moved::Loose)
        .expect("the gap is inside its own context's tolerance");
    assert!((gaps[0] - 0.0022).abs() < 1e-9, "{gaps:?}");
    assert!(gaps[1] < 1e-9, "{gaps:?}");
}

#[test]
fn a_gap_over_the_bodys_own_stated_tolerance_is_refused_by_name() {
    // The loose context states 0.002 mm: both sides of that limit.
    let gaps = import_two(0.0019, Some(0.002), FINE, Moved::Loose).expect("under its own limit");
    assert!((gaps[0] - 0.0019).abs() < 1e-9, "{gaps:?}");
    let reason =
        import_two(0.0021, Some(0.002), FINE, Moved::Loose).expect_err("over its own limit");
    assert!(
        reason.contains("1 of 2 solid item(s) refused; first #16 at check"),
        "{reason}"
    );
    names_limit(&reason, "0.002", "the file states a tolerance of 0.002 mm");
}

#[test]
fn a_fine_body_keeps_its_own_limit_beside_a_loose_one() {
    // The loose context does not lend its tolerance to the fine body.
    let reason =
        import_two(0.0022, Some(0.003), FINE, Moved::Fine).expect_err("over the fine body's limit");
    assert!(
        reason.contains("1 of 2 solid item(s) refused; first #1016 at check"),
        "{reason}"
    );
    names_limit(
        &reason,
        "0.001",
        "the file states a tolerance of 1e-5 mm, under the least limit of 0.001 mm",
    );
}

#[test]
fn a_bodys_own_loose_context_cannot_raise_the_limit_over_its_cap() {
    let gaps =
        import_two(0.008, Some(0.05), FINE, Moved::Loose).expect("a gap under the cap imports");
    assert!((gaps[0] - 0.008).abs() < 1e-9, "{gaps:?}");
    let reason = import_two(0.015, Some(0.05), FINE, Moved::Loose)
        .expect_err("a gap over the cap is refused");
    names_limit(
        &reason,
        "0.01",
        "the file states a tolerance of 0.05 mm, over the cap of 0.01 mm",
    );
}

#[test]
fn a_body_whose_context_states_no_tolerance_takes_the_files_least() {
    // As before #6655: the least tolerance that any context states.
    let reason = import_two(0.0022, None, FINE, Moved::Loose)
        .expect_err("the least is 1e-5 mm, the limit 0.001 mm");
    names_limit(
        &reason,
        "0.001",
        "the file states a tolerance of 1e-5 mm, under the least limit of 0.001 mm",
    );
    let gaps = import_two(0.0022, None, 0.003, Moved::Loose).expect("the least is 0.003 mm");
    assert!((gaps[0] - 0.0022).abs() < 1e-9, "{gaps:?}");
}

#[test]
fn a_body_listed_twice_keeps_the_finer_of_its_contexts() {
    // The fine body is also listed by a representation in the loose
    // context (#11, 0.003 mm), before and after its own by entity id. Its
    // limit stays the least of its contexts: 0.001 mm (1e-5 mm stated).
    for extra in [
        "#500 = SHAPE_REPRESENTATION('', (#1016), #11);\n",
        "#5000 = SHAPE_REPRESENTATION('', (#1016), #11);\n",
    ] {
        let text = two_body_box_with(0.0022, Some(0.003), FINE, Moved::Fine, extra);
        let reason = import_text(&text).expect_err("over the finer context's limit");
        assert!(reason.contains("first #1016 at check"), "{extra}: {reason}");
        names_limit(
            &reason,
            "0.001",
            "the file states a tolerance of 1e-5 mm, under the least limit of 0.001 mm",
        );
    }
}
