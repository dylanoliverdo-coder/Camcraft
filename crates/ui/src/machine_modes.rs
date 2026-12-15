//! The ribbon's workspace modes and the undoable switch that mounts a mode.
//! Provenance: our own mode table over the shipped built-in library
//! (`camcraft_app::posting::MACHINES`); no vendor material consulted.

use camcraft_app::machine::Kind as MachineKind;
use camcraft_app::operation::KindInfo;
use camcraft_app::tools::ToolKind;

use crate::state::{CommandKind, State};

/// The ribbon's machine modes (the ribbon law): the workspace kind,
/// the Title-case caption it wears on the bar, and the built-in
/// library machine switching to it mounts. The names must exist in
/// `camcraft_app::posting::MACHINES` - the switch is a
/// `LoadBuiltinMachine`, never a bare field poke, so a mode change
/// rides undo exactly like the Setup pane's picker does. A mill's
/// reference is the plain VMC (the library's entry 0); the Tilt-head
/// 5-axis stays picker-only, because a mode says what the document
/// machines, not which five axes it owns. The table is explicit (one
/// reference per kind, named here); `machine_mode_tests` fails when a
/// kind with a shipped machine has no row, or a row mounts nothing.
pub(crate) const MACHINE_MODES: [(MachineKind, &str, &str); 7] = [
    (MachineKind::Mill, "Milling", "VMC 3-axis"),
    (MachineKind::Lathe, "Turning", "Lathe"),
    (MachineKind::MillTurn, "Mill-turning", "Mill-turn"),
    (MachineKind::Plasma, "Plasma cutting", "Tormach 1300PL"),
    (MachineKind::WireEdm, "Wire EDM", "Sodick ALC400G"),
    (MachineKind::SinkerEdm, "Sinker EDM", "Sinker EDM 3-axis (template)"),
    // #4081: a plain row; the 2D / 3D grouping of the switch is #4577.
    (MachineKind::Laser, "Laser cutting", "Grbl laser cutter (template)"),
];

/// A mode switch held for the user's answer (#5489): the target setup (or
/// document) has operations, so the tab asks before it mounts another
/// machine. It says which operations the new machine cannot run and whether
/// the post stops serving it. Ephemeral UI state - never on the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeSwitch {
    /// The workspace kind the tab asks for.
    pub kind: MachineKind,
    /// The tab's caption ("Wire EDM").
    pub caption: &'static str,
    /// The built-in machine the switch mounts.
    pub machine: &'static str,
    /// The setup `LoadBuiltinMachine` edits (`None` when it edits the document's).
    pub target: Option<String>,
    /// The operations whose kind the new machine does not run.
    pub unfit: Vec<String>,
    /// The post that does not serve the new machine, if any.
    pub post: Option<String>,
}

impl ModeSwitch {
    /// The question of the prompt.
    #[must_use]
    pub fn question(&self) -> String {
        let scope = self.target.as_deref().unwrap_or("the document");
        format!("Switch {scope} to {} ({})?", self.caption, self.machine)
    }

    /// What the switch leaves unfit, one line each; empty when all fits.
    #[must_use]
    pub fn findings(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match self.unfit.len() {
            0 => {}
            1 => lines.push(format!("1 operation does not fit this machine: {}", self.unfit.join(", "))),
            n => lines.push(format!("{n} operations do not fit this machine: {}", self.unfit.join(", "))),
        }
        if let Some(post) = &self.post {
            lines.push(format!("The post {post} does not serve a {} machine", self.kind.label()));
        }
        lines
    }
}

/// Switch the document's (or active setup's, `State::machine_target`)
/// workspace kind by mounting that kind's reference machine. Selecting the
/// active workspace leaves history unchanged. With operations whose machine
/// changes, the switch waits for the user's answer (`mode_prompt`, #5489);
/// without any, it switches at once. Either way the mount is one undoable
/// `LoadBuiltinMachine`.
pub(crate) fn set_machine_mode(state: &mut State, kind: MachineKind) {
    if camcraft_app::machine::kind_of(&state.world) == kind {
        return;
    }
    let Some((_, caption, name)) = MACHINE_MODES.iter().find(|(k, _, _)| *k == kind) else {
        return;
    };
    let target = state.machine_target();
    let ops = camcraft_app::setup::operation_order(&state.world);
    let mut affected = 0usize;
    let mut unfit = Vec::new();
    for (op_name, e) in &ops {
        let Some(op) = camcraft_app::model::operation_of(&state.world, e) else {
            continue;
        };
        let setup_name = op.setup.as_deref();
        let changes = match target.as_deref() {
            Some(t) => setup_name == Some(t),
            None => camcraft_app::setup_mount::own_machine(&state.world, setup_name).is_none(),
        };
        if !changes {
            continue;
        }
        affected += 1;
        // #5489 / #3406: matches `posting_family::misfit` - part-in-spindle
        // setups answer through their own door and are not flagged here.
        if !camcraft_app::part_in_spindle::active(&state.world, setup_name)
            && !op.params.kind().info().admits(kind)
        {
            unfit.push(op_name.clone());
        }
    }
    if affected == 0 {
        mount(state, caption, name);
        return;
    }
    let switch = ModeSwitch { kind, caption, machine: name, target, unfit, post: post_unfit_for(&state.world, kind) };
    *state.status = format!("machine mode: {caption}? - waiting for an answer");
    state.mode_prompt = Some(switch);
}

/// Answer the held mode switch: `true` mounts the machine, `false` keeps
/// the document as it is.
pub(crate) fn resolve_machine_mode(state: &mut State, switch: bool) {
    let Some(held) = state.mode_prompt.take() else {
        return;
    };
    if switch {
        mount(state, held.caption, held.machine);
    } else {
        *state.status = format!("cancelled - the machine stays; {} not mounted", held.machine);
    }
}

fn mount(state: &mut State, caption: &str, name: &str) {
    state.pending.push_back(CommandKind::LoadBuiltinMachine(name.to_owned()));
    *state.status = format!("machine mode: {caption}");
}

/// The active setup's post name when it does not serve a machine of
/// `kind` (the post's own law, `posting::post_serves`). A user's own post
/// file is not judged here: its dialect is not known before the post.
#[must_use]
pub(crate) fn post_unfit_for(world: &flecs_ecs::prelude::World, kind: MachineKind) -> Option<String> {
    let post = camcraft_app::posting::post_of(world);
    let name = camcraft_app::posting::post_name(&post)?;
    (!camcraft_app::posting::post_serves(name, kind)).then(|| name.to_owned())
}

/// The post that does not serve the document's own machine now, with the
/// machine kind: the status chip flags it (#5489).
#[must_use]
pub(crate) fn post_mismatch(world: &flecs_ecs::prelude::World) -> Option<(String, MachineKind)> {
    let kind = camcraft_app::machine::kind_of(world);
    post_unfit_for(world, kind).map(|p| (p, kind))
}

/// Whether `kind` belongs to at least one operation kind whose machine kind is
/// selectable in `modes` or already mounted on the document (`mounted`).
pub(crate) fn tool_kind_offered_for(
    kind: ToolKind,
    modes: &[(MachineKind, &str, &str)],
    mounted: &[MachineKind],
) -> bool {
    KindInfo::ALL.iter().any(|info| {
        info.accepts(kind)
            && (modes.iter().any(|(m, _, _)| info.admits(*m)) || mounted.iter().any(|m| info.admits(*m)))
    })
}

/// Whether `kind` should be offered in the catalog and New Tool dropdowns for
/// the current workspace (`MACHINE_MODES` or any machine mounted on `world`).
pub(crate) fn tool_kind_offered(world: &flecs_ecs::prelude::World, kind: ToolKind) -> bool {
    let mut mounted = vec![camcraft_app::machine::kind_of(world)];
    if let (_, Some(m)) = camcraft_app::machine::document_of(world) {
        mounted.push(camcraft_app::machine::kind(Some(&m)));
    }
    for s in camcraft_app::setup::names(world) {
        if let (_, Some(m)) = camcraft_app::machine::of_setup(world, Some(&s)) {
            mounted.push(camcraft_app::machine::kind(Some(&m)));
        }
    }
    tool_kind_offered_for(kind, &MACHINE_MODES, &mounted)
}
