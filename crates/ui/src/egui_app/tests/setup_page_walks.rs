//! Random walks over the doors of the Browser and the page of a setup: clicks on each
//! row, each menu, the buttons of Issues, undo, redo, the radio, paste, new and delete
//! setup, an agent. After each step the marked row is what Delete takes, the page is
//! the one of the marked row, the open editor is of that row, and a pick in the view
//! wrote to no operation of a setup that is not active. Reading finds one such door
//! after another; this finds the ones that nobody thought of.
//!
//! `CAMCRAFT_WALKS=<n>` and `CAMCRAFT_WALKS_SEED=<n>` run more of them.
//! Provenance: our own tests; no vendor material.

use std::sync::Arc;

use camcraft_app::operation::AfterOperation;
use camcraft_app::{program_entry, setup};
use solidcraft_ui_kit::menu::Item;

use super::super::*;
use crate::egui_app::browser_setup_props::Prop;
use crate::egui_app::browser_tree::Leaf;
use crate::egui_app::issues_card::{self, rows::Fix};
use crate::egui_app::{browser_menu, browser_pane};
use crate::state::{BoundaryPick, DxfSource, EntryVerb, GeoPick, SetupPage};

/// A small generator with a seed: the walks are the same on each machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 11) % u64::try_from(n.max(1)).expect("small")).expect("small")
    }

    fn of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.roll(all.len())).cloned()
    }
}

/// Two setups, each with a stock, a work zero, an operation and a pause; a fixture in the
/// first, a body that is not used, a profile on the stock, and a group of nothing.
fn job() -> String {
    let mut s = ShellUi::seeded().state;
    s.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
    let pause = |after: &str| CommandKind::ProgramEntry(EntryVerb::Add { action: AfterOperation::ProgramStop, after: Some(after.into()) });
    s.run(pause("Contour1"));
    for (name, x) in [("Clamp", 200.0), ("Loose", 300.0)] {
        let mesh = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::new(x, 0.0, 0.0), camcraft_app::geometry::Point3::new(x + 20.0, 20.0, 20.0));
        s.history.execute(&s.world, camcraft_app::commands::ImportModel::from_mesh(name, mesh));
    }
    s.run(CommandKind::TagFixture { name: "Clamp".into(), setup: Some("Setup1".into()) });
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nA\n90\n4\n70\n1\n10\n0\n20\n0\n10\n9\n20\n0\n10\n9\n20\n9\n10\n0\n20\n9\n0\nENDSEC\n0\nEOF\n";
    let source = DxfSource::Bytes { name: "plate.dxf".into(), data: Arc::from(dxf.as_bytes()) };
    s.run(CommandKind::ImportDxf { source, units: Some(camcraft_app::units::Unit::Millimeters) });
    s.run(CommandKind::AddSetup { carry: true });
    s.run(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    s.copy_operation("Contour1");
    s.paste_operation_into(Some("Setup2"));
    s.settle();
    s.run(pause("Contour1 Copy"));
    let kind = camcraft_app::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
    let folder = camcraft_app::commands::CreatePatternFolder::new(&s.world, &kind, Default::default(), &["Contour1 Copy".to_owned()]).expect("a folder");
    s.history.execute(&s.world, folder);
    s.doc_version += 1;
    s.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    let w = &s.world;
    assert_eq!(setup::names(w), ["Setup1", "Setup2"]);
    let of = |name: &str| program_entry::effective_setup(w, &model::find_by_name(w, name).expect(name)).expect("a setup");
    assert_eq!((of("Contour1"), of("Contour1 Copy")), ("Setup1".into(), "Setup2".into()), "the input state");
    assert!(camcraft_app::sketch::find(w, "plate").is_some(), "the input state: {}", *s.status);
    camcraft_app::project::save_text(w).expect("saved")
}

fn open(text: &str) -> State {
    let mut s = State::new();
    s.machines_pane.user_dir = Some(None);
    s.adopt_loaded_document(camcraft_app::project::load_document_text(text).expect("it opens"));
    s.viewport_rect = ([0.0, 0.0], [800.0, 600.0]);
    s.properties_shown = true;
    s.panels_open.properties = true;
    s.run(CommandKind::FrameAll);
    s
}

/// The marked rows, each with the thing of its own that Delete takes.
fn marked(s: &State) -> Vec<(Leaf, Option<String>)> {
    let w = &s.world;
    let there = |n: String| model::find_by_name(w, &n).map(|_| n);
    let (rows, leaves) = panes::browser_rows(s);
    let own = |leaf: &Leaf| match leaf {
        Leaf::Model(n) | Leaf::ModelGroup(n) | Leaf::Sketch(_, n) | Leaf::Op(n) | Leaf::Entry(n) => Some(n.clone()),
        Leaf::Prop(s, Prop::Stock) => there(setup::stock_entity_name(w, Some(s))),
        Leaf::Prop(s, Prop::WorkZero) => there(setup::wcs_entity_name(w, Some(s))),
        Leaf::Setup(n) if !s.setup_open(n) => s.picked_inside(Some(n)).and_then(|what| {
            let row = &rows[leaves.iter().position(|l| l == leaf)?];
            assert!(row.subtitle.contains(&what), "the folded row names it: {}", row.subtitle);
            s.selected_names().into_iter().next()
        }),
        Leaf::Setup(_) | Leaf::Prop(..) | Leaf::Tool(..) | Leaf::Section | Leaf::Parent(_) => None,
    };
    rows.iter().zip(&leaves).filter(|(r, _)| r.selected).map(|(_, l)| (l.clone(), own(l))).collect()
}

/// The three laws of the marked row; the words say which one is broken.
fn law(s: &State, viewed: bool) -> Result<(), String> {
    let w = &s.world;
    let mut marks = marked(s);
    // A click on a body in the view picks it, or nothing, and leaves the page. Delete takes
    // that pick; the row of the page can be marked beside it.
    if viewed {
        let picked = s.selected_names();
        let shown = marks.iter().any(|(_, n)| n.as_ref().is_some_and(|n| picked.contains(n)));
        return if picked.is_empty() || shown || !s.setup_open("Setup1") { Ok(()) } else { Err(format!("{picked:?} is picked in the view and has no mark: {marks:?}")) };
    }
    marks.dedup();
    let (page, active) = (s.pane_target(), setup::active(w));
    let mut own: Vec<String> = marks.iter().filter_map(|(_, n)| n.clone()).collect();
    let mut picked = s.selected_names();
    own.sort();
    picked.sort();
    if own != picked {
        return Err(format!("Delete takes {picked:?}, and the marked rows are {marks:?}"));
    }
    // A body stays picked on the Fixtures page, which can mark it as a fixture.
    let bodies = |l: &Leaf| matches!(l, Leaf::Model(_)) || matches!(l, Leaf::Setup(n) if !s.setup_open(n) && s.picked_inside(Some(n)).is_some());
    let main: Vec<&Leaf> = marks.iter().map(|(l, _)| l).collect();
    let main = match (&page, main.as_slice()) {
        (UiTarget::SetupNode(_, SetupPage::Fixtures), [a, b]) if bodies(a) != bodies(b) => if bodies(a) { *b } else { *a },
        (_, [one]) => *one,
        _ => return Err(format!("{} marked rows: {marks:?}, page {page:?}", main.len())),
    };
    let is_active = |s: &String| active.as_ref() == Some(s);
    let entry_of = |n: &str| model::find_by_name(w, n).and_then(|e| program_entry::effective_setup(w, &e));
    let fits = match (main, &page) {
        (Leaf::Op(n), UiTarget::Operation(p)) | (Leaf::Model(n), UiTarget::Model(p)) | (Leaf::ModelGroup(n), UiTarget::ModelGroup(p)) => n == p,
        (Leaf::Entry(n) | Leaf::Op(n), UiTarget::SetupNode(of, SetupPage::Settings)) => entry_of(n).as_ref() == Some(of) && !model::find_by_name(w, n).is_some_and(|e| model::is_operation(w, &e)),
        // The rows are folded: the row of the setup has the mark, and it names the thing.
        (Leaf::Setup(of), _) if !s.setup_open(of) => !own.is_empty() || matches!(&page, UiTarget::SetupNode(p, _) if p == of) || (is_active(of) && matches!(page, UiTarget::Stock | UiTarget::Wcs | UiTarget::None)),
        (Leaf::Sketch(of, _), UiTarget::Stock) | (Leaf::Prop(of, Prop::Stock), UiTarget::Stock) | (Leaf::Prop(of, Prop::WorkZero), UiTarget::Wcs) => is_active(of),
        (Leaf::Prop(of, Prop::Tools), UiTarget::SetupNode(p, SetupPage::Tools)) | (Leaf::Prop(of, Prop::Fixtures), UiTarget::SetupNode(p, SetupPage::Fixtures)) => of == p,
        (Leaf::Setup(of), UiTarget::SetupNode(p, SetupPage::Settings)) => of == p,
        (Leaf::Setup(of), UiTarget::None) => is_active(of),
        _ => false,
    };
    if !fits {
        return Err(format!("the page is {page:?} (active {active:?}), and the marked row is {main:?}"));
    }
    let editor = s.open_operation().map(str::to_owned);
    let row = match main {
        Leaf::Op(n) if model::find_by_name(w, n).is_some_and(|e| model::is_operation(w, &e)) => Some(n.clone()),
        Leaf::Setup(of) if !s.setup_open(of) => s.selected_operation(),
        _ => None,
    };
    if editor != row {
        return Err(format!("the open editor is of {editor:?}, and the marked row is {main:?}"));
    }
    Ok(())
}

/// The operations of the setups that are not active, as the document and the page have them.
fn others(s: &State) -> Vec<(String, String)> {
    let w = &s.world;
    let active = setup::active(w);
    let away = |n: &str| model::find_by_name(w, n).is_some_and(|e| program_entry::effective_setup(w, &e) != active);
    let stored = model::named_entities(w).into_iter().filter(|(n, _)| away(n)).filter_map(|(n, e)| model::operation_of(w, &e).map(|op| (n, format!("{:?} {:?}", op.src, op.params))));
    let page = s.open_operation().filter(|n| away(n)).map(|n| (format!("the page of {n}"), format!("{:?} {:?}", s.op_ui.src(), s.op_ui.params)));
    stored.chain(page).collect()
}

/// The items of a menu that run without a window, a file or a path.
fn runnable(items: &[Item], out: &mut Vec<(String, String)>) {
    for i in items.iter().filter(|i| i.enabled) {
        runnable(&i.children, out);
        let waits = ["\u{2026}", "enerate", "imulate", "Guided"].iter().any(|w| i.label.contains(w));
        if i.children.is_empty() && !i.is_heading() && !waits {
            out.push((i.id.clone(), i.label.clone()));
        }
    }
}

/// One step of a walk; its words are the trace of a walk that fails.
fn step(s: &mut State, dice: &mut Dice, picks: &mut [usize; 2]) -> String {
    let (_, leaves) = panes::browser_rows(s);
    let setups = setup::names(&s.world);
    let one = dice.of(&setups).unwrap_or_default();
    let cx = egui::Context::default();
    match dice.roll(26) {
        0..=5 => {
            let leaf = dice.of(&leaves).expect("rows");
            // A tool opens in its window.
            if !matches!(leaf, Leaf::Tool(..)) {
                browser_pane::click(s, leaf.clone());
            }
            format!("click {leaf:?}")
        }
        6..=9 => {
            let ix = dice.roll(leaves.len());
            let mut items = Vec::new();
            runnable(&browser_menu::items(s, &leaves, ix), &mut items);
            // Not more setups than a job has.
            items.retain(|(_, l)| setups.len() < 4 || !l.starts_with("New setup"));
            let Some((id, label)) = dice.of(&items) else { return format!("no menu at {:?}", leaves[ix]) };
            browser_menu::pick(&cx, s, &leaves, ix, &id);
            format!("menu of {:?}: {label}", leaves[ix])
        }
        10..=12 => {
            let zero = setup::wcs_entity(&s.world, Some(&one)).is_some();
            let op = leaves.iter().filter_map(|l| if let Leaf::Op(n) = l { Some(n.clone()) } else { None }).collect::<Vec<_>>();
            let mut fixes = vec![Fix::SetWorkZero(one.clone()), Fix::ShowStockSource(one.clone()), Fix::CheckStock(one.clone()), Fix::ChooseOffset(one.clone()), Fix::ShowModel("Loose".into()), Fix::ShowFixture("Clamp".into())];
            fixes.extend((!zero).then_some(Fix::KeepModelOrigin(one)));
            fixes.extend(dice.of(&op).map(Fix::Open));
            let fix = dice.of(&fixes).expect("a fix");
            // The row goes with its cause.
            if let Fix::ShowModel(n) | Fix::ShowFixture(n) = &fix
                && model::find_by_name(&s.world, n).is_none()
            {
                return format!("no row for {n}");
            }
            issues_card::apply(s, fix.clone());
            format!("Issues: {fix:?}")
        }
        13 | 14 => {
            let undo = dice.roll(3) > 0;
            s.pending.push_back(if undo { CommandKind::Undo } else { CommandKind::Redo });
            if undo { "undo" } else { "redo" }.to_owned()
        }
        15 => {
            browser_pane::focus(s, &one);
            format!("radio {one}")
        }
        16 => {
            // An agent: the world changes outside of the queue.
            if let Ok(c) = camcraft_app::commands::ActivateSetup::new(&s.world, Some(&one)) {
                s.history.execute(&s.world, c);
                s.doc_version += 1;
                s.note_external_model_group_change();
            }
            format!("an agent activates {one}")
        }
        17 => {
            let keys = [Cmd::Copy, Cmd::Paste, Cmd::Delete, Cmd::Stock, Cmd::Origin, Cmd::Setups, Cmd::Activate(1), Cmd::Activate(2)];
            let cmd = dice.of(&keys).expect("a key");
            if panes::enabled(cmd, s) {
                panes::run_cmd(cmd, s);
            }
            format!("{cmd:?}")
        }
        18 => {
            s.close_property_editor();
            "Close".to_owned()
        }
        // A body or nothing in the view, and Measure, which picks nothing.
        19 | 20 => {
            let measure = dice.roll(3) == 0;
            s.geo_pick = GeoPick::Model;
            if measure {
                crate::measure_pick::arm(s);
            }
            let at = [[400.0, 300.0], [2.0, 2.0], [430.0, 260.0]][dice.roll(3)];
            crate::play_setup::pick_at(s, at, crate::interact::Mods::default());
            crate::measure_pick::disarm(s);
            format!("view{}: {}", if measure { " with Measure" } else { "" }, *s.status)
        }
        21 => {
            let open = !s.setup_open(&one);
            s.set_setup_open(&one, open);
            format!("fold {one}: {}", !open)
        }
        _ => pick(s, dice, picks),
    }
}

/// Arm one of the picks of the open operation and click a place of the stock.
fn pick(s: &mut State, dice: &mut Dice, picks: &mut [usize; 2]) -> String {
    let Some(name) = s.open_operation().map(str::to_owned) else {
        let (_, leaves) = panes::browser_rows(s);
        let ops: Vec<Leaf> = leaves.into_iter().filter(|l| matches!(l, Leaf::Op(_))).collect();
        let Some(leaf) = dice.of(&ops) else { return "no operation to pick for".to_owned() };
        browser_pane::click(s, leaf.clone());
        return format!("click {leaf:?}, to pick");
    };
    let active = setup::active(&s.world);
    let own = model::find_by_name(&s.world, &name).and_then(|e| program_entry::effective_setup(&s.world, &e));
    let sec = dice.roll(2);
    let sec = if sec == 0 { crate::egui_app::op_tabs::SEC_LEADS } else { crate::egui_app::op_tabs::SEC_GEO };
    s.op_tab = sec;
    s.op_groups.show_only(s.op_ui.params.kind(), sec);
    s.geo_pick = if dice.roll(2) == 0 { GeoPick::Face } else { GeoPick::Edge };
    match dice.roll(3) {
        0 => crate::start_exit_pick::arm(s, crate::start_exit_pick::StartExitRole::Start),
        1 => crate::pick_collectors::arm_boundary(s, BoundaryPick::Include),
        _ => {}
    }
    let Some(b) = model::stock_world_aabb_for(&s.world, active.as_deref()) else { return "no stock to pick on".to_owned() };
    let t = f64::from(u32::try_from(dice.roll(5)).expect("small")) / 4.0;
    let at = [b.min.x + (b.max.x - b.min.x) * t, b.min.y + (b.max.y - b.min.y) * 0.5, b.max.z];
    let Some(uv) = interact::project_uv(&s.cam.mvp(800.0 / 600.0), at) else { return "no place in the view".to_owned() };
    let at = [uv[0] * 800.0, uv[1] * 600.0];
    let look = |s: &State| (s.op_ui.params.clone(), format!("{:?}", s.pending.iter().filter(|c| matches!(c.act(), CommandKind::SetOperationGeometry { .. } | CommandKind::ReplaceOperationGeometry { .. })).collect::<Vec<_>>()));
    let before = look(s);
    let mods = crate::interact::Mods { command: dice.roll(3) == 0, ..Default::default() };
    crate::interact::pick_at(s, at, mods);
    let wrote = look(s) != before;
    picks[usize::from(own != active)] += usize::from(if own == active { wrote } else { s.status.starts_with("Nothing picked: ") });
    crate::start_exit_pick::disarm(s);
    format!("pick for {name} of {own:?}: {}", *s.status)
}

/// What was there before the steps that are newer than `newest`: what an undo or a redo in
/// the same frame took is not what the Delete took.
fn names_before(s: &mut State, newest: u64) -> Vec<String> {
    let mut back = 0;
    while s.history.top_id().is_some_and(|id| id > newest) && s.history.undo(&s.world) {
        back += 1;
    }
    let names = model::named_entities(&s.world).into_iter().map(|(n, _)| n).collect();
    for _ in 0..back {
        assert!(s.history.redo(&s.world), "the step comes back");
    }
    names
}

/// One walk, or the trace of the step that broke a law.
fn walk(text: &str, seed: u64, steps: usize, picks: &mut [usize; 2]) -> Result<(), String> {
    let mut s = open(text);
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut trace = Vec::new();
    let (mut viewed, mut newest) = (false, 0);
    s.set_browser_open(true);
    for _ in 0..steps {
        newest = s.history.done_entry_ids().into_iter().fold(newest, u64::max);
        let (before, was) = (others(&s), setup::active(&s.world));
        let doomed = s.selected_names();
        let all: Vec<String> = model::named_entities(&s.world).into_iter().map(|(n, _)| n).collect();
        let page = s.pane_target();
        let marked_there: Vec<_> = doomed.iter().filter_map(|n| model::find_by_name(&s.world, n)).collect();
        // Sometimes Undo or Redo and Delete, or Delete and a click on a row, in one frame.
        let said = if dice.roll(16) == 0 && panes::enabled(Cmd::Delete, &s) {
            let back = if dice.roll(3) == 0 { Cmd::Redo } else { Cmd::Undo };
            panes::run_cmd(back, &mut s);
            panes::run_cmd(Cmd::Delete, &mut s);
            format!("{back:?} and Delete in one frame")
        } else if dice.roll(12) == 0 && panes::enabled(Cmd::Delete, &s) {
            panes::run_cmd(Cmd::Delete, &mut s);
            let (_, leaves) = panes::browser_rows(&s);
            let leaf = dice.of(&leaves).filter(|l| !matches!(l, Leaf::Tool(..))).unwrap_or(Leaf::Section);
            browser_pane::click(&mut s, leaf.clone());
            format!("Delete and a click on {leaf:?} in one frame")
        } else {
            step(&mut s, &mut dice, picks)
        };
        let picked = said.starts_with("pick for");
        let deletes = said.starts_with("Delete");
        let said_view = said.starts_with("view");
        let said_two = said.ends_with("in one frame");
        let presses = deletes || said.ends_with("Delete in one frame");
        trace.push(said);
        s.drain_frame_actions();
        s.sync_ops_ui(); // as the page does when it is drawn
        // The mark of the page goes with the next door; a look at the view leaves it.
        let still = page == s.pane_target() && (s.selected_names() == doomed || s.selected_names().is_empty());
        viewed = said_view || (viewed && still);
        let bad = law(&s, viewed).err().or_else(|| {
            let same = !picked || setup::active(&s.world) != was || others(&s) == before;
            (!same).then(|| "a pick wrote to an operation of a setup that is not active".to_owned())
        });
        let all = if presses && !deletes { names_before(&mut s, newest) } else { all };
        let gone: Vec<&String> = all.iter().filter(|n| presses && model::find_by_name(&s.world, n).is_none()).collect();
        // The press takes the marked thing, or a line says why not; the line of a setup that
        // became active in the same frame can stand over it.
        let kept = marked_there.iter().any(|e| s.world.is_alive(*e));
        let refused = ["is used by", "not deleted", "failed", "refused", "are not applied"].iter().any(|w| s.status.contains(w));
        let missed = presses && kept && !refused && !(said_two && s.status.contains("active"));
        let wrong = missed || gone.iter().any(|n| !doomed.contains(n));
        if let Some(why) = bad.or_else(|| wrong.then(|| format!("Delete took {gone:?} ({}), and {doomed:?} was marked", *s.status))) {
            return Err(format!("seed {seed}, step {}: {why}\n  {}", trace.len(), trace.join("\n  ")));
        }
    }
    Ok(())
}

#[test]
fn the_marked_row_the_page_and_delete_are_one_thing() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (walks, first) = (number("CAMCRAFT_WALKS", 40), number("CAMCRAFT_WALKS_SEED", 1));
    let text = job();
    let (mut broken, mut picks) = (Vec::new(), [0; 2]);
    for seed in first..first + walks {
        broken.extend(walk(&text, seed, 30, &mut picks).err());
    }
    eprintln!("WALKS {walks} of 30 steps from seed {first}: {} broken; picks written {}, refused for another setup {}", broken.len(), picks[0], picks[1]);
    broken.sort_by_key(|b| b.lines().count());
    assert!(broken.is_empty(), "{} walks of {walks}; the shortest ones:\n{}", broken.len(), broken.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
    assert!(picks[0] > 0 && picks[1] > 0, "the walks pick in both cases: {picks:?}");
}
