//! The answers of the user to a piece whose setups do not say one material.
//! Provenance: our own tests.

use camcraft_app::commands::SetStockMaterial;
use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::stock_one_piece::{Piece, Reading, pieces};
use camcraft_app::{setup, stock_material};

use super::doc::*;
use super::held::{held, one, pair, problems};

/// Setup2 has no stock of its own, so it reads the document, and a pick there is refused. The steel
/// goes on the block. Brass has no place in Setup2, and no answer writes the document: that would
/// change setups beside the piece.
#[test]
fn a_setup_without_a_stock_gets_the_answer_that_works() {
    let mut d = Doc::blocks(&[BRASS]);
    d.document(STEEL);
    d.setup(None);
    d.takes(2);
    d.face(2);
    assert!(held(&d));
    let (brass, steel) = (BRASS.expect("brass"), STEEL.expect("steel"));
    let line = problems(&d.w).remove(0);
    assert!(line.contains(" - give Setup2 a stock and state Brass there, or state Mild steel on the stock of Setup1"), "{line}");
    assert!(!line.contains("another piece") && !line.contains("document,"), "{line}");
    assert!(SetStockMaterial::of(&d.w, Some("Setup2"), BRASS).is_err());
    let (piece, before) = (one(&d), d.text());
    assert_eq!((piece.why_not(steel), piece.without_stock(), piece.with_own_stock()), (None, Some("Setup2"), None));
    assert!(give_material(&d.w, &mut d.h, &piece, brass).is_err_and(|e| e.to_string().contains("Setup2 has no stock of its own to state Brass on")));
    assert!(keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").is_err());
    assert_eq!(d.text(), before);
    give_material(&d.w, &mut d.h, &piece, steel).expect("steel");
    assert_eq!((says(&d, 1), camcraft_app::cutting::material_of(&d.w)), (STEEL, STEEL));
    assert!(!held(&d) && d.posts().is_ok());
    d.undo(1);
    // The way of the text: a stock for Setup2, and brass there.
    d.stock(2);
    d.material(2, BRASS);
    assert!(!held(&d) && d.posts().is_ok());
}

/// Setup3 has no stock and no cut, and the document says brass. Nothing cuts there, so the row does not
/// ask for a stock in it, and one answer ends the hold.
#[test]
fn an_empty_setup_without_a_stock_asks_for_nothing() {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.document(BRASS);
    d.takes(2);
    d.face(1);
    d.face(2);
    d.setup(None);
    d.takes(3);
    assert!(held(&d));
    let piece = one(&d);
    assert_eq!((piece.0.len(), piece.stating().len(), piece.without_stock()), (3, 2, None));
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass");
    assert!(piece.problem().contains(" - state Mild steel on the stock of Setup2, or state Brass on the stock of Setup1, or let Setup2 start"), "{}", piece.problem());
    give_material(&d.w, &mut d.h, &piece, STEEL.expect("steel")).expect("one answer");
    assert!(!held(&d));
    assert_eq!((says(&d, 1), says(&d, 2), camcraft_app::cutting::material_of(&d.w)), (STEEL, STEEL, BRASS));
    assert_eq!(d.posts().expect("the post"), "S1500 F300. F120. S1500 F300. F120.");
    d.undo(1);
    // Another word of the document is no third material.
    d.document(Some(camcraft_app::tools::WorkMaterial::Copper));
    assert_eq!((one(&d).materials().len(), one(&d).title()), (2, piece.title()));
    d.undo(1);
    // Its first cut: now it counts, and the line names each setup that must change.
    d.face(3);
    let piece = one(&d);
    assert_eq!((piece.stating().len(), piece.without_stock()), (3, Some("Setup3")));
    let way = "state Mild steel on the stock of Setup2 and give Setup3 a stock and state Mild steel there";
    assert_eq!(piece.way(STEEL.expect("steel")), way);
    assert!(piece.problem().contains(way));
    d.material(2, STEEL);
    assert!(held(&d), "Setup3 is not done");
    d.stock(3);
    d.material(3, STEEL);
    assert!(!held(&d) && d.posts().is_ok());
}

/// A file in which a setup beside the piece has the same stock: no answer changes that one.
#[test]
fn a_shared_stock_gets_no_answer() {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.takes(2);
    d.face(2);
    d.setup(None);
    let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
    let three = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup3").expect("Setup3");
    three["setup"]["stock"] = serde_json::json!("Stock");
    three["setup"]["stock_source"] = serde_json::json!("own");
    let mut d = Doc::open(&file.to_string());
    d.face(3);
    let (piece, before) = (one(&d), d.text());
    let why = piece.why_not(BRASS.expect("brass")).expect("a reason");
    assert_eq!(why, "the stock of Setup1 is the one of Setup3 too, which works on another piece");
    assert!(piece.problem().contains(&why), "{}", piece.problem());
    assert!(give_material(&d.w, &mut d.h, &piece, BRASS.expect("brass")).is_err());
    assert_eq!(d.text(), before);
    // The stock of Setup2 is its own.
    give_material(&d.w, &mut d.h, &piece, STEEL.expect("steel")).expect("steel");
    assert!(!held(&d));
}

/// Press the answer at the place `at` of the first piece, where it has one: each material, then the
/// own stock. Nothing beside the piece changes, and what is left of it has no pair.
pub fn press(d: &mut Doc, at: usize) -> Option<String> {
    let piece = pieces(&d.w).into_iter().next()?;
    let on: Vec<String> = piece.0.iter().map(|s| s.setup.clone()).collect();
    let before: Vec<_> = setup::names(&d.w).into_iter().filter(|n| !on.contains(n)).map(|n| beside(d, &n)).collect();
    let materials = piece.materials();
    let what = match materials.get(at) {
        Some(m) if piece.why_not(*m).is_some() => {
            let text = d.text();
            assert!(give_material(&d.w, &mut d.h, &piece, *m).is_err());
            assert_eq!(d.text(), text);
            return None;
        }
        Some(m) => {
            give_material(&d.w, &mut d.h, &piece, *m).expect("the answer");
            format!("{m:?} for {on:?}")
        }
        None => {
            let own = piece.with_own_stock()?.to_owned();
            keep_own_stock(&d.w, &mut d.h, &piece, &own).expect("the answer");
            format!("{own} has its own stock")
        }
    };
    let after: Vec<_> = setup::names(&d.w).into_iter().filter(|n| !on.contains(n)).map(|n| beside(d, &n)).collect();
    assert_eq!(before, after, "beside the piece, {what}");
    let left: Vec<_> = pieces(&d.w).into_iter().filter(|p| p.is_held() && p.0.iter().any(|s| on.contains(&s.setup))).collect();
    assert!(left.is_empty(), "{what}: {left:?}");
    Some(what)
}

/// What a setup says and the numbers that its operations run.
fn beside(d: &Doc, name: &str) -> (Option<camcraft_app::tools::WorkMaterial>, Vec<String>) {
    let ops = setup::operation_order(&d.w).into_iter().filter_map(|(n, e)| Some((n, camcraft_app::model::operation_of(&d.w, &e)?)));
    let of = ops.filter(|(_, op)| setup::belongs(&d.w, op.setup.as_deref(), name));
    let runs = of.map(|(n, op)| {
        let t = camcraft_app::model::find_by_name(&d.w, &op.tool).and_then(|e| camcraft_app::model::tool_of(&d.w, &e)).expect("tool");
        format!("{n} S{} {:?}", camcraft_app::posting::posted_rpm_in(&d.w, &op, &t), op.params)
    });
    (stock_material::in_force(&d.w, Some(name)), runs.collect())
}

/// The law of the answers, on each job.
#[test]
fn after_any_answer_the_piece_has_no_pair() {
    let mut pressed = 0;
    for (name, d) in super::jobs::all() {
        let text = d.text();
        for at in 0..4 {
            let mut d = Doc::open(&text);
            if let Some(what) = press(&mut d, at) {
                pressed += 1;
                println!("{name}: {what}");
                held(&d);
                d.undo(1);
                assert_eq!(d.text(), text, "{name}: one undo step");
            }
        }
    }
    assert!(pressed > 50, "{pressed}");
}

fn one_or_none(d: &Doc) -> Option<Piece> {
    pieces(&d.w).into_iter().next()
}

/// Only one of the two states a material: the post is the one of `main`, and a warning says it.
#[test]
fn a_setup_with_no_material_is_a_warning_and_no_hold() {
    let mut d = Doc::blocks(&[STEEL, None]);
    d.takes(2);
    d.face(2);
    assert!(!held(&d));
    let piece = one_or_none(&d).expect("a piece");
    assert_eq!(piece.title(), "Setup2 states no material. Setup1 says Mild steel for the same piece");
    assert_eq!(piece.facts(), "its tools do not take their numbers for Mild steel");
    let lines = Reading::of(&d.w).texts(None);
    assert_eq!(
        lines,
        ["Op2: Setup2 states no material. Setup1 says Mild steel for the same piece: its tools do not take their numbers for Mild steel - \
          state Mild steel on the stock of Setup2, or let Setup2 start from its own stock if it is another piece"]
    );
    let posted = camcraft_app::posting::post_setup_unwritten(&d.generated().w).expect("the post");
    assert_eq!((super::doc::words(&posted.program), posted.warnings.contains(&lines[0])), ("S4000 F300. F1200.".to_owned(), true), "{:?}", posted.warnings);
    // The two answers.
    let before = d.text();
    give_material(&d.w, &mut d.h, &piece, STEEL.expect("steel")).expect("steel");
    assert_eq!((says(&d, 2), one_or_none(&d)), (STEEL, None));
    d.undo(1);
    assert_eq!(d.text(), before);
    let piece = one_or_none(&d).expect("a piece");
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("its own stock");
    assert_eq!(one_or_none(&d), None);
    d.undo(1);
    // An empty Setup3 with an old brass: the one material that is offered goes there too.
    d.setup(None);
    d.stock(3);
    d.material(3, BRASS);
    d.takes(3);
    let piece = one_or_none(&d).expect("a piece");
    assert!(!held(&d));
    assert_eq!(piece.materials(), [STEEL.expect("steel")]);
    give_material(&d.w, &mut d.h, &piece, STEEL.expect("steel")).expect("steel");
    assert_eq!((says(&d, 2), says(&d, 3)), (STEEL, STEEL));
    // The other way round: the setup of the block states none, with a cut or without.
    let mut d = Doc::blocks(&[None, STEEL]);
    d.takes(2);
    d.face(2);
    let piece = one_or_none(&d).expect("a piece");
    assert_eq!((piece.title().as_str(), piece.facts().as_str()), ("Setup1 states no material. Setup2 says Mild steel for the same piece", "nothing cuts there yet"));
    assert_eq!(Reading::of(&d.w).warnings(None).len(), 1, "at the cut of Setup2");
    d.face(1);
    assert!(!held(&d));
    let piece = one_or_none(&d).expect("a piece");
    assert_eq!((piece.facts().as_str(), piece.with_own_stock()), ("its tools do not take their numbers for Mild steel", None));
    // The document speaks for each setup.
    d.document(STEEL);
    assert_eq!(one_or_none(&d), None);
    // A setup without a stock has no place for the word.
    let mut d = Doc::blocks(&[STEEL]);
    d.setup(None);
    d.takes(2);
    d.face(2);
    let piece = one_or_none(&d).expect("a piece");
    assert!(piece.why_not(STEEL.expect("steel")).is_some() && piece.problem().contains("give Setup2 a stock and state Mild steel there"), "{}", piece.problem());
}

/// A post by operation gives the warning with each file that it is about, and the preview has it too.
#[test]
fn each_file_and_the_preview_have_the_warning() {
    use camcraft_app::commands::{CreateOperation, SetPostOptions};
    use camcraft_app::post_preview::{PreviewRequest, preview};
    use camcraft_app::{posting, schema};
    let mut d = Doc::blocks(&[STEEL, None]);
    d.takes(2);
    d.face(1);
    d.face(2);
    let op = camcraft_app::model::find_by_name(&d.w, "Op2").and_then(|e| camcraft_app::model::operation_of(&d.w, &e)).expect("Op2");
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Op2b", "T", op.src.clone(), op.params).expect("a second Face"));
    let d = d.generated();
    let about = |warnings: &[String]| warnings.iter().filter(|w| w.contains("states no material")).map(|w| w.split(':').next().unwrap_or_default().to_owned()).collect::<Vec<_>>();
    let dir = tempfile::tempdir().expect("a folder");
    let files = posting::post_per_op(&d.w, dir.path(), "p").expect("the files");
    let found: Vec<_> = files.iter().map(|f| (f.op.clone(), about(&f.posted.warnings))).collect();
    assert_eq!(found, [("Op1".to_owned(), vec![]), ("Op2".to_owned(), vec!["Op2".to_owned()]), ("Op2b".to_owned(), vec!["Op2b".to_owned()])]);
    let cps = posting::script_of(&schema::PostRef::Builtin).expect("the script").1;
    let shown = preview(&d.w, PreviewRequest { cps: &cps, path: None, sample: None, machine: None, options: None }).expect("a preview");
    assert!(shown.program.is_some());
    assert_eq!(about(&shown.warnings), ["Op2"]);
    assert!(shown.findings.iter().any(|f| f["kind"] == "one_piece_no_material" && f["blocks_post"] == false), "{:?}", shown.findings);
    let mut split = Doc::open(&d.text());
    let options = schema::PostOptions { between_setups: schema::BetweenSetups::FilePerSetup, ..posting::post_options(&split.w) };
    split.h.execute(&split.w, SetPostOptions::new(&split.w, options).expect("the option"));
    let files = posting::post_mounts(&split.w, &dir.path().join("a.nc")).expect("the files");
    assert_eq!(files.iter().map(|f| about(&f.posted.warnings).len()).collect::<Vec<_>>(), [0, 1]);
}

fn says(d: &Doc, setup: usize) -> Option<camcraft_app::tools::WorkMaterial> {
    stock_material::of_setup(&d.w, Some(&name(setup)))
}

/// One material for each stock of the piece, by name: one undo step, and the active setup stays.
/// The numbers are those of the pick of `main` on each stock.
#[test]
fn one_answer_is_one_step_on_each_stock_of_the_piece() {
    for (m, other) in [(STEEL, BRASS), (BRASS, STEEL)] {
        let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
        d.takes(2);
        d.takes(3);
        for i in 1..=3 {
            d.face(i);
        }
        let by_hand = {
            let mut d = Doc::open(&d.text());
            for i in 1..=3 {
                d.material(i, m);
            }
            d.on(3);
            d.text()
        };
        d.on(3);
        let (before, steps) = (d.text(), d.h.done_len());
        let piece = one(&d);
        give_material(&d.w, &mut d.h, &piece, m.expect("one")).expect("the answer");
        assert_eq!((says(&d, 1), says(&d, 2), says(&d, 3)), (m, m, m), "not {other:?}");
        assert_eq!((d.h.done_len(), setup::active(&d.w)), (steps + 1, Some(name(3))));
        assert_eq!(d.text(), by_hand);
        assert!(!held(&d) && d.posts().is_ok());
        let after = d.text();
        d.undo(1);
        assert_eq!(d.text(), before);
        assert!(held(&d), "the undo asks again");
        assert!(d.h.redo(&d.w));
        assert_eq!(d.text(), after);
    }
}

/// Two parts of one size, steel and brass, the second one turned, and nobody picked a source: `main`
/// takes the block over. The third answer is the own stock, and each setup posts as on `main`.
#[test]
fn a_second_part_gets_its_own_stock() {
    let jobs = super::jobs::all();
    let job = |name: &str| jobs.iter().find(|(n, _)| n == name).map(|(_, d)| Doc::open(&d.text())).expect("the job");
    let mut d = job("two parts, the second one turned");
    assert!(held(&d));
    assert_eq!(camcraft_app::setup_stock::stored(&d.w, "Setup2"), None);
    // The row and the page say the same.
    assert_eq!(camcraft_app::setup_stock::describe(&d.w, "Setup2").as_deref(), Some("What Setup1 leaves behind"));
    assert_eq!(one(&d).facts(), "Setup2 cuts what Setup1 leaves behind");
    let before = d.text();
    let piece = one(&d);
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("the answer");
    assert!(!held(&d));
    let line = super::table::line("two parts, the second one turned, its own stock", &d.program());
    assert!(include_str!("jobs_on_main.txt").lines().any(|main| main == line), "{line}");
    d.undo(1);
    assert_eq!(d.text(), before);
}

/// What another hand does between the drawing and the click.
type Change = (&'static str, fn(&mut Doc));

/// The user answers what he saw. When that changed, nothing is written.
#[test]
fn an_answer_to_an_older_reading_writes_nothing() {
    let changes: [Change; 9] = [
        ("another material", |d| d.material(2, Some(camcraft_app::tools::WorkMaterial::Copper))),
        ("the document speaks", |d| {
            d.document(BRASS);
            d.material(2, None);
        }),
        ("a third setup on the piece", |d| {
            d.setup(Some(2));
            d.takes(3);
        }),
        ("its own stock", |d| d.own(2)),
        ("another stock", |d| {
            d.delete_stock(1);
            d.stock(1);
            d.material(1, STEEL);
        }),
        ("the same stock, higher", |d| d.block(1, 30.0)),
        ("the same stock, at another place", |d| {
            d.on(1);
            let at = camcraft_app::schema::Location { pos: camcraft_app::geometry::Point3::new(5.0, 0.0, 0.0), ..Default::default() };
            let moved = camcraft_app::commands::SetStock::new(&d.w, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("a stock");
            d.h.execute(&d.w, moved);
        }),
        ("no cut", |d| d.suppress(2, true)),
        ("the first setup is gone", |d| d.delete_setup(1)),
    ];
    for (what, change) in changes {
        let mut d = pair();
        let seen = one(&d);
        change(&mut d);
        let text = d.text();
        let brass = give_material(&d.w, &mut d.h, &seen, BRASS.expect("brass")).err().unwrap_or_else(|| panic!("{what}")).to_string();
        let own = keep_own_stock(&d.w, &mut d.h, &seen, "Setup2").err().unwrap_or_else(|| panic!("{what}")).to_string();
        assert!(brass.contains("changed before the click. Nothing was written") && own == brass, "{what}: {brass}");
        assert_eq!(d.text(), text, "{what}");
    }
}

/// `SetStockMaterial` by a name does what it does for the active setup.
#[test]
fn the_pick_by_name_is_the_pick_on_the_page() {
    let mut d = pair();
    d.on(2);
    let named = SetStockMaterial::of(&d.w, Some("Setup1"), BRASS).expect("by name");
    d.h.execute(&d.w, named);
    assert_eq!((says(&d, 1), setup::active(&d.w)), (BRASS, Some(name(2))));
    let by_name = d.text();
    d.undo(1);
    d.material(1, BRASS);
    d.on(2);
    assert_eq!(d.text(), by_name);
}
