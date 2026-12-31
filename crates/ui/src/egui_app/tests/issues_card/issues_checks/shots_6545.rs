//! #6545: before/after evidence of the Issues card for a program gouge
//! over two setups (the setup-2 frame carries the cell of a setup-1 cut).
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_6545_SHOTS_OUT` names a folder; `CAMCRAFT_6545_SHOTS_TAG`
//! (default `after`) starts each file name.
//! Gate map: evidence only; asserts nothing about the card text.
//! Provenance: our own test; no HSMWorks material involved.

use super::super::super::operation_state::generate_shallow;
use super::super::super::pane_fold::seeded;
use super::super::*;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6545_SHOTS_OUT"]
fn render_gouge_across_setups_evidence_6545() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::geometry::Point3;
    use camcraft_app::schema::Toolpath;

    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6545_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6545_SHOTS_TAG").unwrap_or_else(|_| "after".to_owned());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = seeded();
        generate_shallow(&mut h);
        {
            let st = &mut h.state_mut().state;
            let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
            let op = model::operation_of(&st.world, &e).expect("seed parameters");
            st.pending.extend([
                CommandKind::CreateSetup { name: Some("First".into()), datum_from: None },
                CommandKind::CreateSetup { name: Some("Second".into()), datum_from: Some("First".into()) },
                CommandKind::SetSetupStockSource {
                    setup: "Second".into(),
                    source: camcraft_app::setup_stock::StockSource::FromPrevious,
                },
                CommandKind::SetSetupWorkOffset { setup: "Second".into(), slot: Some(1) },
                CommandKind::CreateOperation { name: "Contour2".into(), tool: op.tool, src: op.src, params: op.params },
                CommandKind::Select(Some("Contour2".into())),
            ]);
            crate::actions::target(st, UiTarget::Operation("Contour2".into()));
            st.settle();
            // One cut into the solid in setup 1, one in air in setup 2.
            for (name, x, z) in [("Contour1", 15.0, 25.0), ("Contour2", 45.0, 34.0)] {
                let e = model::find_by_name(&st.world, name).expect("operation");
                let mut op = model::operation_of(&st.world, &e).expect("operation parameters");
                let path = ClPath::new(vec![Move::new(
                    MoveKind::Feed,
                    Point3::new(x, 30.0, 42.0),
                    Point3::new(x, 30.0, z),
                    Some(100.0),
                )]);
                op.stamp = Some(camcraft_app::operation::op_stamp(&st.world, &op, name).expect("fixture stamp"));
                e.entity_view(&st.world).set(op);
                e.entity_view(&st.world).set(Toolpath::new(path, Vec::new()));
            }
            st.doc_version += 1;
            theme_set(&mut st.session_prefs, &ThemeRef::Named(theme.to_owned()));
        }
        h.run_steps(4);
        let cause = rows_of(&h)
            .into_iter()
            .map(|r| r.cause)
            .find(|c| c.contains("gouge"))
            .expect("a program gouge row");
        open_card(&mut h);
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("{tag}-{theme}-issues.png"))).expect("save image");
        h.query_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, &cause)
            .expect("the gouge row")
            .click();
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("{tag}-{theme}-issues-details.png"))).expect("save image");
    }
}
