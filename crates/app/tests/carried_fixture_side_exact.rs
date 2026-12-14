//! #1805: a fixture can contact a machined face after a side-on carry.
//! Provenance: our own flat-tool wall and contacting rectangular fixture.
//! Gate map (#1805): covers app::fixture_carried (mesh_penetration), app::stock_sim (stock_grid),
//! camcraft_sim::stock_sim (carry_side, carried).

use camcraft_app::fixture::FixtureBox;
use camcraft_app::fixture_carried::{MESH_VISIT_BUDGET, mesh_penetration};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::fixture_mesh::FixtureMesh;
use camcraft_sim::geometry::{Point3, cube};
use camcraft_sim::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, SimOp};

fn penetration(body: &Body, fixture: &FixtureBox) -> Option<f64> {
    let mesh = FixtureMesh::build(&cube(fixture.min, fixture.max).facets).expect("fixture mesh");
    let mut budget = MESH_VISIT_BUDGET;
    mesh_penetration(body, fixture, &mesh, &mut budget)
}

#[test]
fn a_fixture_touching_the_turned_machined_wall_is_contact() {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 12.0, 10.0, 6.0, 1.0).expect("block"),
        0.0,
    ));
    // A radius-2 tool at y 8.2 cuts a wall at y 6.2 above the floor z 2.
    let moves = [Move::new(
        MoveKind::Feed,
        Point3::new(-3.0, 8.2, 2.0),
        Point3::new(15.0, 8.2, 2.0),
        Some(300.0),
    )];
    stock
        .simulate(&[SimOp {
            moves: &moves,
            radius: 2.0,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("contour");
    let turn = CarryTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        [0.0; 3],
    )
    .expect("side turn");
    let body = stock
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let contact = FixtureBox {
        min: Point3::new(2.0, -5.0, 6.2),
        max: Point3::new(10.0, -3.0, 8.0),
    };
    assert_eq!(
        penetration(&body, &contact),
        None,
        "the fixture touches the real machined face at z 6.2"
    );
    let collision = FixtureBox {
        min: Point3::new(2.0, -5.0, 6.0),
        max: contact.max,
    };
    assert!(
        penetration(&body, &collision).is_some(),
        "moving the fixture 0.2 mm into the wall must still be refused"
    );
}

#[test]
fn a_fixture_fits_the_turned_cavity_but_not_the_material_beside_it() {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 12.0, 10.0, 6.0, 1.0).expect("block"),
        0.0,
    ));
    let moves = [Move::new(
        MoveKind::Feed,
        Point3::new(-3.0, 5.0, 2.0),
        Point3::new(15.0, 5.0, 2.0),
        Some(300.0),
    )];
    stock
        .simulate(&[SimOp {
            moves: &moves,
            radius: 1.0,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("pocket");
    let turn = CarryTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        [0.0; 3],
    )
    .expect("side turn");
    let body = stock
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let in_cavity = FixtureBox {
        min: Point3::new(2.0, -5.0, 4.2),
        max: Point3::new(10.0, -3.0, 5.8),
    };
    assert_eq!(
        penetration(&body, &in_cavity),
        None,
        "the cavity remains empty for workholding"
    );
    let in_material = FixtureBox {
        min: Point3::new(2.0, -5.0, 3.8),
        max: in_cavity.max,
    };
    assert!(
        penetration(&body, &in_material).is_some(),
        "the fixture crosses the cavity wall by 0.2 mm"
    );
}

#[test]
fn the_app_stock_grid_keeps_cut_history_through_placement_and_first_carry() {
    use camcraft_app::commands::{History, SetStock};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use camcraft_app::stock_sim::stock_grid;
    use camcraft_app::world::new_world;
    use camcraft_sim::geo2d::Point2;
    use camcraft_sim::stock_sim::Stock;

    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 12.0,
                dy: 10.0,
                dz: 6.0,
            },
            Location {
                pos: Point3::new(6.0, 5.0, -2.0),
                ..Default::default()
            },
        )
        .expect("stock"),
    );
    let grid = stock_grid(&world, None, 8.0).expect("placed stock grid");
    assert_eq!(
        (grid.x0, grid.y0, grid.stock_z, grid.cell),
        (0.0, 0.0, 4.0, 1.0)
    );
    // The app's Held::Plain path cuts this grid before first_body supplies
    // the finite stock floor at the first setup change.
    let mut plain = Stock::Column(grid);
    let moves = [Move::new(
        MoveKind::Feed,
        Point3::new(-3.0, 8.2, 0.0),
        Point3::new(15.0, 8.2, 0.0),
        Some(300.0),
    )];
    plain
        .simulate(&[SimOp {
            moves: &moves,
            radius: 2.0,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("contour");
    let body = Body::on_floor(plain.column().expect("column grid").clone(), -2.0);
    let turn = CarryTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        [0.0; 3],
    )
    .expect("side turn");
    let carried = CarriedStock::Column(body)
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let k = carried.dex.col(Point2::new(5.5, -2.5)).expect("column");
    let top = carried.dex.top_at(k);
    assert!(
        (top - 6.2).abs() <= 0.01 && top >= 6.2 - 1e-9,
        "placed stock wall is {top}, expected 6.2"
    );
}

#[test]
fn a_budget_hull_is_not_a_finished_side_wall() {
    let block = Dexel::block(-3.2, 0., 40., 100., 0., 0.1875).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, -10.));
    let pass = |x, y, end, z| {
        Move::new(
            MoveKind::Feed,
            Point3::new(x, y, z),
            Point3::new(x, end, z),
            Some(200.),
        )
    };
    let mut moves = vec![pass(-4., -5., 28., -5.)];
    // Fill the global broad-phase budget away from the support.
    moves.extend((0..1200).map(|_| pass(30., 40., 100., -10.)));
    stock
        .simulate(&[SimOp {
            moves: &moves,
            radius: 4.,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("mill");
    let turn =
        CarryTurn::from_matrix([[0., 1., 0.], [0., 0., 1.], [1., 0., 0.]], [0.; 3]).expect("side");
    let body = stock
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let seat = |z| FixtureBox {
        min: Point3::new(1., -3., -2.),
        max: Point3::new(19., -1., z),
    };
    let k = body
        .dex
        .col(camcraft_sim::geo2d::Point2::new(10., -2.))
        .expect("column");
    assert!(body.floor_at(k) < -0.05, "exercise the fallback hull");
    assert_eq!(penetration(&body, &seat(0.)), None);
    assert!(penetration(&body, &seat(0.05)).is_some());
}

#[test]
fn turned_arc_bounds_preserve_the_inner_web_and_floor() {
    use camcraft_sim::cl::{ArcMove, ArcPlane};
    use camcraft_sim::geo2d::Point2;
    use camcraft_sim::stock_sim::RegionStock;
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0., 0., 12., 12., 6., 0.5).expect("stock"),
        0.,
    ));
    let mut arc = Move::new(
        MoveKind::Feed,
        Point3::new(8., 0., 2.),
        Point3::new(0., 8., 2.),
        Some(320.),
    );
    arc.arc = Some(ArcMove {
        center: Point2::new(0., 0.),
        ccw: true,
        plane: ArcPlane::Xy,
    });
    stock
        .simulate(&[SimOp {
            moves: &[arc],
            radius: 2.,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("arc");
    let turn =
        CarryTurn::from_matrix([[1., 0., 0.], [0., 0., -1.], [0., 1., 0.]], [0.; 3]).expect("turn");
    let b = stock
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let empty = |x, y, z| {
        let mut budget = 1000;
        matches!(
            b.classify_region(x, y, z, 0., 0., &mut budget),
            RegionStock::Empty
        )
    };
    assert!(!empty((3., 4.), (-5., -3.), (3., 4.)), "inside arc radius");
    assert!(!empty((5., 6.), (-5., -1.), (5., 6.)), "crosses floor");
    assert!(!empty((5., 6.), (-5., -3.), (5., 9.)), "outside arc");
    assert!(
        empty((5., 6.), (-5., -3.), (5., 6.)),
        "box in the arc sweep"
    );
}

#[test]
fn a_side_pass_removes_only_its_travel_through_a_tall_box() {
    use camcraft_sim::stock_sim::RegionStock;
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0., 0., 12., 12., 6., 0.5).expect("stock"),
        0.,
    ));
    let pass = |a, b| {
        Move::new(
            MoveKind::Feed,
            Point3::new(6., a, 2.),
            Point3::new(6., b, 2.),
            Some(200.),
        )
    };
    stock
        .simulate(&[SimOp {
            moves: &[pass(1., 6.), pass(11., 6.)],
            radius: 2.,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("mill");
    let turn =
        CarryTurn::from_matrix([[1., 0., 0.], [0., 0., -1.], [0., 1., 0.]], [0.; 3]).expect("turn");
    let b = stock
        .carry_through(&turn)
        .expect("carry")
        .into_body()
        .expect("body");
    let air = |x, y, z| {
        let mut budget = 1000;
        matches!(
            b.classify_region(x, y, z, 0., 0., &mut budget),
            RegionStock::Empty
        )
    };
    // A gap in either dimension or a cut too shallow must remain unresolved.
    assert!(!air((3.9, 7.9), (-5., -3.), (2., 9.)));
    assert!(!air((4.1, 7.9), (-5., -1.), (2., 9.)));
    assert!(!air((4.01, 7.99), (-5., -3.), (0., 9.)));
    assert!(air((4.1, 7.9), (-5., -3.), (2., 9.)));
}
