//! The jobs of #9632 as data. Each one gives a document; what `main` posts for it is
//! in `jobs_on_main.txt`, written by a run of `main` ([`super::table`] has the way).
//! Provenance: our own tests.

use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_proposal;
use camcraft_app::tools::WorkMaterial;

use super::doc::*;

type M = Option<WorkMaterial>;

/// The job of the issue: three setups on one block of brass. The first stock is deleted and made
/// again, and steel is picked on it.
fn issue() -> Doc {
    let mut d = Doc::new();
    d.document(STEEL);
    for i in 1..=3 {
        d.setup(None);
        d.stock(i);
        d.material(i, BRASS);
        d.face(i);
    }
    d.takes(2);
    d.takes(3);
    d.delete_stock(1);
    d.stock(1);
    d.material(1, STEEL);
    d
}

/// Brass in Setup1; Setup2 is a copy of its datum, takes the stock over and has a Face. Then steel
/// is picked in `active`.
fn picked(active: usize) -> Doc {
    let mut d = Doc::blocks(&[BRASS]);
    d.setup(Some(1));
    d.takes(2);
    d.face(2);
    d.material(active, STEEL);
    d
}

/// A copy of the datum of Setup2, with a Face.
fn copy_of_two(d: &mut Doc) {
    d.setup(Some(2));
    d.face(3);
}

/// Setup2 takes over a block that was picked, deleted and made again. `between`: before the new one.
fn made_again(document: M, pick: M, between: impl FnOnce(&mut Doc)) -> Doc {
    let mut d = Doc::new();
    d.document(document);
    d.setup(None);
    d.stock(1);
    d.material(1, pick);
    d.setup(Some(1));
    d.takes(2);
    d.delete_stock(1);
    between(&mut d);
    d.stock(1);
    d.face(1);
    d.face(2);
    d
}

/// Undo until the project is `text` again.
fn undo_to(d: &mut Doc, text: &str) {
    while d.text() != text {
        d.undo(1);
    }
}

/// Brass is picked for the block of Setup1, and steel for the document after it.
fn steel_for_the_document(face_first: bool) -> Doc {
    let mut d = Doc::blocks(&[None, None]);
    d.takes(2);
    if face_first {
        d.face(2);
    }
    d.material(1, BRASS);
    d.document(STEEL);
    d
}

/// Three setups with blocks and no cut, in these materials.
fn three(document: M, materials: [M; 3]) -> Doc {
    let mut d = Doc::blocks(&materials);
    d.document(document);
    d
}

/// Brass everywhere; steel is picked in Setup3 while it takes over from Setup2.
fn two_words() -> Doc {
    let mut d = three(None, [BRASS; 3]);
    d.takes(3);
    d.material(3, STEEL);
    d.own(3);
    d.takes(2);
    d.own(2);
    d.takes(3);
    d
}

/// A stock that is only proposed follows a part while its setup stands on another block.
fn proposed() -> Doc {
    let mut d = Doc::new();
    d.document(STEEL);
    d.part();
    d.setup(None);
    let margin = 2.0;
    let proposal = stock_proposal::propose(&d.w, margin).expect("a proposal");
    d.h.execute(&d.w, proposal);
    d.setup(Some(1));
    d.stock(1);
    d.material(1, BRASS);
    d.takes(2);
    let seen = stock_proposal::fitted(&d.w, Some("Setup2")).expect("the parts");
    d.h.execute(&d.w, ImportModel::from_mesh("more", cube(Point3::new(20.0, -5.0, 0.0), Point3::new(25.0, 5.0, 15.0))));
    stock_proposal::follow(&d.w, Some("Setup2"), &seen);
    d.undo(2);
    stock_proposal::follow(&d.w, Some("Setup2"), &seen);
    d.on(2);
    let stock = SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("use this stock");
    d.h.execute(&d.w, stock);
    d.face(2);
    d
}

/// Each job with its name.
pub fn all() -> Vec<(String, Doc)> {
    let mut out: Vec<(String, Doc)> = Vec::new();
    let mut job = |name: &str, d: Doc| out.push((name.to_owned(), d));
    job("the issue", issue());
    for active in [1, 2] {
        let on = |what: &str| format!("steel picked in Setup{active}, {what}");
        job(&on("no next step"), picked(active));
        let mut d = picked(active);
        d.delete_setup(1);
        job(&on("Setup1 is deleted"), d);
        let mut d = picked(active);
        d.own(2);
        job(&on("Setup2 to its own stock"), d);
        let mut d = picked(active);
        copy_of_two(&mut d);
        job(&on("a new Setup3 with the datum of Setup2"), d);
        let mut d = picked(active);
        copy_of_two(&mut d);
        d.takes(3);
        job(&on("that Setup3 takes the stock over"), d);
        let mut d = picked(active);
        d.undo(2);
        job(&on("undone"), d);
        let mut d = picked(active);
        d.material(1, None);
        d.material(2, None);
        job(&on("no material for each stock"), d);
        let mut d = picked(active);
        d.material(active, BRASS);
        job(&on("brass picked last"), d);
    }
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.takes(2);
    d.face(1);
    d.face(2);
    job("a project of before with steel and brass", Doc::open(&d.text()));
    d.reopen();
    d.material(2, STEEL);
    d.own(2);
    job("a project of before, steel is picked in Setup2, then its own stock", d);
    for (document, pick) in [(STEEL, BRASS), (BRASS, STEEL), (None, STEEL), (STEEL, STEEL)] {
        job(&format!("a block made again, document {document:?}, pick {pick:?}"), made_again(document, pick, |_| {}));
    }
    job("a block made again, steel picked in Setup2 between", made_again(STEEL, BRASS, |d| {
        d.own(2);
        d.material(2, STEEL);
        d.takes(2);
    }));
    job("a block made again, two new setups with the old names", made_again(STEEL, BRASS, |d| {
        d.delete_setup(2);
        d.delete_setup(1);
        d.setup(None);
        d.setup(None);
        d.takes(2);
    }));
    job("a block made again, the brass was undone", made_again(STEEL, STEEL, |d| {
        let deleted = d.text();
        d.stock(1);
        d.material(1, BRASS);
        d.delete_stock(1);
        undo_to(d, &deleted);
    }));
    let mut d = Doc::new();
    d.document(STEEL);
    d.setup(None);
    d.setup(None);
    d.takes(2);
    d.on(1);
    let before = d.text();
    d.stock(1);
    d.material(1, BRASS);
    d.delete_stock(1);
    undo_to(&mut d, &before);
    d.stock(1);
    d.face(1);
    d.face(2);
    job("a block made again, Setup2 takes over from a setup without a stock", d);
    let mut d = three(STEEL, [None, BRASS, None]);
    d.takes(3);
    d.delete_stock(2);
    d.takes(2);
    d.material(1, STEEL);
    d.own(2);
    d.stock(2);
    d.face(2);
    d.face(3);
    job("a new stock, Setup2 comes back to a new stock", d);
    job("a block made again, stainless for the document, undone", made_again(BRASS, STEEL, |d| {
        d.document(Some(WorkMaterial::Stainless304));
        d.undo(1);
    }));
    job("a block made again, saved and opened", made_again(BRASS, STEEL, Doc::reopen));
    job("a block made again, both setups are deleted", {
        let mut d = made_again(STEEL, BRASS, |d| {
            d.delete_setup(2);
            d.delete_setup(1);
            d.setup(None);
            d.setup(None);
            d.takes(2);
        });
        d.suppress(2, true);
        d
    });
    for face_first in [false, true] {
        let mut d = steel_for_the_document(face_first);
        job(&format!("steel for the document after brass, still taken over, Face first: {face_first}"), {
            let mut d = Doc::open(&d.text());
            if !face_first {
                d.face(2);
            }
            d
        });
        d.own(2);
        if !face_first {
            d.face(2);
        }
        job(&format!("steel for the document after brass, then its own stock, Face first: {face_first}"), d);
    }
    let mut d = steel_for_the_document(true);
    d.reopen();
    d.own(2);
    job("steel for the document after brass, its own stock, saved and opened", d);
    let mut d = steel_for_the_document(true);
    d.delete_setup(1);
    job("steel for the document after brass, Setup1 is deleted", d);
    let mut d = Doc::blocks(&[BRASS]);
    d.setup(None);
    d.takes(2);
    d.stock(2);
    d.document(STEEL);
    d.own(2);
    d.face(2);
    job("steel for the document after brass, Setup2 gets its first stock on the brass", d);
    job("a proposal, a proposed stock follows a part", proposed());
    let mut d = Doc::with_rows((1500.0, 200.0), &[(BRASS, 4000.0, 1200.0)]);
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.stock(i);
        d.material(i, m);
    }
    d.face(2);
    d.takes(2);
    job("a tool with no row for steel", d);
    let mut d = three(BRASS, [BRASS, None, None]);
    d.takes(3);
    d.material(3, STEEL);
    d.takes(2);
    d.own(3);
    d.face(3);
    job("three setups, 1: steel picked in the last one", d);
    let mut d = two_words();
    d.reopen();
    d.own(3);
    d.face(3);
    job("three setups, 2: saved with two words", d);
    let mut d = two_words();
    d.h.execute(&d.w, CreateSetup::new(&d.w, Some("Setup4"), Some("Setup3")).expect("a copy"));
    d.own(4);
    d.face(4);
    job("three setups, 3: a copy of Setup3", d);
    let mut d = Doc::blocks(&[BRASS, BRASS]);
    d.h.execute(&d.w, ReorderSetup::new(&d.w, "Setup2", 0).expect("order"));
    d.takes(1);
    d.material(1, STEEL);
    d.delete_setup(2);
    d.delete_setup(1);
    d.setup(None);
    d.face(1);
    job("two setups, the first stock outlives its setup", d);
    let mut d = Doc::blocks(&[None, STEEL]);
    d.document(BRASS);
    d.takes(2);
    d.face(2);
    job("two setups, before the stock is deleted", Doc::open(&d.text()));
    d.reopen();
    d.delete_stock(2);
    d.stock(2);
    job("two setups, the stock of Setup2 is made again", d);
    let mut d = three(None, [STEEL, BRASS, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(2);
    d.face(3);
    d.delete_setup(1);
    job("three setups, 4: the setup before is deleted", d);
    // A file in which Setup2 has brass and Setup3 steel, and both take over the steel of Setup1.
    let old = || {
        let mut d = three(STEEL, [STEEL, BRASS, STEEL]);
        d.face(2);
        d.face(3);
        d.takes(2);
        d.takes(3);
        Doc::open(&d.text())
    };
    job("steel, brass, steel: as the file is", old());
    let mut d = old();
    d.delete_setup(1);
    job("steel, brass, steel: Setup1 is deleted", d);
    let mut d = old();
    d.own(2);
    job("steel, brass, steel: Setup2 to its own stock", d);
    // Setup2 is a copy that nobody uses. Its page says that it has its own stock, and Setup3 takes that.
    let mut d = Doc::blocks(&[BRASS]);
    d.setup(Some(1));
    d.material(1, STEEL);
    d.setup(Some(2));
    d.takes(3);
    d.face(1);
    d.face(3);
    job("a copy without a cut between", d);
    // Setup1 states nothing, and two later setups cut in two metals.
    let mut d = Doc::blocks(&[None, STEEL, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(2);
    d.face(3);
    job("none, steel, brass: cuts in the last two", Doc::open(&d.text()));
    d.suppress(2, true);
    job("none, steel with no cut, brass", d);
    // Setup2 is empty and has an old brass.
    let mut d = Doc::blocks(&[STEEL, BRASS, STEEL]);
    d.takes(2);
    d.takes(3);
    d.face(1);
    d.face(3);
    job("steel, an empty brass, steel", Doc::open(&d.text()));
    d.face(2);
    job("steel, brass with its first cut, steel", Doc::open(&d.text()));
    d.suppress(2, true);
    job("steel, brass with its cut off, steel", d);
    // Two loose parts of the same size, and nobody picked a source.
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.face(1);
    d.face(2);
    job("two parts, held in the same way", d);
    let mut d = Doc::new();
    d.part();
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.stock(i);
        d.material(i, m);
        if i == 2 {
            d.turned(2);
        }
    }
    d.face(1);
    d.face(2);
    job("two parts, the second one turned", Doc::open(&d.text()));
    d.own(2);
    job("two parts, the second one turned, its own stock", d);
    super::same_hold_jobs::add(&mut job);
    out
}
