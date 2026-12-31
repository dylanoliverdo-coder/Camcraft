//! #10010: the chain of setups of `behind_clip_chains`, as a job by the commands of the user, and the metal
//! that the full program simulation brings into its last setup.
//! Provenance: our own tests.

use super::super::*;
use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::geo2d::Point2;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock_sim::Body;

pub(super) const LAST: &str = "Last";
/// The part, in each hold: a turn is round its middle.
const LOW: f64 = 3.0;
pub(super) const HIGH: f64 = 18.0;

pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    pub(super) fn one_in(&mut self, n: u64) -> bool {
        self.roll(n) == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Does {
    Nothing,
    /// A face, so many mm off.
    Cuts(f64),
    /// The same, and off.
    Off(f64),
    Probes,
    /// A face at the other copies of its folder only.
    Beside(f64),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Link {
    pub(super) does: Does,
    /// The source that somebody picked: own (`true`), or what is left.
    pub(super) picked: Option<bool>,
    pub(super) turned: bool,
    /// The turn by 30 degrees about X, after the turn over.
    pub(super) tilted: bool,
    /// A block that is set by hand.
    pub(super) block: Option<[f64; 3]>,
    pub(super) other_machine: bool,
}

impl Link {
    /// One letter for each thing that it is.
    pub(super) fn kind(&self) -> String {
        let does = match self.does {
            Does::Nothing => "empty",
            Does::Cuts(_) => "cut",
            Does::Off(_) => "off",
            Does::Probes => "probe",
            Does::Beside(_) => "copies",
        };
        let sizes = |b: [f64; 3]| {
            let of = |v: f64, was: f64, words: [&'static str; 2]| if v > was { words[0] } else if v < was { words[1] } else { "" };
            [of(b[0], 64.0, [" wider", " narrower"]), of(b[1], 53.72, [" deeper", " shallower"]), of(b[2], 29.0, [" higher", " lower"])].concat()
        };
        let block = self.block.map(|b| Some(sizes(b)).filter(|s| !s.is_empty()).unwrap_or_else(|| " equal".into()));
        let says = [
            block.as_deref(),
            self.tilted.then_some(" tilted"),
            self.turned.then_some(" turned"),
            self.picked.map(|own| if own { " picked" } else { " takes" }),
            self.other_machine.then_some(" machine"),
        ];
        does.chars().chain(says.into_iter().flatten().flat_map(str::chars)).collect()
    }
}

/// `odds`: one setup in so many has a pick, and one is on another machine.
pub(super) fn link(d: &mut Dice, first: bool, odds: Option<[u64; 2]>) -> Link {
    #[allow(clippy::cast_precision_loss)]
    let deep = if first { (1 + d.roll(10)) as f64 } else { (1 + d.roll(3)) as f64 };
    let does = match d.roll(if first { 5 } else { 9 }) {
        0..=3 => Does::Cuts(deep),
        4 if first => Does::Nothing,
        4 => Does::Off(deep),
        5 => Does::Probes,
        6 => Does::Beside(deep),
        _ => Does::Nothing,
    };
    // A side is most often the one of the first block, so that a chain differs in few things.
    let block = d.one_in(3).then(|| {
        let mut of = |all: [f64; 6]| all[usize::try_from(d.roll(6)).unwrap_or(0)];
        [of([64.0, 64.0, 64.0, 60.0, 50.0, 66.0]), of([53.72, 53.72, 53.72, 53.72, 50.0, 56.0]), of([29.0, 29.0, 35.0, 24.0, 31.0, 27.0])]
    });
    if first {
        return Link { does, picked: None, turned: false, tilted: false, block: None, other_machine: false };
    }
    let picked = match d.roll(odds.map_or(8, |o| 2 * o[0])) {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    };
    Link { does, picked, turned: d.one_in(4), tilted: d.one_in(10), block, other_machine: d.one_in(odds.map_or(12, |o| o[1])) }
}

/// The job, and its cuts: (setup, bottom).
pub(super) struct Made {
    pub(super) w: World,
    pub(super) h: History,
    pub(super) cuts: Vec<(usize, f64)>,
}

fn setup_name(i: usize, n: usize) -> String {
    if i + 1 == n { LAST.into() } else { format!("Setup{}", i + 1) }
}

fn top(w: &World, setup: &str) -> Option<f64> {
    setup_stock::incoming(w, setup).ok().map(|b| b.max[2]).or_else(|| setup_stock::effective_stock_aabb(w, Some(setup)).map(|b| b.max.z))
}

/// A face of the whole stock down to `z`.
fn face_op(m: &mut Made, op_name: &str, z: f64) -> bool {
    let mut p = face(z);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    let Ok(made) = CreateOperation::new(&m.w, op_name, TOOL, SrcRef::Stock, p) else { return false };
    m.h.execute(&m.w, made);
    GenerateOperation::new(&m.w, op_name).map(|g| m.h.execute(&m.w, g)).is_ok()
}

fn base() -> Made {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, LOW), Point3::new(30.0, 24.0, HIGH))));
    h.execute(&w, SetStock::new(&w, RAW, Location::default()).expect("stock"));
    for name in [TOOL, "PRB-0400", "DR-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
    }
    Made { w, h, cuts: Vec::new() }
}

/// The setups with their blocks, holds, machines and sources. The last one takes the part over.
fn setups(chain: &[Link]) -> Option<Made> {
    let mut m = base();
    let n = chain.len();
    let mut over = false;
    for i in 0..n {
        let (name, before) = (setup_name(i, n), i.checked_sub(1).map(|b| setup_name(b, n)));
        m.h.execute(&m.w, CreateSetup::new(&m.w, Some(&name), before.as_deref()).expect("setup"));
    }
    for (i, l) in chain.iter().enumerate() {
        let name = setup_name(i, n);
        over ^= l.turned;
        if over {
            m.h.execute(&m.w, AlignPartToSetup::preset(&m.w, &name, AlignPreset::FlipX).expect("turn"));
        }
        if l.tilted {
            m.h.execute(&m.w, AlignPartToSetup::turn_by(&m.w, &name, [30.0, 0.0, 0.0], TurnPivot::PartCentre).ok()?);
        }
        if let Some([dx, dy, dz]) = l.block {
            activate(&m.w, &mut m.h, &name);
            m.h.execute(&m.w, SetStock::new(&m.w, StockShape::Box { dx, dy, dz }, Location::default()).expect("block"));
        }
        if l.other_machine {
            m.h.execute(&m.w, SetSetupMachine::builtin(&m.w, &name, "Tormach 770M").expect("machine"));
        }
        if let Some(own) = l.picked {
            pick(&m.w, &mut m.h, &name, if own { StockSource::Own } else { StockSource::FromPrevious }).then_some(())?;
        }
    }
    Some(m)
}

/// What each setup does. `None`: a cut with no path, so there is no job.
/// `first` comes before the first cut.
pub(super) fn job(chain: &[Link], first: impl FnOnce(&mut Made) -> Option<()>) -> Option<Made> {
    let (mut m, n) = (setups(chain)?, chain.len());
    activate(&m.w, &mut m.h, LAST);
    first(&mut m)?;
    for (i, l) in chain.iter().enumerate() {
        let (name, op_name) = (setup_name(i, n), format!("Op{}", i + 1));
        activate(&m.w, &mut m.h, &name);
        match l.does {
            Does::Nothing => {}
            Does::Cuts(d) | Does::Off(d) | Does::Beside(d) => {
                let z = top(&m.w, &name)? - d;
                if !face_op(&mut m, &op_name, z) {
                    return None;
                }
                match l.does {
                    Does::Off(_) => m.h.execute(&m.w, EditOperationParams::with_suppressed(&m.w, &op_name, true).ok()?),
                    Does::Beside(_) => {
                        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
                        let folder = CreatePatternFolder::new(&m.w, &row, PatternOrder::ByTool, &[op_name]).ok()?;
                        let key = folder.name().to_owned();
                        m.h.execute(&m.w, folder);
                        m.h.execute(&m.w, SetPatternInstanceEnabled::new(&m.w, &key, 1, false).ok()?);
                        let path = GenerateOperation::new(&m.w, &format!("Op{}", i + 1)).ok()?;
                        m.h.execute(&m.w, path);
                    }
                    _ => m.cuts.push((i, z)),
                }
            }
            Does::Probes => {
                let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params)?;
                let OpParams::Probe { target, clearance_z, .. } = &mut p else { return None };
                (*target, *clearance_z) = ([0.0, 0.0, top(&m.w, &name)?], Height::fixed(80.0));
                m.h.execute(&m.w, CreateOperation::new(&m.w, &op_name, "PRB-0400", SrcRef::Stock, p).ok()?);
                let path = GenerateOperation::new(&m.w, &op_name).ok()?;
                m.h.execute(&m.w, path);
            }
        }
    }
    // A folder changes the stamps of the operations before it.
    for (op_name, _) in camcraft_app::setup::operation_order(&m.w) {
        if let Ok(path) = GenerateOperation::new(&m.w, &op_name) {
            m.h.execute(&m.w, path);
        }
    }
    Some(m)
}

/// The metal in the last setup, by the simulation of the whole program as it stands: each operation is in it, the
/// last one too, and no rule of the check or of these tests. `None`: the simulation refuses the program.
pub(super) struct Metal(Body);

impl Metal {
    pub(super) fn of(m: &Made) -> Option<Self> {
        camcraft_app::stock_sim::incoming_body(&m.w, LAST).ok().map(Self)
    }

    /// The metal by the rule of #9854: the own stock of setup `at` is picked, so another part starts there. It is the
    /// simulation of a second document without the setups before `at`, where a Face over the block, in the air, makes
    /// that setup a step. `None`: that document cannot be made.
    pub(super) fn of_the_pick(m: &Made, at: usize, setups: usize) -> Option<Self> {
        let mut other = without(m, setups, &(0..at).collect::<Vec<_>>())?;
        if m.cuts.iter().all(|(i, _)| *i != at) {
            let name = setup_name(at, setups);
            activate(&other.w, &mut other.h, &name);
            let z = setup_stock::effective_stock_aabb(&other.w, Some(&name))?.max.z;
            face_op(&mut other, "Air", z).then_some(())?;
        }
        generate(&mut other);
        Self::of(&other)
    }

    /// The metal in the program of the machine of the last setup: the same job without the setups on the other ones.
    pub(super) fn on_its_machine(m: &Made, setups: usize) -> Option<Self> {
        let away: Vec<usize> = (0..setups).filter(|i| !on_the_machine_of_the_last(m, *i, setups)).collect();
        let mut other = without(m, setups, &away)?;
        generate(&mut other);
        Self::of(&other)
    }

    /// The lowest and the highest Z.
    pub(super) fn z(&self) -> Option<(f64, f64)> {
        self.0.holding_bounds().map(|(lo, hi)| (lo.z, hi.z))
    }

    /// How far its faces are known, mm.
    pub(super) fn known_to(&self) -> f64 {
        if self.0.has_continuous_history() { 0.01 } else { 2.0 * self.0.dex.cell }
    }

    /// How deep the box stands in it, on lines through the box, a hair inside its sides.
    pub(super) fn depth(&self, low: [f64; 3], high: [f64; 3]) -> f64 {
        let at = |i: u32, n: u32, side: usize| low[side] + 0.02 + (high[side] - low[side] - 0.04) * f64::from(i) / f64::from(n);
        let mut deep = 0.0_f64;
        for (i, j) in (0..=64).flat_map(|i| (0..=16).map(move |j| (i, j))) {
            let (x, y) = (at(i, 64, 0), at(j, 16, 1));
            let spans = if self.0.has_continuous_history() {
                self.0.continuous_spans_at(x, y).unwrap_or_default()
            } else {
                self.0.dex.col(Point2::new(x, y)).filter(|k| !self.0.empty_at(*k)).and_then(|k| self.0.material_spans_at(k).ok()).unwrap_or_default()
            };
            deep = spans.iter().map(|s| s.1.min(high[2]) - s.0.max(low[2])).fold(deep, f64::max);
        }
        deep
    }
}

pub(super) fn on_the_machine_of_the_last(m: &Made, i: usize, setups: usize) -> bool {
    let machine = |i: usize| camcraft_app::setup_mount::machine_of(&m.w, Some(&setup_name(i, setups)));
    machine(i) == machine(setups - 1)
}

fn generate(m: &mut Made) {
    for (op_name, _) in camcraft_app::setup::operation_order(&m.w) {
        if let Ok(path) = GenerateOperation::new(&m.w, &op_name) {
            m.h.execute(&m.w, path);
        }
    }
}

/// The job without the setups `away` and their operations.
fn without(m: &Made, setups: usize, away: &[usize]) -> Option<Made> {
    use camcraft_app::commands::{DeleteEntity, DeleteSetup};
    let mut other = Made { w: new_world(), h: History::default(), cuts: Vec::new() };
    project::open(&other.w, &project::save_text(&m.w).ok()?).ok()?;
    // A folder of an operation that goes away: a member is not deleted alone.
    for (key, def) in camcraft_app::pattern_folder::folders(&other.w) {
        if away.iter().any(|i| def.members.iter().any(|m| m == &format!("Op{}", i + 1))) {
            other.h.execute(&other.w, camcraft_app::commands::DeletePatternFolder::new(&other.w, &key).ok()?);
        }
    }
    for i in away {
        let op_name = format!("Op{}", i + 1);
        if model::find_by_name(&other.w, &op_name).is_some() {
            other.h.execute(&other.w, DeleteEntity::new(&other.w, &op_name).ok()?);
        }
        other.h.execute(&other.w, DeleteSetup::new(&other.w, &setup_name(*i, setups)).ok()?);
    }
    Some(other)
}
