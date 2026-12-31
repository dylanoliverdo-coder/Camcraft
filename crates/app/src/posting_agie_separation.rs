//! The separation requirement of the native Classic Cut 2S post, read before the post step (#6384).
//! The limit is `camcraft_post::agie::separation`, the one function that the export refuses with;
//! this reads the option as the post would and names the same refusal. Provenance: our own code.

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::World;

use super::{POST, is_native};
use crate::operation::{OpParams, SrcRef, WireSide};
use crate::posting;
use crate::schema::{PostRef, PostScriptOptions, SetupDef};

/// A job that the Classic Cut 2S post would refuse for its separation cut length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeparationGap {
    /// The setup of the job (`""`: the implicit setup).
    pub setup: String,
    /// The post's own refusal text.
    pub cause: String,
}

/// Whether the one active Wire Contour is a clamped open cutoff (a selected edge, left or right).
fn is_open_cut(op: &crate::schema::Operation) -> bool {
    matches!(
        (&op.params, &op.src),
        (OpParams::WireContour(w), SrcRef::Selection(_)) if matches!(w.side, WireSide::Left | WireSide::Right)
    )
}

/// One active Wire Contour operation, as far as the check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OpInput {
    open: bool,
    setup: Option<String>,
}

/// One setup, as far as the post choice and the script options resolve through it. An operation that names
/// no setup uses the first one (`setup::first`: the lowest order, then the name), and one that names a
/// setup finds it by name; so the name and the order are inputs next to the own post and options.
#[derive(Clone, Debug, PartialEq)]
struct SetupInput {
    name: String,
    order: Option<u32>,
    post: Option<PostRef>,
    options: Option<PostScriptOptions>,
}

/// Everything that [`separation_gap`] reads, as values: the active (not suppressed) Wire Contour
/// operations (open cutoff or not, setup) in the world's `each_entity` walk order, the document's post and
/// script options, and each setup's name, order, own post and own script options in the walk order. A display cache keys on
/// this value, never on the edit revision alone. The post's own default is a constant of the built-in
/// script, so it is no input.
///
/// A program that spreads its Wire Contours over several setups is refused by the post itself ("the works
/// of a group must use the same setup"); the check names the setup of the first active operation in the
/// walk order (not `setup::operation_order`) only.
///
/// [`SeparationInputs::same_as`] compares by reference and builds nothing, so a display can ask it on each
/// frame; [`separation_inputs`] clones the values and runs only when the inputs changed.
#[derive(Clone, Debug, PartialEq)]
pub struct SeparationInputs {
    ops: Vec<OpInput>,
    doc_post: PostRef,
    doc_options: PostScriptOptions,
    setups: Vec<SetupInput>,
}

impl SeparationInputs {
    /// Whether the world still holds these inputs. No allocation, no clone: a walk over the operations
    /// and over the setups, comparing in place.
    #[must_use]
    pub fn same_as(&self, world: &World) -> bool {
        let post = world.try_get::<&PostRef>(|p| *p == self.doc_post).unwrap_or_else(|| self.doc_post == PostRef::default());
        let options = world
            .try_get::<&PostScriptOptions>(|o| *o == self.doc_options)
            .unwrap_or_else(|| self.doc_options == PostScriptOptions::default());
        if !(post && options) {
            return false;
        }
        let (mut at, mut same) = (0usize, true);
        walk_active(world, |open, setup| {
            same &= self.ops.get(at).is_some_and(|o| o.open == open && o.setup.as_deref() == setup);
            at += 1;
        });
        if !(same && at == self.ops.len()) {
            return false;
        }
        let (mut at, mut same) = (0usize, true);
        world.each_entity::<(&crate::schema::Name, &SetupDef)>(|_, (name, def)| {
            same &= self
                .setups
                .get(at)
                .is_some_and(|s| s.name == name.0 && s.order == def.order && s.post == def.post && s.options == def.post_properties);
            at += 1;
        });
        same && at == self.setups.len()
    }
}

/// Call `f` (open cutoff, setup) for each active Wire Contour operation, without a Vec or a clone.
fn walk_active(world: &World, mut f: impl FnMut(bool, Option<&str>)) {
    world.each_entity::<&crate::schema::Operation>(|_, op| {
        if !op.suppressed && matches!(op.params, OpParams::WireContour(_)) {
            f(is_open_cut(op), op.setup.as_deref());
        }
    });
}

/// Read the inputs of the check (owned). Run it when [`SeparationInputs::same_as`] says no.
#[must_use]
pub fn separation_inputs(world: &World) -> SeparationInputs {
    let mut ops = Vec::new();
    walk_active(world, |open, setup| ops.push(OpInput { open, setup: setup.map(str::to_owned) }));
    let mut setups = Vec::new();
    world.each_entity::<(&crate::schema::Name, &SetupDef)>(|_, (name, def)| {
        setups.push(SetupInput { name: name.0.clone(), order: def.order, post: def.post.clone(), options: def.post_properties.clone() });
    });
    SeparationInputs {
        ops,
        doc_post: world.try_get::<&PostRef>(|p| p.clone()).unwrap_or_default(),
        doc_options: world.try_get::<&PostScriptOptions>(|o| o.clone()).unwrap_or_default(),
        setups,
    }
}

/// The refusal that the Classic Cut 2S post would give for the separation of the active Wire Contour
/// operations, when that post is chosen for their setup. `None`: another post, no such job, an option
/// that is not readable here (the post step names it), or a separation that the job accepts.
#[must_use]
pub fn separation_gap(world: &World) -> Option<SeparationGap> {
    separation_gap_of(world, &separation_inputs(world))
}

/// [`separation_gap`] for inputs that were read already.
#[must_use]
pub fn separation_gap_of(world: &World, inputs: &SeparationInputs) -> Option<SeparationGap> {
    let first = inputs.ops.first()?;
    let setup = first.setup.as_deref();
    let post = posting::post_of_setup(world, setup);
    if !is_native(&post) {
        return None;
    }
    let options = posting::program_options_for_script(world, posting::builtin_post_text(POST).ok()?, Some(&post), setup, None).ok()?;
    let have = options.get("separationLengthMm")?.as_f64()?;
    // A lone open cutoff needs zero; everything else (a punch, a die, a group) is closed.
    let open = matches!(inputs.ops.as_slice(), [op] if op.open);
    let cause = camcraft_post::agie::separation::check(open, have).err()?;
    Some(SeparationGap { setup: setup.unwrap_or_default().to_owned(), cause })
}
