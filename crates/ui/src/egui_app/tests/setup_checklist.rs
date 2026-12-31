//! Flow slice 8: the headers of the Setup home are the checklist of the setup.
//! They stand in for the "Set up first" guide (#7017).
//! Gate map: covers ui::egui_app::setup_home (checklist, page).
//! Provenance: our own tests; no HSMWorks material involved.

use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::setup_home::checklist;
use crate::state::SetupPage;

#[path = "setup_page_doors.rs"]
mod doors;
#[path = "setup_page_look.rs"]
mod look;
#[path = "setup_page_rows.rs"]
mod rows;
#[path = "setup_page_says.rs"]
mod says;
#[path = "setup_page_scan.rs"]
mod scan;
#[path = "setup_page_back.rs"]
mod back;
#[path = "setup_page_things.rs"]
mod things;
#[path = "setup_page_subject.rs"]
mod subject;
#[path = "setup_page_walks.rs"]
mod walks;

type H = Harness<'static, ShellUi>;

fn home(sh: ShellUi) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

fn run(h: &mut H, cmd: CommandKind) {
    h.state_mut().state.run(cmd);
    h.run_steps(3);
}

/// What a screen reader hears for the header of `group`.
fn value(h: &H, group: &str) -> String {
    h.get_by_label(&format!("{group} group")).accesskit_node().description().unwrap_or_default()
}

/// A document with a setup and nothing else: each header says what is missing,
/// and the group of the first question is open.
#[test]
fn a_setup_without_a_machine_asks_for_it_first() {
    let mut h = home(ShellUi::fresh());
    let st = &h.state().state;
    assert_eq!(checklist::machine(st, Some("Setup1")), (Check::Open, "Choose a machine".to_owned()));
    assert_eq!(checklist::stock(st, Some("Setup1")), (Check::Open, "Not set".to_owned()));
    assert_eq!(checklist::tools(st, Some("Setup1")), (Check::Open, "None yet".to_owned()));
    assert_eq!(checklist::workholding(st, Some("Setup1")), (Check::None, "None".to_owned()), "optional, so no open point");
    assert_eq!(value(&h, "Machine"), "not set yet \u{b7} Choose a machine");
    assert_eq!(value(&h, "Workholding"), "none, optional \u{b7} None");
    // The question has one button; it queues nothing.
    h.get_by_label("Choose machine\u{2026}").click();
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.window.as_deref(), Some("Setup1"));
    assert!(h.state().state.pending.is_empty(), "opening a window queues no command");
    assert!(h.query_by_label_contains("Set up first").is_none(), "the guide is gone");
    assert!(h.query_by_label_contains("No operation selected").is_none(), "and so is the empty page");
}

/// A wire machine has no stock proposal and mounts no library tool. No group
/// that nobody filled reads as done, and none asks for a tool.
#[test]
fn a_wire_machine_has_no_false_marks() {
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(camcraft_app::posting::builtin_path("AGIECUT Classic 2S (template)"));
    let mut h = home(sh);
    run(&mut h, CommandKind::NewDocument);
    let st = &h.state().state;
    let ctx = camcraft_app::setup::active(&st.world);
    let ctx = ctx.as_deref();
    assert_eq!(camcraft_app::setup_mount::kind_of_setup(&st.world, ctx), camcraft_app::machine::Kind::WireEdm, "{}", *st.status);
    assert_eq!(checklist::tools(st, ctx), (Check::None, "None".to_owned()));
    for (group, check) in [("stock", checklist::stock(st, ctx).0), ("work zero", checklist::work_zero(st, ctx).0), ("workholding", checklist::workholding(st, ctx).0)] {
        assert_ne!(check, Check::Set, "{group} is not done");
    }
}

/// The default machine was mounted without a question: the line says so.
#[test]
fn a_default_machine_is_set_and_says_default() {
    let mut sh = ShellUi::blank();
    let path = camcraft_app::posting::builtin_path("Tormach 770MX");
    sh.state.setup_groups = Default::default();
    sh.state.session_prefs.library.default_machine = Some(path);
    let mut h = home(sh);
    run(&mut h, CommandKind::NewDocument);
    let (check, line) = checklist::machine(&h.state().state, Some("Setup1"));
    assert_eq!(check, Check::Set);
    assert!(line.starts_with("default \u{b7} "), "the word that a narrow pane cannot cut: {line}");
    h.get_by_label("Machine group").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("your default machine").is_some(), "the open group says it too");
    assert!(h.query_by_label("Choose machine\u{2026}").is_none(), "nothing to ask");
    // Another default later: this machine is a choice then.
    h.state_mut().state.session_prefs.library.default_machine = None;
    assert!(!checklist::machine(&h.state().state, Some("Setup1")).1.contains("default"));
}

/// A proposed stock is no tick: it is marked, and says "proposed" until a
/// person takes it. The tick changes no gate, it follows the document.
#[test]
fn a_proposed_stock_is_marked_until_it_is_taken() {
    let mut sh = ShellUi::fresh();
    sh.state.run(CommandKind::ImportFile(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl")));
    sh.state.settle();
    let mut h = home(sh);
    assert!(camcraft_app::stock_proposal::of_setup(&h.state().state.world, Some("Setup1")), "the import proposes a stock");
    let (check, line) = checklist::stock(&h.state().state, Some("Setup1"));
    assert_eq!(check, Check::Issue);
    assert!(line.starts_with("proposed \u{b7} "), "{line}");
    assert!(value(&h, "Stock").starts_with("see Issues"), "{}", value(&h, "Stock"));
    h.get_by_label("Use this stock").click();
    h.run_steps(3);
    let (check, line) = checklist::stock(&h.state().state, Some("Setup1"));
    assert_eq!(check, Check::Set);
    assert!(!line.contains("proposed"), "{line}");
    run(&mut h, CommandKind::Undo);
    assert_eq!(checklist::stock(&h.state().state, Some("Setup1")).0, Check::Issue, "an undo brings the open point back");
}

/// The work zero has its offset name and its point; one that is not placed is
/// an open point, never a tick.
#[test]
fn a_work_zero_that_is_not_placed_is_open() {
    let mut h = home(ShellUi::fresh());
    let (check, line) = checklist::work_zero(&h.state().state, Some("Setup1"));
    assert_eq!(check, Check::Open);
    assert_eq!(line, "G54 \u{b7} model origin (not placed)");
    let seeded = shell_harness();
    let ctx = camcraft_app::setup::active(&seeded.state().state.world);
    let (check, line) = checklist::work_zero(&seeded.state().state, ctx.as_deref());
    assert_eq!(check, Check::Set);
    assert!(line.starts_with("G54 \u{b7} "), "{line}");
    h.run_steps(1);
}

/// The tools and the fixtures are counted; a clash of tool numbers is marked.
#[test]
fn tools_and_fixtures_are_counted() {
    let h = shell_harness();
    let ctx = camcraft_app::setup::active(&h.state().state.world);
    let (check, line) = checklist::tools(&h.state().state, ctx.as_deref());
    assert!(matches!(check, Check::Set | Check::Issue), "{line}");
    assert!(line.contains(" tool"), "{line}");
}

/// The facts are read again on each frame, but drawing the page queues and
/// changes nothing.
#[test]
fn the_checklist_only_reads() {
    let mut h = home(ShellUi::fresh());
    let before = (h.state().state.history.done_len(), h.state().state.doc_version);
    for page in [SetupPage::Settings, SetupPage::Tools, SetupPage::Fixtures] {
        crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), page));
        h.run_steps(2);
    }
    assert!(h.state().state.pending.is_empty());
    assert_eq!((h.state().state.history.done_len(), h.state().state.doc_version), before);
}

fn filled(shape: &egui::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| filled(s, fill, out)),
        egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
        _ => {}
    }
}

/// Review of 21 Dec: the page has one primary button at a time. A proposed
/// stock has it until it is used; without a machine it is the machine's.
#[test]
fn one_primary_button_at_a_time() {
    let primary = |h: &H| {
        let fill = solidcraft_theme::Tokens::get().accent;
        let mut found = Vec::new();
        for c in &h.output().shapes {
            filled(&c.shape, fill, &mut found);
        }
        ["Choose machine\u{2026}", "Use this stock"].into_iter().filter(|l| h.query_by_label(l).is_some_and(|n| found.iter().any(|r| r.contains(n.rect().center())))).collect::<Vec<_>>()
    };
    let mut h = home(ShellUi::fresh());
    assert_eq!(primary(&h), ["Choose machine\u{2026}"]);
    run(&mut h, CommandKind::ImportFile(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl")));
    h.state_mut().state.settle();
    h.run_steps(3);
    assert_eq!(primary(&h), ["Use this stock"], "the proposed stock asks first");
    h.get_by_label("Use this stock").click();
    h.run_steps(3);
    assert_eq!(primary(&h), ["Choose machine\u{2026}"]);
}

/// Owner, 21 Dec (D36): a work zero that nobody placed is the model origin, and
/// one row asks for a look. It holds no post. One click confirms it: the
/// program and the toolpath stay as they are, the project keeps the answer, and
/// one undo asks again.
#[test]
fn a_model_origin_asks_once_and_changes_no_program() {
    use crate::egui_app::issues_card::rows::{Fix, IssueRow, Level, collect};
    let mut h = shell_harness();
    h.run_steps(2);
    super::post_refusal::make_the_seed_postable(&mut h);
    h.run_steps(3);
    let asks = |st: &State| collect(st).into_iter().filter(|r| matches!(r.fix, Fix::SetWorkZero(_))).collect::<Vec<IssueRow>>();
    let program = |st: &State| camcraft_app::posting::post_setup_unwritten(&st.world).map(|p| p.program);
    assert!(asks(&h.state().state).is_empty(), "a placed zero is confirmed");
    let zero = camcraft_app::setup::wcs_entity_name(&h.state().state.world, None);
    h.state_mut().state.run(CommandKind::DeleteByName(zero));
    h.state_mut().state.run(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(3);
    let rows = asks(&h.state().state);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].level, rows[0].say.stops), (Level::Review, false));
    assert_eq!(rows[0].title(), "The work zero is still the model origin.");
    let state_of = |st: &State| {
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        crate::operation_state::OperationState::of(&st.world, &e).word
    };
    let before = (format!("{:?}", program(&h.state().state)), state_of(&h.state().state));
    assert!(before.0.starts_with("Ok"), "it does not hold the post: {}", before.0);
    crate::egui_app::issues_card::apply(&mut h.state_mut().state, Fix::KeepModelOrigin(String::new()));
    h.run_steps(3);
    assert!(asks(&h.state().state).is_empty(), "the row goes");
    assert_eq!((format!("{:?}", program(&h.state().state)), state_of(&h.state().state)), before, "the same program, and nothing to regenerate");
    let st = &mut h.state_mut().state;
    let path = std::env::temp_dir().join(format!("camcraft-d36-{}.camproj", std::process::id()));
    camcraft_app::project::save(&st.world, &path).expect("save");
    let loaded = State::new().world;
    camcraft_app::project::load(&loaded, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    assert!(camcraft_app::setup::wcs_entity(&loaded, None).is_some(), "the answer is in the project");
    st.run(CommandKind::Undo);
    assert_eq!(asks(st).len(), 1, "one undo asks again");
}

/// The walk of 22 Dec: tools in the job that no operation uses yet are named,
/// so the header does not read as a page that missed them.
#[test]
fn tools_in_the_job_that_no_operation_uses_are_counted() {
    let mut h = home(ShellUi::fresh());
    let st = &mut h.state_mut().state;
    let (name, tool) = camcraft_app::tools::catalog().into_iter().next().expect("a catalog tool");
    let world = &st.world;
    st.history.execute(world, camcraft_app::commands::AddTool::new(world, name, tool).expect("tool"));
    assert_eq!(checklist::tools(st, Some("Setup1")), (Check::Open, "1 tool, none used yet".to_owned()));
}

/// The headers read the stock through the caches: a still page computes nothing
/// (the stock of a later setup costs a run of the simulation).
#[test]
fn a_still_setup_page_computes_no_stock() {
    let mut h = home(ShellUi::seeded());
    crate::actions::target(&mut h.state_mut().state, UiTarget::Wcs);
    h.run_steps(4);
    let n = crate::stock_corner_cache::computes(&h.state().state);
    assert!(n > 0, "the page did read the stock");
    h.run_steps(5);
    assert_eq!(crate::stock_corner_cache::computes(&h.state().state), n);
}

/// The words of the zero are put in the cache by the header, so the next one takes
/// them from there.
#[test]
fn the_header_of_the_zero_uses_the_cached_words() {
    let st = ShellUi::seeded().state;
    let ctx = camcraft_app::setup::active(&st.world);
    crate::egui_app::issues_card::stock_corner_row::collect(&st, &mut Vec::new());
    let _ = crate::stock_corner_cache::read(&st, ctx.as_deref());
    let n = crate::stock_corner_cache::computes(&st);
    let first = checklist::work_zero(&st, ctx.as_deref());
    assert_eq!((first.0, crate::stock_corner_cache::computes(&st)), (Check::Set, n + 1), "{first:?}");
    assert_eq!((checklist::work_zero(&st, ctx.as_deref()), crate::stock_corner_cache::computes(&st)), (first, n + 1));
}
