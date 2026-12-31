//! A look changes nothing: each group of the setup page is opened, with its
//! "Advanced" part, for each setup of a document; each number field takes the keys
//! and gives them back. Then the document is the same text, no command waits, no
//! undo step was made and no draft holds an edit. New documents, jobs that were
//! saved and opened again, and the example projects.
//! Provenance: our own page law; no vendor material.

use camcraft_app::geometry::Point3;
use camcraft_app::project::{load_document_text, save_text};
use egui::accesskit::Role;

use super::super::*;
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

/// What a look must not change.
fn doc(h: &H) -> (String, Option<u64>, bool) {
    let s = &h.state().state;
    (save_text(&s.world).expect("saved"), s.history.top_id(), s.history.is_dirty())
}

fn fields(h: &H) -> Vec<egui::Rect> {
    let area = h.state().dock.body_of(&Tab::Properties).expect("the pane");
    h.query_all_by_role(Role::SpinButton).map(|n| n.rect()).filter(|r| area.contains(r.center())).collect()
}

fn window(sh: ShellUi) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

/// Every group of every setup of the document, one after the other.
fn look(h: &mut H, what: &str) -> Vec<String> {
    let mut changed = Vec::new();
    let names = camcraft_app::setup::names(&h.state().state.world);
    let setups = if names.is_empty() { vec![String::new()] } else { names };
    for name in setups {
        if !name.is_empty() {
            h.state_mut().state.run(CommandKind::ActivateSetup(Some(name.clone())));
        }
        crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(name.clone(), SetupPage::Settings));
        h.run_steps(3);
        let was = doc(h);
        for group in HomeGroup::ALL {
            let folds = &mut h.state_mut().state.setup_groups;
            for g in HomeGroup::ALL {
                folds.set_open(g, false);
            }
            folds.set_open(group, true);
            folds.all_more = true;
            h.run_steps(3);
            // Into each field and out of it again, with no number typed.
            for at in fields(h) {
                h.drag_at(at.center());
                h.drop_at(at.center());
                h.run_steps(2);
                h.key_press(egui::Key::Tab);
                h.run_steps(2);
            }
            let s = &h.state().state;
            if !s.pending.is_empty() || s.stock_ui.edit.is_some() || s.wcs_ui.edited {
                changed.push(format!("{what}, {name}, {group:?}: a command or an edit waits"));
            }
            if doc(h) != was {
                changed.push(format!("{what}, {name}, {group:?}: the document changed: {}", s.status));
            }
        }
    }
    changed
}

/// The document of `h`, saved and opened in a new window.
fn reopened(h: &H) -> H {
    let loaded = load_document_text(&save_text(&h.state().state.world).expect("saved")).expect("it loads");
    let mut sh = ShellUi::blank();
    sh.state.adopt_loaded_document(loaded);
    window(sh)
}

fn part(h: &mut H) {
    let mesh = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
    h.state_mut().state.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    h.run_steps(4);
}

#[test]
fn a_look_at_the_setup_page_changes_nothing() {
    let mut changed = Vec::new();
    let mut jobs: Vec<(String, H)> = vec![
        ("a document that names no setup".into(), window(ShellUi::blank())),
        ("a new document".into(), window(ShellUi::fresh())),
        ("the seed job".into(), window(ShellUi::seeded())),
    ];
    // A proposed stock, a second setup that takes over the stock, and a vise.
    let mut h = window(ShellUi::fresh());
    part(&mut h);
    let st = &mut h.state_mut().state;
    assert!(camcraft_app::stock_proposal::of_setup(&st.world, Some("Setup1")), "the look keeps a proposal a proposal");
    st.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    st.run(CommandKind::AddSetup { carry: true });
    let vise = camcraft_app::vise::size("5 in").expect("5 in").half_open();
    st.run(CommandKind::InsertBuiltinVise { setup: Some("Setup1".into()), params: vise, fit_stock: true, pos: [0.0; 3], yaw_deg: 0.0 });
    h.run_steps(3);
    assert!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len() == 1, "{}", h.state().state.status);
    jobs.push(("two setups on a proposed stock".into(), h));
    // A bar whose size is on no round number, in inch.
    let mut h = window(ShellUi::fresh());
    part(&mut h);
    let st = &mut h.state_mut().state;
    let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 53.719_53, height: 21.234_56 };
    st.run(CommandKind::SetStockPose { shape: bar, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    st.run(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    jobs.push(("a bar in inch".into(), h));
    for (what, h) in &mut jobs {
        changed.extend(look(h, what));
        changed.extend(look(&mut reopened(h), &format!("{what}, opened again")));
    }
    assert!(changed.is_empty(), "{changed:#?}");
}

#[test]
#[ignore = "evidence: every setup of the example projects"]
fn a_look_at_the_setups_of_the_example_projects_changes_nothing() {
    let mut files = Vec::new();
    projects(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"), &mut files);
    files.sort();
    assert!(files.len() > 20, "{}", files.len());
    let mut changed = Vec::new();
    for file in &files {
        let loaded = load_document_text(&std::fs::read_to_string(file).expect("a project")).expect("it loads");
        let mut sh = ShellUi::blank();
        sh.state.adopt_loaded_document(loaded);
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        println!("LOOK {name}");
        changed.extend(look(&mut window(sh), &name));
    }
    assert!(changed.is_empty(), "{changed:#?}");
}

fn projects(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            projects(&p, out);
        } else if p.extension().is_some_and(|x| x == "camproj") {
            out.push(p);
        }
    }
}
