//! Provenance: our own refusal summaries over cached verify warnings (#5490).

use super::*;
use crate::state::State;
use camcraft_app::schema::Toolpath;

fn with_warnings(operations: &[(&str, &[Warning])]) -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let seed = model::find_by_name(&state.world, "Contour1").expect("seed operation");
    let operation = model::operation_of(&state.world, &seed).expect("operation");
    for (name, warnings) in operations {
        let entity = model::find_by_name(&state.world, name)
            .unwrap_or_else(|| model::spawn(&state.world, name));
        entity
            .entity_view(&state.world)
            .set(operation.clone())
            .set(Toolpath::new(Default::default(), warnings.to_vec()));
    }
    state
}

fn mounted_reason(lines: &[String]) -> String {
    format!(
        "post blocked - Mill: Fanuc: {} warning(s): {}",
        lines.len(),
        lines.join("; ")
    )
}

#[test]
fn post_refusal_groups_92_consecutive_findings_of_one_kind() {
    let warnings: Vec<_> = (48..=139)
        .map(|at| Warning::ShankHit { at, part: false })
        .collect();
    let state = with_warnings(&[("Contour1", &warnings)]);
    let lines: Vec<_> = warnings
        .iter()
        .map(|warning| format!("Contour1: {warning}"))
        .collect();
    let summary = from_reason(&state.world, &mounted_reason(&lines)).expect("matched findings");
    assert_eq!(
        summary.findings,
        ["Contour1: shank/holder collides with uncut stock on moves 48-139 (92 moves)",]
    );
}

#[test]
fn post_refusal_groups_only_equivalent_findings_on_the_same_operation() {
    let contour = [
        Warning::ShankHit { at: 8, part: false },
        Warning::ShankHit { at: 4, part: false },
        Warning::ShankHit { at: 5, part: false },
        Warning::ShankHit { at: 4, part: false },
        Warning::ShankHit { at: 4, part: true },
        Warning::HolderHit {
            at: 4,
            part: false,
            short_mm: 0.5,
        },
        Warning::HolderHit {
            at: 5,
            part: false,
            short_mm: 0.7,
        },
        Warning::Crossing { moves: [4, 8] },
    ];
    let finishing = [
        Warning::ShankHit { at: 4, part: false },
        Warning::ShankHit { at: 5, part: false },
    ];
    let name = "Contour2: finishing";
    let state = with_warnings(&[("Contour1", &contour), (name, &finishing)]);
    let lines = contour
        .iter()
        .map(|warning| format!("Contour1: {warning}"))
        .chain(finishing.iter().map(|warning| format!("{name}: {warning}")))
        .chain(["Post engine: unsupported setting".to_owned()])
        .collect::<Vec<_>>();
    let summary = from_reason(&state.world, &mounted_reason(&lines)).expect("matched findings");
    assert_eq!(
        summary.findings,
        [
            "Contour1: shank/holder collides with uncut stock on moves 4-5, 8 (3 moves, 4 findings)",
            "Contour1: shank/holder at move 4 collides with the part or an island",
            "Contour1: holder body at move 4 rubs the uncut stock - 0.500 mm short of clearance",
            "Contour1: holder body at move 5 rubs the uncut stock - 0.700 mm short of clearance",
            "Contour1: feed moves 4 and 8 cross in XY at shared depth",
            "Contour2: finishing: shank/holder collides with uncut stock on moves 4-5 (2 moves)",
            "Post engine: unsupported setting",
        ]
    );
}

#[test]
fn post_refusal_requires_a_reported_body_hit_to_use_the_flute_cause() {
    let flute = Warning::FluteShort {
        at: 4,
        flute_mm: 15.0,
        depth_mm: 32.0,
    };
    let shank = Warning::ShankHit { at: 4, part: false };
    let earlier_hit = Warning::ShankHit { at: 3, part: false };
    let rapid = Warning::RapidInStock { at: 4 };
    let state = with_warnings(&[
        ("Contour1", &[flute, shank, earlier_hit, rapid]),
        ("Contour2", &[shank]),
    ]);
    let report = mounted_reason(&[
        format!("Contour1: {rapid}"),
        format!("Contour1: {earlier_hit}"),
        format!("Contour2: {shank}"),
    ]);
    let summary = from_reason(&state.world, &report).expect("the post reported three findings");
    assert!(summary.cause.is_none());
}

/// #5645: an enclosure reading of the shank is a body finding. It takes
/// the flute cause and groups by move, as a shank hit does.
#[test]
fn post_refusal_reads_a_shank_enclosure_as_a_body_finding() {
    let flute = Warning::FluteShort {
        at: 4,
        flute_mm: 15.0,
        depth_mm: 32.0,
    };
    let enclosure = |at| Warning::ShankEnclosure {
        at,
        part: false,
        over_mm: 1.5,
    };
    let first = enclosure(4);
    let state = with_warnings(&[("Contour1", &[flute, first, enclosure(5)])]);
    let report = mounted_reason(&[
        format!("Contour1: {first}"),
        format!("Contour1: {}", enclosure(5)),
    ]);
    let summary = from_reason(&state.world, &report).expect("matched findings");
    assert!(
        summary.cause.is_some_and(|cause| cause.contains("15 mm flute")),
        "the flute cause explains the enclosure"
    );
    assert_eq!(
        summary.findings,
        [format!("Contour1: {first} — moves 4-5 (2 moves)")]
    );
}

#[test]
fn post_refusal_keeps_compound_diagnostics_and_rejects_ambiguous_boundaries() {
    let chamfer = Warning::StockChamferGouge { at: 4 };
    let deburr = Warning::StockDeburrGouge { at: 4 };
    let rest = Warning::RestUnjudged {
        at: 5,
        cells: 400,
        claims: 10,
    };
    let shank = Warning::ShankHit { at: 4, part: false };
    let warnings = [
        chamfer,
        Warning::StockChamferGouge { at: 5 },
        deburr,
        Warning::StockDeburrGouge { at: 5 },
        rest,
        shank,
        Warning::ShankHit { at: 5, part: false },
    ];
    let state = with_warnings(&[("Contour1", &warnings)]);
    let lines = warnings
        .iter()
        .map(|warning| format!("Contour1: {warning}"))
        .collect::<Vec<_>>();
    let summary =
        from_reason(&state.world, &mounted_reason(&lines)).expect("complete cached matches");
    assert_eq!(
        summary.findings,
        [
            format!("Contour1: {chamfer} — moves 4-5 (2 moves)"),
            format!("Contour1: {deburr} — moves 4-5 (2 moves)"),
            format!("Contour1: {rest}"),
            "Contour1: shank/holder collides with uncut stock on moves 4-5 (2 moves)".to_owned(),
        ]
    );

    let unknown = mounted_reason(&[
        format!("Contour1: {shank}"),
        "Post engine: one clause; another clause".to_owned(),
    ]);
    assert!(
        from_reason(&state.world, &unknown).is_none(),
        "unmatched compound text stays verbatim"
    );

    let name = format!("Contour1: {shank}; finishing");
    let state = with_warnings(&[("Contour1", &[shank]), (&name, &[shank])]);
    let ambiguous = mounted_reason(&[format!("{name}: {shank}")]);
    assert!(
        from_reason(&state.world, &ambiguous).is_none(),
        "an ambiguous report stays verbatim"
    );
}

#[test]
fn post_refusal_parses_live_first_traverse_fixture_warning() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let clamp = model::spawn(&state.world, "Clamp1");
    let facets = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(150.0, 150.0, 0.0),
        camcraft_app::geometry::Point3::new(160.0, 160.0, 100.0),
    )
    .facets
    .to_vec();
    model::set_facets(&state.world, &clamp, facets.into());
    model::set_rev(&state.world, &clamp, 1);
    let tag = camcraft_app::commands::TagFixture::new(&state.world, "Clamp1", None).expect("tag clamp");
    state.history.execute(&state.world, tag);

    let reason = camcraft_app::posting::post_setup_unwritten(&state.world)
        .expect_err("tall fixture must block post without regeneration");
    let summary = from_reason(&state.world, &reason).expect("live FirstTraverseLow must be summarized");
    assert!(
        summary
            .findings
            .iter()
            .any(|line| line.contains("Contour1:") && line.contains("Z100.000")),
        "{:?}",
        summary.findings
    );
}
