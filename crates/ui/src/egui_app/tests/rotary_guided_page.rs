//! #6463, the property panel: the Rotary Guided page. The Passes tab
//! draws the stated axis group, the stepover, cusp height and lateral
//! shift rows and the axial window group, and says in words that the
//! guides steer and do not bound the area; the window arms, applies and
//! undoes; on the Geometry tab two guides picked on a twisted bar read
//! as Guide 1 and Guide 2, and the op generates; a stated lead shows
//! the lead and lag rows. Asserted structurally per crates/ui/AGENTS.md:
//! labels, roles, painted text. No pixels; the one renderer is the
//! opt-in evidence generator for the PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature, quat_from_axis_angle};
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::dialog_tests::page;

const TAU: f64 = std::f64::consts::TAU;
/// The bar's half length and hexagon corner radius.
const HALF_L: f64 = 16.0;
const CORNER_R: f64 = 6.0;

/// The bar's twist: left hand on one half, right hand on the other.
fn phi(s: f64) -> f64 {
    0.08 * s * s / (2.0 * HALF_L)
}

/// A hexagonal bar laid on X whose section turns by `phi` along it, so
/// its corner creases are helical feature chains; wound outward.
fn twisted_bar() -> Vec<Triangle> {
    let n = 64usize;
    let s_of = |i: usize| -HALF_L + 2.0 * HALF_L * i as f64 / n as f64;
    let p = |i: usize, j: usize| {
        let th = phi(s_of(i)) + TAU * (j % 6) as f64 / 6.0;
        Point3::new(s_of(i), CORNER_R * th.cos(), CORNER_R * th.sin())
    };
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..6 {
            f.push(Triangle::new(p(i, j), p(i, j + 1), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i + 1, j)));
        }
    }
    let (lo, hi) = (Point3::new(-HALF_L, 0.0, 0.0), Point3::new(HALF_L, 0.0, 0.0));
    for j in 0..6 {
        f.push(Triangle::new(lo, p(0, j + 1), p(0, j)));
        f.push(Triangle::new(hi, p(n, j), p(n, j + 1)));
    }
    f
}

/// The microARC mill, a d12.4 bar stock laid on X, the twisted bar, the
/// BN-0600 ball and one seeded Rotary Guided "Op", its Passes tab open.
fn opened_guided() -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(w, StockShape::Cylinder { diameter: 12.4, height: 2.0 * HALF_L }, loc).expect("stock");
    state.history.execute(w, stock);
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(w, AddTool::new(w, "BN-0600", ball).expect("tool"));
    state.history.execute(w, ImportModel::from_mesh("bar", Mesh::from_facets(twisted_bar())));
    let params = quick_params(OpType::RotaryGuided as usize);
    let op = CreateOperation::new(w, "Op", "BN-0600", SrcRef::Stock, params).expect("operation");
    state.history.execute(w, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    state
}

/// The chains of the bar's corner `k`: every feature chain whose points
/// all stand on that corner's helix.
fn corner(state: &State, k: usize) -> Vec<GeoSel> {
    let bar = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &bar).expect("features");
    let on = |q: &[f64; 3]| {
        let d = (q[2].atan2(q[1]) - phi(q[0]) - TAU * k as f64 / 6.0).rem_euclid(TAU);
        d.min(TAU - d) < 1e-6 && (q[1].hypot(q[2]) - CORNER_R).abs() < 1e-6
    };
    feature::chains(&f)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        })
        .map(|c| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

fn painted_texts(h: &Harness<'static, State>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

fn window_of(params: &OpParams) -> Option<[f64; 2]> {
    match params {
        OpParams::RotaryGuided { axial_window, .. } => *axial_window,
        _ => panic!("not a Rotary Guided"),
    }
}

fn live(state: &State) -> OpParams {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    model::operation_of(&state.world, &e).expect("op").params
}

#[test]
fn the_guided_passes_tab_draws_its_rows_and_says_the_guides_steer() {
    let mut h = page(opened_guided());
    h.run();
    for label in ["Stated rotation axis", "Lateral shift", "Stepover", "Cusp height", "Axial window"] {
        h.get_by_role_and_label(Role::Label, label);
    }
    // The pose is radial on this kind: no lead or lag rows to set.
    assert!(h.query_by_label("Tool lead angle").is_none(), "no lead row");
    assert!(h.query_by_label("Link style").is_none(), "Lift links only");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(Role::Label, "Cusp height").rect().center());
    h.run_steps(2);
    let texts = painted_texts(&h);
    assert!(
        texts.iter().any(|t| t.contains("the guides steer, they do not bound")),
        "the steering hint is painted; painted: {texts:?}"
    );
}

#[test]
fn the_axial_window_arms_applies_and_undoes() {
    let mut h = page(opened_guided());
    h.run();
    assert_eq!(window_of(&h.state().op_ui.params), None, "the seed has no window");
    let row = h.get_by_role_and_label(Role::Label, "Axial window").rect();
    let toggle = h
        .query_all_by(|n| n.role() == Role::CheckBox)
        .find(|n| (n.rect().center().y - row.center().y).abs() < row.height())
        .expect("the window group's checkbox");
    toggle.click();
    h.run_steps(2);
    assert_eq!(window_of(&h.state().op_ui.params), Some([-10.0, 10.0]), "arming seeds the window");
    h.get_by_role_and_label(Role::Label, "From");
    h.get_by_role_and_label(Role::Label, "To");
    assert_eq!(window_of(&live(h.state())), None, "a staged arm must not write the document");
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(window_of(&live(h.state())), Some([-10.0, 10.0]), "Apply commits the window");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply adds one undoable command");
    assert_eq!(window_of(&live(h.state())), None, "one undo restores the whole bar");
}

/// The page with corners 0 and 3 picked as the viewport picks them
/// (each chain appended to the op), its Geometry tab open.
fn two_guides_on_geo() -> State {
    let mut state = opened_guided();
    let (a, b) = (corner(&state, 0), corner(&state, 3));
    assert!(!a.is_empty() && !b.is_empty(), "corners 0 and 3 stand as chains");
    for pick in a.into_iter().chain(b) {
        crate::interact::queue_feature_pick(&mut state, pick, true);
        state.drain_actions();
    }
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_GEO;
    state
}

#[test]
fn two_picked_guides_read_as_guide_1_and_2_and_the_op_generates() {
    let mut h = page(two_guides_on_geo());
    h.run();
    let texts = painted_texts(&h);
    for want in ["Guide 1 ·", "Guide 2 ·"] {
        assert!(texts.iter().any(|t| t.starts_with(want)), "{want} is painted: {texts:?}");
    }
    let st = h.state_mut();
    assert!(matches!(live(st), OpParams::RotaryGuided { .. }));
    st.pending.push_back(CommandKind::GenerateOperation("Op".into()));
    st.settle();
    let e = model::find_by_name(&st.world, "Op").expect("the op");
    let tp = model::toolpath_of(&st.world, &e).unwrap_or_else(|| {
        let why: Vec<String> = crate::egui_app::issues_card::rows::collect(st).into_iter().map(|r| r.cause).collect();
        panic!("the op generated: {why:?}")
    });
    assert!(tp.path.moves.len() > 100, "the guided passes: {} moves", tp.path.moves.len());
    assert!(
        tp.path.notes.iter().any(|n| n.contains("join into 2 guides")),
        "the two picks are two guides: {:?}",
        tp.path.notes
    );
}

/// #6462 review: a lead or lag stated by the project (refused at
/// generate) shows its rows, so the desktop can set it back to 0.
#[test]
fn a_stated_lead_shows_the_lead_and_lag_rows() {
    let mut state = opened_guided();
    if let OpParams::RotaryGuided { lead_deg, .. } = &mut state.op_ui.params {
        *lead_deg = 5.0;
    }
    let mut h = page(state);
    h.run();
    h.get_by_role_and_label(Role::Label, "Tool lead angle");
    h.get_by_role_and_label(Role::Label, "Tool lag angle");
}

/// #6463 evidence for the PR body: the properties panel on the Geometry
/// tab with two guides picked, and on the Passes tab, as PNGs named
/// `<tag>-geometry.png` and `<tag>-passes.png`. Run on #6577's head
/// for "before" (the file copied there) and here for "after".
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6463_SHOTS_OUT"]
fn render_rotary_guided_evidence_6463() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6463_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6463_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (state, name) in [(two_guides_on_geo(), "geometry"), (opened_guided(), "passes")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}
