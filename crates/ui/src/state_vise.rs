//! Built-in vise state (#788): the "Add built-in vise…" dialog's draft
//! and the handlers its commands land through. Placing is the undoable
//! `InsertVise` (the fixture library's insert path); editing a placed
//! vise's jaw opening or dimensions is the undoable `SetVise`. The drafts
//! are view state, never history.
//! Provenance: our own dialog state over our own vise commands.

use camcraft_app::commands::{Command, CommandError, ConfirmHang, InsertVise, SeatFixture, SetStock, SetVise, VisePlacement, vise_follow::StockInVise, vise_raise::RaiseInVise, vise_refit::{Closed, TurnInVise}, vise_turn_place::{TurnAdvice, TurnAndPlace}};
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::commands::from_euler_degrees;
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::vise::{self, ViseParams};
use camcraft_app::vise_fit;

use super::{ErrorScope, FixtureLibDialog, State};

#[path = "state_vise_fit.rs"]
mod fit_read;
pub use fit_read::HoldRead;
use crate::egui_app::vise_card;

/// What a fit was read from: the document and its revision, the setup, the
/// figures, the turn.
type FitOf = (u64, u64, String, ViseParams, f64);

/// "Add built-in vise…": the picked size row, its (editable) figures,
/// and where it goes - fitted to the stock, or at a typed pose.
#[derive(Clone, Debug, PartialEq)]
pub struct ViseDraft {
    /// The Fixtures node's setup (`""` - the implicit setup).
    pub setup: String,
    /// Index into `vise::presets()` (standard rows, then self-centering).
    pub size: usize,
    pub params: ViseParams,
    /// Against the setup's stock, jaws opened to it (the default).
    pub fit_stock: bool,
    /// The vise frame's origin (fixed jaw face, centred, at the floor; a
    /// self-centering vise's centre between the jaws), mm.
    pub pos: [f64; 3],
    pub yaw_deg: f64,
    pub error: Option<String>,
    /// What fitting would do right now, refreshed each frame by the
    /// dialog from the app's `vise_fit::preview` (`None` before the first
    /// frame: Fit stands as ticked).
    pub fit: Option<vise_fit::VisePreview>,
    /// What `fit` was read from: a fit to a machined stock runs the program
    /// simulation, so it is read again only when one of these changed.
    pub(crate) fit_of: Option<Box<FitOf>>,
    /// What to do when the stock is too wide for this vise as it lies, read with
    /// `fit` (#7910).
    pub advice: Option<TurnAdvice>,
    /// The seat check has a good word on the vise as "Place" would put it: only then the
    /// dialog says on what the stock sits. Read with `fit`.
    pub holds: bool,
    /// Why the check has no good word on it.
    pub no_word: Option<String>,
    pub hold: HoldRead,
}

impl ViseDraft {
    /// A fresh draft on size row `size`, half open.
    #[must_use]
    pub fn new(setup: String, size: usize) -> Self {
        let size = size.min(vise::presets().count().saturating_sub(1));
        let params = vise::preset(size).map_or_else(empty_params, vise::ViseSize::half_open);
        Self { setup, size, params, fit_stock: true, pos: [0.0; 3], yaw_deg: 0.0, error: None, fit: None, fit_of: None, advice: None, holds: false, no_word: None, hold: HoldRead::Waits }
    }

    /// Pick size row `size`: its figures replace the draft's.
    pub fn pick(&mut self, size: usize) {
        if let Some(row) = vise::preset(size) {
            self.size = size;
            self.params = row.half_open();
            self.error = None;
        }
    }
}

/// A number of a vise row on its way to the queue (`vise_card::settle`): only
/// while a drag goes on it stays for more than the frame that wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct HoldingEdit {
    pub vise: String,
    pub setup: Option<String>,
    pub field: HoldingField,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldingField {
    /// How far the jaws are open.
    Opening,
    /// How far the top of the stock stands over the jaws.
    Above,
}

/// The document and its newest history step.
type Step = (u64, Option<u64>);

/// The view state of the Workholding rows.
#[derive(Default)]
pub struct HoldingUi {
    pub edit: Option<HoldingEdit>,
    /// The document and the history step of the last move, and its line for each vise.
    said: Option<(Step, Vec<(String, String)>)>,
    pub(crate) facts: crate::egui_app::ViseFacts,
}

/// The moves of the part, a vise and its parallels, each one undo step.
#[derive(Clone, Debug, PartialEq)]
pub enum HoldingCmd {
    /// The part turns from where it lies, about its middle; the vises close on it.
    Turn { setup: String, angles: [f64; 3] },
    /// The top of the stock goes `above` mm over the jaws, on parallels.
    Raise { setup: Option<String>, vise: String, above: f64 },
    /// The part turns a quarter, and a new vise is fitted to it.
    TurnAndPlace { setup: String, params: ViseParams, yaw_deg: f64 },
}

/// "; moved: Parallels, Vise 125 mm": each fixture that a step moves is in its line.
fn moved_words(names: &[String]) -> String {
    if names.is_empty() { String::new() } else { format!("; moved: {}", names.join(", ")) }
}

/// "; Vise 125 mm ends below the table by 15.000 mm. Raise the stock first if it must stay
/// on the table": what a step drove under the machine table.
fn table_words(state: &State, setup: Option<&str>, moved: &[String]) -> String {
    let u = state.units();
    let below = camcraft_app::fixture::below_the_table(&state.world, setup);
    let words = below.iter().filter(|(n, _)| moved.contains(n)).map(|(n, by)| format!("; {n} ends below the table by {} {}", camcraft_app::units::len(*by, u, 3), u.suffix()));
    let words: String = words.collect();
    if words.is_empty() { words } else { format!("{words}. Raise the stock first if it must stay on the table") }
}

/// "jaws 60.000 to 100.000 mm, parallels of 16.000 mm 54.000 to 94.000 mm apart, the
/// stock stays 5.000 mm over the jaws".
fn closed_words(c: &Closed, u: camcraft_app::units::Unit) -> String {
    let len = |v: f64| camcraft_app::units::len(v, u, 3);
    let mm = u.suffix();
    let mut words = format!("jaws {} to {} {mm}", len(c.opening.0), len(c.opening.1));
    match &c.parallels {
        Some(p) => words.push_str(&format!(", parallels of {} {mm} from {} to {} {mm} apart", len(p.height), len(p.gap.0), len(p.gap.1))),
        None => words.push_str(", no parallels"),
    }
    let moved = |(a, b): (f64, f64)| (a - b).abs() > camcraft_app::held_stock::TOL;
    if moved(c.above) {
        words.push_str(&format!(", the stock {} to {} {mm} over the jaws", len(c.above.0), len(c.above.1)));
    } else {
        words.push_str(&format!(", the stock stays {} {mm} over the jaws", len(c.above.1)));
    }
    if moved(c.low) {
        words.push_str(&format!(", its lowest face from Z {} to {} {mm}", len(c.low.0), len(c.low.1)));
    }
    words
}

/// A placeholder the table never reaches (it is never empty); every
/// figure zero, so the vise law refuses it by name if it ever is.
fn empty_params() -> ViseParams {
    ViseParams {
        size: String::new(),
        jaw_width: 0.0,
        jaw_height: 0.0,
        jaw_thickness: 0.0,
        jaw_body_depth: 0.0,
        max_opening: 0.0,
        length: 0.0,
        width: 0.0,
        base_height: 0.0,
        housing_length: 0.0,
        housing_height: 0.0,
        opening: 0.0,
        style: vise::ViseStyle::Standard,
    }
}

impl State {
    /// One edit of a placed fixture: one undo step.
    fn edit_fixture(&mut self, command: impl Command + 'static) {
        self.history.execute(&self.world, command);
        self.doc_version += 1;
    }

    /// "Put the part in the vise", and "Seat on the stock" of other steel (#8305): one
    /// `SeatFixture`.
    pub(crate) fn seat_fixture(&mut self, name: &str) {
        match SeatFixture::new(&self.world, name) {
            Ok(command) => {
                let (change, all) = (command.finding().change(), command.moved().to_vec());
                let setup = Some(command.finding().setup.clone()).filter(|s| !s.is_empty());
                self.edit_fixture(command);
                let moved = format!("{}{}", moved_words(&all), table_words(self, setup.as_deref(), &all));
                let done = vise_card::seated_words(self, name, setup.as_deref());
                *self.status = format!("{name} {done}: {change}{moved}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("fixture not seated: {err}")),
        }
    }

    /// The "Part hangs here" button (#8305): one `ConfirmHang`. `by_eye`: it was
    /// "I checked the seat".
    pub(crate) fn confirm_hang(&mut self, name: &str, by_eye: bool) {
        match ConfirmHang::new(&self.world, name) {
            Ok(command) => {
                let held = command.held_unseen();
                self.edit_fixture(command);
                let what = if held { "something that is not in the model holds the part; the post says it" } else if by_eye { "you checked its seat; a change of the stock, a part or a fixture asks again" } else { "the part hangs in the jaws at this height" };
                *self.status = format!("{name}: {what}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("height not confirmed: {err}")),
        }
    }

    /// Run one move of the workholding, or say why not.
    pub(super) fn run_holding(&mut self, cmd: HoldingCmd) {
        let (done, refused) = match cmd {
            HoldingCmd::Turn { setup, angles } => (self.turn_in_vise(&setup, angles), "part not turned"),
            HoldingCmd::Raise { setup, vise, above } => (self.raise_in_vise(setup.as_deref(), &vise, above), "stock not raised"),
            HoldingCmd::TurnAndPlace { setup, params, yaw_deg } => (self.turn_and_place(&setup, &params, yaw_deg), "vise not placed"),
        };
        match done {
            Ok(words) => *self.status = words,
            Err(err) => {
                let msg = format!("{refused}: {err}");
                if let Some(FixtureLibDialog::Vise(d)) = self.fixture_lib.as_mut() {
                    d.error = Some(msg.clone());
                }
                self.refuse(ErrorScope::Setup, msg);
            }
        }
    }

    fn turn_in_vise(&mut self, setup: &str, angles: [f64; 3]) -> Result<String, CommandError> {
        let turn = TurnInVise::new(&self.world, setup, angles, TurnPivot::PartCentre)?;
        let u = self.units();
        let lines: Vec<(String, String)> = turn.refitted().iter().map(|c| (c.vise.clone(), closed_words(c, u))).collect();
        let (left, all) = (turn.left().join(", "), turn.moved().to_vec());
        self.edit_fixture(turn);
        let mut words = format!("{setup}: part turned, {}", crate::egui_app::align_text(camcraft_app::setup_align::stored(&self.world, setup)));
        for (vise, line) in &lines {
            words.push_str(&format!("; {vise}: {line}"));
        }
        words.push_str(&moved_words(&all));
        words.push_str(&table_words(self, Some(setup), &all));
        if !left.is_empty() {
            words.push_str(&format!("; not moved: {left}"));
        }
        self.holding.said = Some((self.step(), lines));
        Ok(words)
    }

    /// The stock of the active setup, changed by `stock`, with each vise that
    /// CamCraft put on it (`vise_follow`): one undo step.
    pub(super) fn land_stock(&mut self, stock: SetStock, done: &str) {
        let setup = camcraft_app::setup::active(&self.world);
        let step = StockInVise::new(&self.world, setup.as_deref(), stock);
        let u = self.units();
        let (stayed, moved) = (step.stayed().to_vec(), step.moved().to_vec());
        // A stock that is set again as it was moves nothing, and says nothing.
        let went = step.closed().iter().filter(|c| moved.contains(&c.vise) || c.parallels.as_ref().is_some_and(|p| moved.contains(&p.name)));
        let lines: Vec<(String, String)> = went.map(|c| (c.vise.clone(), closed_words(c, u))).collect();
        self.edit_fixture(step);
        let mut words = done.to_owned();
        for (vise, line) in &lines {
            words.push_str(&format!("; {vise} goes with it: {line}"));
        }
        words.push_str(&moved_words(&moved));
        words.push_str(&table_words(self, setup.as_deref(), &moved));
        // The reason starts with the name of the vise.
        for (_, why) in &stayed {
            words.push_str(&format!("; the vise stays: {}", why));
        }
        self.holding.said = Some((self.step(), lines));
        *self.status = words;
    }

    fn raise_in_vise(&mut self, setup: Option<&str>, vise: &str, above: f64) -> Result<String, CommandError> {
        let raise = RaiseInVise::new(&self.world, setup, vise, above)?;
        let u = self.units();
        let len = |v: f64| format!("{} {}", camcraft_app::units::len(v, u, 3), u.suffix());
        let line = format!("the stock stands {} over the jaws, {}", len(above), vise_card::raised_words(self, &raise));
        let all = raise.moved().to_vec();
        self.edit_fixture(raise);
        let moved = format!("{}{}", moved_words(&all), table_words(self, setup, &all));
        self.holding.said = Some((self.step(), vec![(vise.to_owned(), line.clone())]));
        Ok(format!("{vise}: {line}{moved}"))
    }

    /// What the last move did to `vise`, on its row while that move is the newest
    /// step of the document: an undo or another edit takes the line away.
    pub(crate) fn holding_said(&self, vise: &str) -> Option<&str> {
        let (step, lines) = self.holding.said.as_ref()?;
        let line = lines.iter().find(|(n, _)| n == vise).filter(|_| *step == self.step())?;
        Some(line.1.as_str())
    }

    /// The document and its newest history step.
    fn step(&self) -> Step {
        (self.history.identity(), self.history.top_id())
    }

    fn turn_and_place(&mut self, setup: &str, params: &ViseParams, yaw_deg: f64) -> Result<String, CommandError> {
        let step = TurnAndPlace::new(&self.world, setup, params, yaw_deg)?;
        let u = self.units();
        let lines: Vec<(String, String)> = step.turned().iter().map(|c| (c.vise.clone(), closed_words(c, u))).collect();
        let mut words = format!("{setup}: part turned 90\u{b0}, and {} placed", step.vise());
        for (vise, line) in &lines {
            words.push_str(&format!("; {vise}: {line}"));
        }
        let all = step.moved().to_vec();
        self.edit_fixture(step);
        words.push_str(&moved_words(&all));
        words.push_str(&table_words(self, Some(setup), &all));
        self.fixture_lib = None;
        self.holding.said = Some((self.step(), lines));
        Ok(words)
    }

    /// Open the built-in vise dialog over `setup`'s Fixtures node, on the
    /// 6 in size for an inch document and 150 mm otherwise.
    pub fn open_vise_dialog(&mut self, setup: String) {
        let want = if self.units() == camcraft_app::units::Unit::Inches { "6 in" } else { "150 mm" };
        let size = vise::presets().position(|s| s.label == want).unwrap_or(0);
        self.fixture_lib = Some(FixtureLibDialog::Vise(ViseDraft::new(setup, size)));
    }

    /// `CommandKind::InsertBuiltinVise`: one `InsertVise`. Closes the
    /// dialog on success; a refusal is named in it and in the status.
    pub(super) fn insert_builtin_vise(
        &mut self,
        setup: Option<String>,
        params: &ViseParams,
        fit_stock: bool,
        pos: [f64; 3],
        yaw_deg: f64,
    ) {
        let placement = if fit_stock {
            VisePlacement::FitStockTurned(yaw_deg)
        } else {
            // #6884: the yaw goes through the app's finite-angle law; the
            // builder alone substitutes identity for a non-finite angle.
            let rot = match from_euler_degrees([0.0, 0.0, yaw_deg]) {
                Ok(rot) => rot,
                Err(err) => {
                    self.refuse(ErrorScope::Setup, format!("vise not placed: {err}"));
                    return;
                }
            };
            VisePlacement::At(Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot })
        };
        match InsertVise::new(&self.world, params, setup.as_deref(), placement) {
            Ok(command) => {
                let name = command.name().to_owned();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("placed built-in vise {name}");
                self.fixture_lib = None;
            }
            Err(err) => {
                let msg = format!("vise not placed: {err}");
                if let Some(FixtureLibDialog::Vise(d)) = self.fixture_lib.as_mut() {
                    d.error = Some(msg.clone());
                }
                self.refuse(ErrorScope::Setup, msg);
            }
        }
    }

    /// `CommandKind::SetVise`: one `SetVise` - the opening (and any edited
    /// figure) from `params`, or the opening from the setup's stock.
    pub(super) fn set_builtin_vise(&mut self, name: &str, params: ViseParams, from_stock: bool) {
        let planned = if from_stock {
            SetVise::from_stock(&self.world, name, params)
        } else {
            SetVise::new(&self.world, name, params)
        };
        match planned {
            Ok(command) => {
                let opening = command.params().map_or(0.0, |p| p.opening);
                self.edit_fixture(command);
                let u = self.units();
                *self.status = format!("{name}: jaws open {}", camcraft_app::units::len(opening, u, 3));
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("vise not changed: {err}")),
        }
    }
}
