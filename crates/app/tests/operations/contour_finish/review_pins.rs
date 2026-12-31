//! Review pins for #4303: explicit entry feeds, support refusals and the command work bound.
//! Provenance: the public issue contract and synthetic fixtures from the parent suite.
//! Gate map: covers app::operation (generate, heights_sel), app::commands, motion::machining2d.

use super::*;

#[test]
fn a_second_dive_keeps_the_explicit_entry_plunge_feed() {
    let (world, _history) = world();
    let finish = ContourFinish {
        allowance: 0.3,
        passes: 2,
        spring_passes: 1,
    };
    let mut params = contour(Some(finish), Some(650.0), 0);
    if let OpParams::Contour { links, .. } = &mut params {
        links.approach.plunge_feed = 123.0;
    }
    let path = generate(&world, hole(&world), params).expect("finish bands");
    assert!(
        path.notes
            .iter()
            .any(|note| note.contains("second dive at the pass start")),
        "the fixture must reach the fallback"
    );
    let plunges: Vec<_> = path
        .moves
        .iter()
        .filter(|m| {
            m.kind == MoveKind::Plunge
                && m.to.z < m.from.z
                && m.from.x == m.to.x
                && m.from.y == m.to.y
        })
        .collect();
    assert!(
        !plunges.is_empty(),
        "the fixture must include entry plunges"
    );
    for plunge in plunges {
        assert_eq!(
            plunge.feed,
            Some(123.0),
            "every axial entry must keep the explicit feed: {plunge:?}"
        );
    }
}

#[test]
fn the_command_door_refuses_excessive_finish_work_before_create_or_edit() {
    let (world, mut history) = world();
    let src = hole(&world);
    let plain = contour(None, None, 0);
    history.execute(
        &world,
        CreateOperation::new(&world, "C1", TOOL, src.clone(), plain).expect("create"),
    );
    let mut params = contour(
        Some(ContourFinish {
            allowance: 0.3,
            passes: 64,
            spring_passes: 4,
        }),
        None,
        0,
    );
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 0.001;
    }
    let err = CreateOperation::new(&world, "TooMuch", TOOL, src, params.clone())
        .err()
        .expect("refuse excessive finish work at creation");
    assert!(err.to_string().contains("pass bound"), "{err}");
    assert!(
        model::find_by_name(&world, "TooMuch").is_none(),
        "a refused command must not create an operation"
    );
    let err = EditOperationParams::new(&world, "C1", params)
        .err()
        .expect("refuse excessive finish work at edit");
    assert!(err.to_string().contains("pass bound"), "{err}");
}

fn expect_finish_refusal(world: &World, operation: Operation, form: &str) {
    let err = operation::generate(world, &operation, "").expect_err("unsupported finish form");
    let message = err.to_string();
    assert!(
        message.contains("the finish sequence cuts picked closed rings, picked open runs or a whole-model source, not"),
        "{message}"
    );
    assert!(message.contains(form), "expected {form}: {message}");
}

#[test]
fn finish_sequences_refuse_control_and_wear_compensation_by_name() {
    use camcraft_app::links::Compensation;
    let (world, _history) = world();
    for compensation in [Compensation::Control, Compensation::Wear] {
        let mut params = contour(Some(ContourFinish::DEFAULT), None, 0);
        if let OpParams::Contour { links, .. } = &mut params {
            links.approach.compensation = compensation;
        }
        expect_finish_refusal(&world, op(hole(&world), params), "compensation");
    }
}

#[test]
fn finish_sequences_refuse_tilt_by_name() {
    let (world, _history) = world();
    let mut params = contour(Some(ContourFinish::DEFAULT), None, 0);
    if let OpParams::Contour { tilt, .. } = &mut params {
        *tilt = Some(operation::Tilt {
            basis_version: 1,
            a_deg: 10.0,
            b_deg: 0.0,
            origin: [0.0; 3],
        });
    }
    expect_finish_refusal(&world, op(hole(&world), params), "3+2 tilt");
}

#[test]
fn finish_sequences_refuse_protected_items_by_name() {
    let (world, mut history) = world();
    history.execute(
        &world,
        ImportModel::from_mesh(
            "remote",
            cube(
                Point3::new(100.0, 100.0, 0.0),
                Point3::new(110.0, 110.0, 20.0),
            ),
        ),
    );
    let entity = model::find_by_name(&world, "remote").expect("remote model");
    let features = model::features_of(&world, &entity).expect("remote features");
    let face = features.faces.first().expect("remote face").id;
    let mut operation = op(hole(&world), contour(Some(ContourFinish::DEFAULT), None, 0));
    operation.area.do_not_touch = operation::DoNotTouch {
        clearance: 0.1,
        picks: vec![GeoSel {
            entity: "remote".into(),
            feature: FeatureSel::Face(face),
        }],
    };
    expect_finish_refusal(&world, operation, "'Do not touch' items");
}

#[test]
fn finish_sequences_refuse_dxf_sketches_by_name() {
    use camcraft_app::commands::{DxfOptions, ImportDxf};
    let (world, mut history) = world();
    let name = format!("camcraft-finish-form-{}", std::process::id());
    let path = std::env::temp_dir().join(format!("{name}.dxf"));
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-10\n20\n-10\n10\n10\n20\n-10\n10\n10\n20\n10\n10\n-10\n20\n10\n0\nENDSEC\n0\nEOF\n";
    std::fs::write(&path, dxf).expect("write DXF fixture");
    let command = ImportDxf::new(&world, None, &path, &DxfOptions::default()).expect("import DXF");
    history.execute(&world, command);
    std::fs::remove_file(&path).expect("remove DXF fixture");
    let src = SrcRef::Selection(vec![GeoSel {
        entity: name,
        feature: FeatureSel::SketchLayer("cut".into()),
    }]);
    expect_finish_refusal(
        &world,
        op(src, contour(Some(ContourFinish::DEFAULT), None, 0)),
        "DXF sketch source",
    );
}

#[test]
fn finish_sequences_refuse_open_boundaries_by_name() {
    let (world, _history) = world();
    let src = hole(&world);
    let SrcRef::Selection(picks) = src.clone() else {
        panic!("picked hole")
    };
    let mut operation = op(src, contour(Some(ContourFinish::DEFAULT), None, 0));
    operation.area.open = Some(operation::OpenBoundary {
        picks,
        side: operation::ChainSide::Inside,
    });
    expect_finish_refusal(&world, operation, "open boundary");
}

#[test]
fn the_work_bound_counts_the_top_level_when_material_stands_above_top() {
    let (world, _history) = world();
    let src = hole(&world);
    let finish = ContourFinish {
        allowance: 0.3,
        passes: 9,
        spring_passes: 0,
    };
    let mut params = contour(Some(finish), None, 0);
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 0.001;
    }
    assert!(
        CreateOperation::new(&world, "AtBound", TOOL, src.clone(), params.clone()).is_ok(),
        "100,000 passes stay within the bound"
    );
    if let OpParams::Contour {
        top_z,
        bottom_z,
        links,
        ..
    } = &mut params
    {
        *top_z = Height::fixed(19.0);
        *bottom_z = Height::fixed(9.0);
        links.approach.equal_steps = true;
    }
    let err = CreateOperation::new(&world, "OverBound", TOOL, src, params)
        .err()
        .expect("material above top adds a level");
    assert!(err.to_string().contains("pass bound"), "{err}");
}
