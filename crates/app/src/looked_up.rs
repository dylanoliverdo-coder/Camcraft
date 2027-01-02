//! What an operation reads of its tool and of the material of its stock, looked up one time for each revision of the
//! document. Each look walks over the names of the document, and a page of the window reads each operation many times
//! in a frame.
//!
//! Only while a [`frame`] lives, which the window holds while it draws. Everything else reads the document each time.
//! A command, generate, the checks, the post, its preview and an agent hold [`fresh`], so they do it inside a frame
//! too.
//!
//! The revision (`operation::display_revision`) moves with each write of a record that is read here (a name, a tool,
//! a setup, a stock, a material), by whichever way: a command, Undo, Redo, an agent. So an old answer has an old
//! revision. A write through `get::<&mut ...>` moves no revision: write these records with `set`, as each command does.
//! A tool that is typed in the library and not applied is not in the document, and not here.
//!
//! Provenance: our own rule over our own document records.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::thread::LocalKey;

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::World;

use crate::open_feeds::{Caps, Gives};
use crate::schema::FirstTraverseCache;
use crate::tools::WorkMaterial;

/// The answers of one revision of one document. The counter is held, so no other document can have the same one.
struct Kept {
    counter: Arc<AtomicU64>,
    at: u64,
    gives: Caps,
    materials: HashMap<Option<String>, Option<WorkMaterial>>,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
    static DRAWS: Cell<u32> = const { Cell::new(0) };
    static FRESH: Cell<u32> = const { Cell::new(0) };
    static LOOKS: Cell<u64> = const { Cell::new(0) };
}

/// How many looks this thread took from a document, for a test that counts those of one frame.
#[must_use]
pub fn looks() -> u64 {
    LOOKS.get()
}

/// A count on this thread that goes down again when the guard ends, in whichever order the guards end. The guard
/// stays on its thread.
pub struct Guard(&'static LocalKey<Cell<u32>>, PhantomData<*const ()>);

impl Guard {
    fn over(count: &'static LocalKey<Cell<u32>>) -> Self {
        count.set(count.get().saturating_add(1));
        Self(count, PhantomData)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

/// While it lives, this thread draws: the answers are kept and used.
#[must_use]
pub fn frame() -> Guard {
    Guard::over(&DRAWS)
}

/// While it lives, this thread reads the document each time, also inside a [`frame`]. Each door that makes or
/// judges something holds one: a command, generate, the checks, the post and its preview, an agent.
#[must_use]
pub fn fresh() -> Guard {
    Guard::over(&FRESH)
}

/// The answer that `find` has for this revision, else the one of `look`, which `keep` puts there.
fn known<A: Copy>(world: &World, find: impl FnOnce(&Kept) -> Option<A>, look: impl FnOnce() -> A, keep: impl FnOnce(&mut Kept, A)) -> A {
    let look = || {
        LOOKS.set(LOOKS.get().saturating_add(1));
        look()
    };
    if DRAWS.get() == 0 || FRESH.get() > 0 {
        return look();
    }
    let Some(counter) = world.try_get::<&FirstTraverseCache>(|c| c.rev.clone()) else { return look() };
    let at = counter.load(Relaxed);
    let same = |k: &Kept| k.at == at && Arc::ptr_eq(&k.counter, &counter);
    if let Some(answer) = KEPT.with_borrow(|k| k.as_ref().filter(|k| same(k)).and_then(find)) {
        return answer;
    }
    let answer = look();
    KEPT.with_borrow_mut(|k| {
        if !k.as_ref().is_some_and(same) {
            *k = Some(Kept { counter: counter.clone(), at, gives: Caps::new(), materials: HashMap::new() });
        }
        if let Some(k) = k {
            keep(k, answer);
        }
    });
    answer
}

/// What a tool gives on a setup (`key`), for an open feed.
pub(crate) fn gives(world: &World, key: &(usize, String, Option<String>), look: impl FnOnce() -> Gives) -> Gives {
    known(world, |k| k.gives.get(key).copied(), look, |k, gives| {
        k.gives.insert(key.clone(), gives);
    })
}

/// The material in force on the declared setup.
pub(crate) fn material(world: &World, setup: Option<&str>, look: impl FnOnce() -> Option<WorkMaterial>) -> Option<WorkMaterial> {
    let key = setup.map(str::to_owned);
    known(world, |k| k.materials.get(&key).copied(), look, |k, material| {
        k.materials.insert(key.clone(), material);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock, WithOpenFeeds};
    use crate::open_feeds::{OpenFeeds, pair};
    use crate::operation::{OpType, SrcRef, display_revision, seed_params};
    use crate::{model, posting, tools};

    /// A wrong answer in the keep is seen by a frame alone. The path, the checks and the program have the feed of
    /// the document.
    #[test]
    fn no_program_reads_what_a_frame_keeps() {
        let w = crate::world::new_world();
        let mut h = History::default();
        let tool = tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&w, AddTool::new(&w, "T", tools::Tool { feed: 400.0, cutting: Vec::new(), ..tool }).expect("tool"));
        h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        let made = CreateOperation::new(&w, "Op", "T", SrcRef::Stock, seed_params(OpType::Pocket.ordinal())).expect("pocket");
        h.execute(&w, WithOpenFeeds::new(made, "Op", OpenFeeds::BOTH));
        let z = |v: f64| serde_json::json!({ "reference": "top_of_stock", "offset": v });
        let heights = serde_json::json!({ "top_z": z(0.0), "bottom_z": z(-2.0) });
        h.execute(&w, crate::commands::EditOperationParams::with_params_patch(&w, "Op", &heights).expect("heights"));
        let runs = || pair(&model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("Op").params);
        let _ = display_revision(&w);
        // The frame lives until the end, as if each door were opened from the page.
        let _frame = frame();
        let poison = || {
            assert!(runs().is_some());
            KEPT.with_borrow_mut(|k| k.as_mut().expect("kept").gives.values_mut().for_each(|g| g.cap = Some(77.0)));
            assert_eq!(runs(), Some((77.0, 19.0)), "the frame reads the keep");
        };
        poison();
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("path"));
        let fed = model::toolpath_of(&w, &model::find_by_name(&w, "Op").expect("Op")).expect("path").path.moves;
        assert!(fed.iter().filter_map(|m| m.feed).all(|f| f <= 400.0 && f != 77.0) && fed.iter().any(|m| m.feed == Some(400.0)));
        poison();
        assert!(posting::verification_report(&w).problems.is_empty());
        let program = posting::post_setup_unwritten(&w).map(|p| p.program).expect("it posts");
        assert!(program.contains("F400.") && program.contains("F100.") && !program.contains("F77"), "{program}");
        let ask = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_job", "arguments": {} } }).to_string();
        let said = crate::mcp::answer_live_with(&w, &mut h, None, &ask, &crate::mcp::LiveOptions::default()).reply.expect("get_job");
        assert!(said.contains("400.0") && !said.contains("77.0"), "{said}");
        assert_eq!(runs(), Some((77.0, 19.0)), "and the frame has its own answer still");
    }

    /// The guards can end in any order, and none is left on.
    #[test]
    fn a_guard_ends_in_any_order() {
        let (a, b) = (frame(), frame());
        drop(a);
        assert_eq!(DRAWS.get(), 1);
        drop(b);
        let (a, f) = (frame(), fresh());
        drop(a);
        drop(f);
        assert_eq!((DRAWS.get(), FRESH.get()), (0, 0));
    }
}
