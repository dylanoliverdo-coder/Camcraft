//! Which metal lies in the vise of each setup, measured and not worked out: a job of the same shape is
//! simulated, and `setup_stock::incoming` gives the body. The block of each setup has its own width, and
//! each cut takes its own thickness off. So the width of a body says whose block it is, and its volume says
//! which cuts are in it. Nothing here knows the rule of the check or the way of the simulation.
//! Provenance: our own tests.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use camcraft_app::commands::{EditOperationParams, GenerateOperation, SetSetupStockSource, SetStock};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::schema::CopiedStock;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup};
use flecs_ecs::core::ComponentId;

use super::doc::*;

/// What a setup does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Does {
    Nothing,
    Cuts,
    /// A cut that is off.
    Off,
    Probes,
}

/// The shape of a setup: all that a body depends on, and no material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shape {
    pub does: Does,
    /// The source that somebody picked: the own stock (`true`), or what the setup before leaves behind.
    pub picked: Option<bool>,
    /// It holds the part in another way than the setup before it.
    pub turned: bool,
    /// Its block is 30 high and not 20.
    pub high: bool,
    /// Its block is a copy that nobody edited.
    pub copy: bool,
}

/// The body that comes into a setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// The setup whose block it is made of.
    pub block: usize,
    /// The setups whose cuts are in it.
    pub cuts: BTreeSet<usize>,
}

/// The step of the widths, mm. All blocks are the same block for the program: it reads 0.001 mm as equal.
const WIDTH: f64 = 0.0002;
/// The thickness that the cut of the first setup takes off, mm. Each next one takes two times as much.
const CUT: f64 = 0.125;

type Bodies = Arc<Vec<Option<Body>>>;

/// The body into each setup of the chain. `None`: the simulation gives no body that can be read.
pub fn bodies(chain: &[Shape]) -> Bodies {
    static KNOWN: OnceLock<Mutex<HashMap<Vec<Shape>, Bodies>>> = OnceLock::new();
    let known = KNOWN.get_or_init(Default::default);
    if let Some(found) = known.lock().expect("the lock").get(chain) {
        return Arc::clone(found);
    }
    let made: Bodies = Arc::new(measure(chain));
    known.lock().expect("the lock").insert(chain.to_vec(), Arc::clone(&made));
    made
}

/// The job of the shape: each block, hold and source, by the commands of the user.
pub fn document(chain: &[Shape]) -> Doc {
    let mut d = Doc::new();
    d.part();
    for (i, s) in chain.iter().enumerate() {
        d.setup(None);
        d.on(i + 1);
        let width = f64::from(u32::try_from(i).expect("a few setups")) * WIDTH;
        let block = StockShape::Box { dx: 60.0 + width, dy: 60.0, dz: if s.high { 30.0 } else { 20.0 } };
        d.h.execute(&d.w, SetStock::new(&d.w, block, Default::default()).expect("a block"));
    }
    let mut over = false;
    for (i, s) in chain.iter().enumerate() {
        over ^= s.turned;
        if over {
            d.turned(i + 1);
        }
        if s.copy {
            setup::stock_entity(&d.w, Some(&name(i + 1))).expect("the block").entity_view(&d.w).add(CopiedStock::id());
        }
    }
    for (i, s) in chain.iter().enumerate().skip(1) {
        match s.picked {
            Some(true) => pick_own(&mut d, i + 1),
            Some(false) => {
                d.takes(i + 1);
                // It is in force where the hold is another one, and then a pick needs a detour.
                if setup_stock::stored(&d.w, &name(i + 1)).is_none() {
                    d.own(i + 1);
                    d.takes(i + 1);
                }
            }
            None => {}
        }
        // What is in force before a pick is no pick.
        assert_eq!(setup_stock::stored(&d.w, &name(i + 1)).is_some(), s.picked.is_some(), "{chain:?}");
    }
    d
}

/// The own stock by hand, on each build: where it is in force, `main` takes the pick only by a detour.
fn pick_own(d: &mut Doc, setup: usize) {
    if SetSetupStockSource::new(&d.w, &name(setup), StockSource::Own).is_err() {
        d.takes(setup);
    }
    d.own(setup);
}

fn measure(chain: &[Shape]) -> Vec<Option<Body>> {
    let mut d = document(chain);
    let mut cut_before = false;
    let mut out = Vec::new();
    for (i, s) in chain.iter().enumerate() {
        let body = setup_stock::incoming(&d.w, &name(i + 1));
        // Before the first cut there is no program: the setup has its own block.
        out.push(if cut_before { body.as_ref().ok().and_then(|b| read(b, i, chain.len())) } else { Some(Body { block: i, cuts: BTreeSet::new() }) });
        match s.does {
            Does::Nothing => {}
            Does::Off => {
                d.face(i + 1);
                d.suppress(i + 1, true);
            }
            Does::Probes => probe(&mut d, i + 1),
            Does::Cuts => {
                let own = || setup_stock::effective_stock_aabb(&d.w, Some(&name(i + 1))).map(|b| (b.min.z, b.max.z));
                let Some((low, top)) = body.ok().map(|b| (b.min[2], b.max[2])).filter(|_| cut_before).or_else(own) else { return unknown(out, chain) };
                let left = (top - low).min(20.0) - CUT * f64::from(1_u32 << i);
                if !cut(&mut d, i + 1, low + left) {
                    return unknown(out, chain);
                }
                cut_before = true;
            }
        }
    }
    out
}

/// No body from here on can be read.
fn unknown(mut out: Vec<Option<Body>>, chain: &[Shape]) -> Vec<Option<Body>> {
    out.resize(chain.len(), None);
    out
}

/// The body by its width and its volume.
fn read(b: &setup_stock::Incoming, before: usize, setups: usize) -> Option<Body> {
    let width = b.max[0] - b.min[0];
    let whole = |v: f64| Some(v.round()).filter(|w| (v - w).abs() < 0.05 && *w >= 0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let number = |v: f64| whole(v).map(|v| v as usize);
    let block = number((width - 60.0) / WIDTH).filter(|b| *b < setups)?;
    let thick = b.volume / (width * 60.0);
    let marks = if thick > 20.0 - CUT * 0.5 { 0 } else { number((20.0 - thick) / CUT)? };
    let cuts: BTreeSet<usize> = (0..setups).filter(|k| marks >> k & 1 == 1).collect();
    (marks >> setups == 0 && cuts.iter().all(|k| *k < before)).then_some(Body { block, cuts })
}

/// A Face down to `z` in the setup.
fn cut(d: &mut Doc, setup: usize, z: f64) -> bool {
    d.face_to(setup, Some(z));
    let op = format!("Op{setup}");
    let mut p = model::find_by_name(&d.w, &op).and_then(|e| model::operation_of(&d.w, &e)).expect("the Face").params;
    let OpParams::Face { clearance_z, .. } = &mut p else { panic!("a Face") };
    *clearance_z = Height::fixed(60.0);
    d.h.execute(&d.w, EditOperationParams::new(&d.w, &op, p).expect("the clearance"));
    GenerateOperation::new(&d.w, &op).map(|made| d.h.execute(&d.w, made)).is_ok()
}

pub fn probe(d: &mut Doc, setup: usize) {
    use camcraft_app::commands::{AddTool, CreateOperation};
    if model::find_by_name(&d.w, "P").is_none() {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe").1;
        d.h.execute(&d.w, AddTool::new(&d.w, "P", tool).expect("tool"));
    }
    d.on(setup);
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Probe").expect("a probe kind");
    let made = CreateOperation::new(&d.w, &format!("Op{setup}"), "P", SrcRef::Stock, seed_params(kind)).expect("a probe operation");
    d.h.execute(&d.w, made);
    if let Ok(path) = GenerateOperation::new(&d.w, &format!("Op{setup}")) {
        d.h.execute(&d.w, path);
    }
}
