//! Transient New setup fields and Finish dispatch for our setup guide (#4568).

use camcraft_app::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::library::MachineSource;
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup, setup_mount};

use super::{SetupPage, State, StockUi, UiTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    Machine,
    Stock,
    Origin,
    Review,
}

impl Step {
    pub(crate) const ALL: [Self; 4] = [Self::Machine, Self::Stock, Self::Origin, Self::Review];

    /// The pages the guide shows: Stock and Work origin drop out when
    /// "Set stock and WCS now" is off (#5393).
    pub(crate) fn pages(set_stock_wcs: bool) -> &'static [Self] {
        if set_stock_wcs {
            &Self::ALL
        } else {
            &[Self::Machine, Self::Review]
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Machine => "Machine",
            Self::Stock => "Stock",
            Self::Origin => "Work origin",
            Self::Review => "Review",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct GuidedSetup {
    pub(crate) step: Step,
    pub(crate) focus_step: bool,
    pub(crate) first: bool,
    pub(crate) name: Option<String>,
    pub(crate) machine_names: Vec<String>,
    pub(crate) machine_index: usize,
    pub(crate) document_machine: String,
    machine_sources: Vec<MachineSource>,
    /// Post choices of the machine page: 0 follows the document, the rest are registry posts that serve the machine (#5393).
    pub(crate) post_names: Vec<String>,
    pub(crate) post_index: usize,
    post_for: Option<usize>,
    pub(crate) set_stock_wcs: bool,
    pub(crate) set_block: bool,
    pub(crate) block_size: [f64; 3],
    pub(crate) block_position: Point3,
    pub(crate) set_origin: bool,
    pub(crate) origin: Point3,
    pub(crate) confirm: bool,
    pub(crate) affects_operations: bool,
    pub(crate) finish_error: Option<String>,
    scope_revision: Option<u64>,
    checked: Option<(Check, Result<String, String>)>,
    #[cfg(test)]
    pub(crate) validation_checks: usize,
}

const FOLLOW_POST: &str = "Follow the document";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Check {
    post: usize,
    set_stock_wcs: bool,
    revision: u64,
    step: Step,
    machine: usize,
    block: Option<([u64; 3], [u64; 3])>,
    origin: Option<[u64; 3]>,
    confirm: bool,
}

fn point_bits(p: Point3) -> [u64; 3] {
    [p.x, p.y, p.z].map(f64::to_bits)
}

impl GuidedSetup {
    pub(crate) fn new(state: &State, machines: Vec<(String, MachineSource)>) -> Self {
        let first = setup::first(&state.world).is_none();
        let defaults = StockUi::default();
        let mut block_size = [defaults.dx, defaults.dy, defaults.dz];
        let mut block_position = Point3::ZERO;
        let mut origin = Point3::ZERO;
        if first {
            if let Some(entity) = setup::stock_entity(&state.world, None)
                && let Some(StockShape::Box { dx, dy, dz }) =
                    model::stock_def_of(&state.world, &entity)
            {
                block_size = [dx, dy, dz];
                block_position = model::location_of(&state.world, &entity).unwrap_or(Point3::ZERO);
            }
            if let Some(entity) = setup::wcs_entity(&state.world, None) {
                origin = model::location_of(&state.world, &entity).unwrap_or(Point3::ZERO);
            }
        }
        let (names, machine_sources): (Vec<_>, Vec<_>) = machines.into_iter().unzip();
        let mut machine_names = vec!["Follow the document".to_owned()];
        machine_names.extend(names);
        Self {
            step: Step::Machine,
            focus_step: true,
            first,
            name: setup::next_setup_name(&state.world),
            machine_names,
            machine_index: 0,
            document_machine: String::new(),
            machine_sources,
            post_names: vec![FOLLOW_POST.to_owned()],
            post_index: 0,
            post_for: None,
            set_stock_wcs: true,
            set_block: false,
            block_size,
            block_position,
            set_origin: false,
            origin,
            confirm: false,
            affects_operations: false,
            finish_error: None,
            scope_revision: None,
            checked: None,
            #[cfg(test)]
            validation_checks: 0,
        }
    }

    pub(crate) fn go_to(&mut self, step: Step) {
        self.step = step;
        self.focus_step = true;
        self.confirm = false;
        self.finish_error = None;
    }

    pub(crate) fn refresh_scope(&mut self, state: &State) {
        if self.scope_revision == Some(state.doc_version) {
            return;
        }
        self.scope_revision = Some(state.doc_version);
        self.confirm = false;
        self.document_machine =
            setup_mount::machine_label(&setup_mount::document_machine(&state.world));
        self.affects_operations = self.first
            && setup::operation_order(&state.world)
                .into_iter()
                .any(|(_, entity)| {
                    model::operation_of(&state.world, &entity).is_some_and(|op| op.setup.is_none())
                });
    }

    pub(crate) fn needs_confirmation(&self) -> bool {
        self.affects_operations
            && (self.machine_index != 0
                || self.post_index != 0
                || self.block_set()
                || self.origin_set())
    }

    /// The stock block counts only while the Stock and Work origin pages are on.
    pub(crate) fn block_set(&self) -> bool {
        self.set_stock_wcs && self.set_block
    }

    pub(crate) fn origin_set(&self) -> bool {
        self.set_stock_wcs && self.set_origin
    }

    /// The pages of this guide, in order.
    pub(crate) fn pages(&self) -> &'static [Step] {
        Step::pages(self.set_stock_wcs)
    }

    /// Offer the posts that serve the picked machine, and pick the machine's own post as the default (#5393).
    /// Reads the machine file only when the machine choice changes.
    pub(crate) fn sync_post(&mut self, state: &State) {
        if self.post_for == Some(self.machine_index) {
            return;
        }
        self.post_for = Some(self.machine_index);
        let machine = match self
            .machine_index
            .checked_sub(1)
            .and_then(|i| self.machine_sources.get(i))
        {
            Some(source) => {
                camcraft_app::machine::library::read_for_assign(source).ok().map(|(_, m)| m)
            }
            None => setup_mount::document_machine(&state.world).1,
        };
        let kind = camcraft_app::machine::kind(machine.as_ref());
        let named = machine
            .and_then(|m| m.post)
            .map(|n| posting::aliases::current_name(&n).to_owned());
        let document = setup_mount::document_post(&state.world);
        self.post_names = vec![FOLLOW_POST.to_owned()];
        self.post_names.extend(
            posting::BUILTINS
                .iter()
                .filter(|(n, _)| posting::post_serves(n, kind))
                .map(|(n, _)| (*n).to_owned()),
        );
        self.post_index = named
            .filter(|n| posting::post_name(&document) != Some(n.as_str()))
            .and_then(|n| self.post_names.iter().position(|p| *p == n))
            .unwrap_or(0);
    }

    fn draft(&self) -> SetupGuideDraft {
        SetupGuideDraft {
            name: self.name.clone(),
            machine: self
                .machine_index
                .checked_sub(1)
                .and_then(|i| self.machine_sources.get(i))
                .cloned(),
            post: self
                .post_index
                .checked_sub(1)
                .and_then(|_| self.post_names.get(self.post_index))
                .map(|n| PostRef::Named(n.clone())),
            block: (self.step >= Step::Stock && self.block_set()).then(|| SetupGuideBlock {
                size: self.block_size,
                location: Location {
                    pos: self.block_position,
                    ..Default::default()
                },
            }),
            origin: (self.step >= Step::Origin && self.origin_set()).then_some(self.origin),
            // Earlier steps validate inputs only. Review requires the real acknowledgement.
            confirm_unassigned_operations: self.step != Step::Review || self.confirm,
        }
    }

    fn check(&self, state: &State) -> Check {
        Check {
            revision: state.doc_version,
            step: self.step,
            machine: self.machine_index,
            post: self.post_index,
            set_stock_wcs: self.set_stock_wcs,
            block: self.set_block.then(|| {
                (
                    self.block_size.map(f64::to_bits),
                    point_bits(self.block_position),
                )
            }),
            origin: self.set_origin.then(|| point_bits(self.origin)),
            confirm: self.confirm,
        }
    }

    pub(crate) fn validation(&mut self, state: &State) -> Result<&str, &str> {
        let check = self.check(state);
        if self
            .checked
            .as_ref()
            .is_none_or(|(previous, _)| *previous != check)
        {
            let _span = crate::frame_cost::span("ui/guided_setup/validate");
            #[cfg(test)]
            {
                self.validation_checks += 1;
            }
            let result = if self.first != setup::first(&state.world).is_none() {
                Err("The first setup changed. Cancel and reopen the guide to check its stock and work origin.".into())
            } else {
                self.draft()
                    .validate(&state.world)
                    .map_err(|err| err.to_string())
            };
            self.checked = Some((check, result));
        }
        match self.checked.as_ref() {
            Some((_, result)) => result.as_deref().map_err(String::as_str),
            None => Err("Review the current draft before finishing."),
        }
    }
}

impl State {
    pub(super) fn finish_guided_setup(&mut self) {
        let Some(mut guide) = self.setups_ui.guide.take() else {
            return;
        };
        if guide.step != Step::Review {
            self.setups_ui.guide = Some(guide);
            return;
        }
        let check = guide.check(self);
        if !guide
            .checked
            .as_ref()
            .is_some_and(|(checked, result)| *checked == check && result.is_ok())
        {
            guide.finish_error = Some("Review the current draft before finishing.".into());
            self.setups_ui.guide = Some(guide);
            return;
        }
        match guide.draft().finish(&self.world, &mut self.history) {
            Ok(name) => {
                self.doc_version += 1;
                *self.status = format!("setup {name} created and active");
                self.clear_reason("Guided setup");
                crate::actions::target(self, UiTarget::SetupNode(name, SetupPage::Settings));
            }
            Err(error) => {
                self.fail("Guided setup", "Setup not created", error.to_string());
                guide.finish_error = Some(crate::status_reasons::word_line("Setup not created"));
                guide.checked = None;
                self.setups_ui.guide = Some(guide);
            }
        }
    }
}

#[cfg(test)]
#[path = "state_guided_setup_tests.rs"]
mod reasons_tests;
