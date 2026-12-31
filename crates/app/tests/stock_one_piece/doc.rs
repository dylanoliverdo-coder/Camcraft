//! The document of the tests of #9632: setups on blocks with a material each, a tool with a row for
//! steel and one for brass, and a Face in some setups. It uses the commands of the app only, so the
//! same file runs on a build without the check.
//! Provenance: our own tests.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteEntity, DeleteSetup, EditOperationParams, GenerateOperation, History,
    ImportModel, SetSetupStockSource, SetStock, SetStockMaterial, SetWorkMaterial,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project, setup};
use flecs_ecs::prelude::World;

pub const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
pub const BRASS: Option<WorkMaterial> = Some(WorkMaterial::Brass);

pub struct Doc {
    pub w: World,
    pub h: History,
}

pub fn name(setup: usize) -> String {
    format!("Setup{setup}")
}

impl Doc {
    /// The tool of the jobs: S4000 F800, steel S1500 F120, brass S4000 F1200.
    pub fn new() -> Self {
        Self::with_rows((4000.0, 800.0), &[(STEEL, 1500.0, 120.0), (BRASS, 4000.0, 1200.0)])
    }

    pub fn with_rows((rpm, feed): (f64, f64), rows: &[(Option<WorkMaterial>, f64, f64)]) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
        let cutting = rows.iter().map(|(m, s, f)| CuttingRow::plain(*m, *s, *f)).collect();
        let t = Tool { rpm, feed, tool_material: Some(ToolMaterial::Carbide), cutting, ..t };
        d.h.execute(&d.w, AddTool::new(&d.w, "T", t).expect("tool"));
        d
    }

    /// Setups with a block each, in these materials.
    pub fn blocks(materials: &[Option<WorkMaterial>]) -> Self {
        let mut d = Self::new();
        for (i, m) in materials.iter().enumerate() {
            d.setup(None);
            d.stock(i + 1);
            d.material(i + 1, *m);
        }
        d
    }

    pub fn setup(&mut self, from: Option<usize>) {
        self.h.execute(&self.w, CreateSetup::new(&self.w, None, from.map(name).as_deref()).expect("setup"));
    }

    pub fn on(&mut self, setup: usize) {
        self.h.execute(&self.w, ActivateSetup::new(&self.w, Some(&name(setup))).expect("active"));
    }

    pub fn stock(&mut self, setup: usize) {
        self.block(setup, 20.0);
    }

    pub fn block(&mut self, setup: usize, dz: f64) {
        self.block_at(setup, dz, 0.0);
    }

    /// A block whose middle is at `x`.
    pub fn block_at(&mut self, setup: usize, dz: f64, x: f64) {
        self.on(setup);
        let at = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
        self.h.execute(&self.w, SetStock::new(&self.w, StockShape::Box { dx: 60.0, dy: 60.0, dz }, at).expect("stock"));
    }

    /// The pick on the stock page. A pick that the program refuses changes nothing.
    pub fn material(&mut self, setup: usize, m: Option<WorkMaterial>) {
        self.on(setup);
        if let Ok(pick) = SetStockMaterial::new(&self.w, m) {
            self.h.execute(&self.w, pick);
        }
    }

    pub fn document(&mut self, m: Option<WorkMaterial>) {
        if let Ok(pick) = SetWorkMaterial::new(&self.w, m) {
            self.h.execute(&self.w, pick);
        }
    }

    pub fn takes(&mut self, setup: usize) {
        if setup_stock::effective(&self.w, &name(setup)) != Some(StockSource::FromPrevious) {
            self.h.execute(&self.w, SetSetupStockSource::new(&self.w, &name(setup), StockSource::FromPrevious).expect("source"));
        }
    }

    /// The own stock, picked by hand. In the same hold it is in force before the pick, and `main`
    /// refuses the pick there (#9854). The program of `main` is the same with it and without.
    pub fn own(&mut self, setup: usize) {
        if let Ok(own) = SetSetupStockSource::new(&self.w, &name(setup), StockSource::Own) {
            self.h.execute(&self.w, own);
        }
    }

    pub fn delete_stock(&mut self, setup: usize) {
        let stock = setup::stock_entity_name(&self.w, Some(&name(setup)));
        self.h.execute(&self.w, DeleteEntity::new(&self.w, &stock).expect("delete the stock"));
    }

    pub fn delete_setup(&mut self, setup: usize) {
        self.h.execute(&self.w, DeleteSetup::new(&self.w, &name(setup)).expect("delete the setup"));
    }

    /// A Face with the seeds of the tool, `OpN` in setup N.
    pub fn face(&mut self, setup: usize) {
        self.face_to(setup, None);
    }

    /// The same Face, down to `z`.
    pub fn face_to(&mut self, setup: usize, z: Option<f64>) {
        self.on(setup);
        let t = model::find_by_name(&self.w, "T").and_then(|e| model::tool_of(&self.w, &e)).expect("tool");
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
        seed_for_tool(&self.w, &mut p, &t);
        if let (OpParams::Face { cut_z, clearance_z, .. }, Some(z)) = (&mut p, z) {
            (*cut_z, *clearance_z) = (Height::fixed(z), Height::fixed(40.0));
        }
        self.h.execute(&self.w, CreateOperation::new(&self.w, &format!("Op{setup}"), "T", SrcRef::Stock, p).expect("operation"));
    }

    pub fn suppress(&mut self, setup: usize, off: bool) {
        self.h.execute(&self.w, EditOperationParams::with_suppressed(&self.w, &format!("Op{setup}"), off).expect("on or off"));
    }

    /// A part, so that a setup can hold it in another way.
    pub fn part(&mut self) {
        self.h.execute(&self.w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 15.0))));
    }

    /// The part upside down in `setup`.
    pub fn turned(&mut self, setup: usize) {
        self.h.execute(&self.w, AlignPartToSetup::angles(&self.w, &name(setup), [180.0, 0.0, 0.0]).expect("turn"));
    }

    pub fn undo(&mut self, steps: usize) {
        for _ in 0..steps {
            assert!(self.h.undo(&self.w), "nothing to undo");
        }
    }

    pub fn text(&self) -> String {
        project::save_text(&self.w).expect("save")
    }

    pub fn open(text: &str) -> Self {
        let w = new_world();
        project::open(&w, text).expect("open");
        Self { w, h: History::default() }
    }

    pub fn reopen(&mut self) {
        *self = Self::open(&self.text());
    }

    /// Generate each operation that is on, on a copy of the document.
    pub fn generated(&self) -> Self {
        let mut d = Self::open(&self.text());
        for (op, e) in setup::operation_order(&d.w) {
            if model::operation_of(&d.w, &e).is_some_and(|op| !op.suppressed) {
                d.h.execute(&d.w, GenerateOperation::new(&d.w, &op).unwrap_or_else(|e| panic!("generate {op}: {e}")));
            }
        }
        d
    }

    /// The same; an operation that the app cannot generate stays as it is.
    pub fn generated_where_it_can(&self) -> Self {
        let mut d = Self::open(&self.text());
        for (op, _) in setup::operation_order(&d.w) {
            if let Ok(made) = GenerateOperation::new(&d.w, &op) {
                d.h.execute(&d.w, made);
            }
        }
        d
    }

    /// The program of the whole document, or why the post refuses it.
    pub fn program(&self) -> Result<String, String> {
        posting::post_setup_unwritten(&self.generated().w).map(|posted| posted.program)
    }

    /// The post of the paths that are there.
    pub fn posts_as_it_is(&self) -> Result<String, String> {
        posting::post_setup_unwritten(&self.w).map(|posted| posted.program)
    }

    /// The program as [`words`], or why the post refuses it.
    pub fn posts(&self) -> Result<String, String> {
        self.program().map(|text| words(&text))
    }
}

/// The S and the F words of a program in their order, a word that stays the same one time.
pub fn words(program: &str) -> String {
    let number = |w: &&str| w.starts_with(['S', 'F']) && w[1..].starts_with(|c: char| c.is_ascii_digit());
    let mut out: Vec<&str> = program.split_whitespace().filter(number).collect();
    out.dedup();
    out.join(" ")
}
