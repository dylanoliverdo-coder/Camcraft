//! The assembly path of each body of a STEP file (#4127): the products from
//! the root of the file's product structure down to the product whose shape
//! lists the body, each level with the name of the occurrence that places
//! it. A product used `n` times gives its bodies `n` paths, one for each
//! instance. A path names where a body belongs; it moves nothing, and the
//! solids of the read stay as they are, in millimetres.
//!
//! Read into paths: `NEXT_ASSEMBLY_USAGE_OCCURRENCE` (and a plain
//! `ASSEMBLY_COMPONENT_USAGE`) between product definitions, and the chain
//! body -> representation (-> `SHAPE_REPRESENTATION_RELATIONSHIP` without a
//! transformation) -> `SHAPE_DEFINITION_REPRESENTATION` ->
//! `PRODUCT_DEFINITION_SHAPE` -> `PRODUCT_DEFINITION` -> `PRODUCT`. A
//! `MAPPED_ITEM` whose mapped representation is no product's own shape
//! belongs to the product that lists it. A
//! `SPECIFIED_HIGHER_USAGE_OCCURRENCE` adds no level: it names an instance
//! that the occurrences below it already make.
//!
//! Not read into paths, each a named [`NoAssemblyPath`] and never a path:
//! a body that no product's shape lists; a body placed by a `MAPPED_ITEM`
//! of another product's shape (an assembly written with mapped items); a
//! file with an occurrence of a kind or a writing that the reader does not
//! take (`PROMISSORY_USAGE_OCCURRENCE`, `QUANTIFIED_ASSEMBLY_COMPONENT_USAGE`,
//! an occurrence inside a complex instance); a product structure that
//! cannot be read. A component kept in another file (an external reference)
//! has no body in this file, so it has no path here.
//! Provenance: ISO 10303-41 (product, product definition), ISO 10303-43
//! (representation, mapped item) and ISO 10303-44 (assembly usage
//! occurrences), as the public AP203/AP214/AP242 schema documentation gives
//! their attributes; read through solidcore's public API
//! (`solidcore_record::step::product`). No HSMWorks material consulted.

use std::collections::{BTreeMap, BTreeSet};

use solidcore_record::step::product::{ItemKind, OccurrenceKind, ProductStructure};
use solidcore_step::p21::Exchange;

mod read;
pub use read::read_step_assembly;

/// One level of an [`AssemblyPath`]: a product, and the occurrence that
/// places it in the level above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyLevel {
    /// The `name` of the `PRODUCT`, as the file writes it (may be empty).
    pub product: String,
    /// The `name` of the occurrence, as the file writes it. Empty for an
    /// occurrence that the file does not name, and for the root level.
    pub instance: String,
    /// The file's entity id of the occurrence (`#id`): two instances with
    /// the same name, or with none, differ by it. `None` for the root level.
    pub occurrence: Option<u64>,
}

/// Where one instance of a body stands in the file's assembly: the root
/// product first, the product whose shape lists the body last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyPath {
    /// The levels, root first. Never empty.
    pub levels: Vec<AssemblyLevel>,
}

impl AssemblyPath {
    /// Whether a level of the path has `name` as its product name or as its
    /// instance name: the body is in that subassembly.
    pub fn names(&self, name: &str) -> bool {
        self.levels.iter().any(|l| l.product == name || (l.occurrence.is_some() && l.instance == name))
    }
}

/// Why a body has no assembly path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoAssemblyPath {
    /// No product's shape lists the body (a file with no product structure,
    /// or a body outside it).
    #[error("no assembly path: no product of the file lists this body")]
    NoProduct,
    /// The body is placed by a mapped item of another product's shape.
    #[error("no assembly path: the body is placed by a mapped item of another product's shape, and mapped-item assemblies are not read into paths")]
    MappedAssembly,
    /// The file's product structure is not read; the reason says why.
    #[error("no assembly path: the file's assembly structure is not read ({0})")]
    Unread(String),
}

/// One expanded instance of a product definition.
#[derive(Debug)]
struct Node {
    level: AssemblyLevel,
    parent: Option<usize>,
}

/// A body that a representation of the file lists.
#[derive(Debug, Default)]
struct Body {
    name: String,
    /// The definitions whose shape lists it.
    definitions: BTreeSet<usize>,
    /// A mapped item of another product's shape places it.
    mapped: bool,
}

/// The assembly paths of the bodies of one STEP file.
#[derive(Debug, Default)]
pub struct StepAssembly {
    nodes: Vec<Node>,
    /// The instances of each definition (indices into `nodes`), in the
    /// order of the expansion.
    instances: BTreeMap<usize, Vec<usize>>,
    bodies: BTreeMap<u64, Body>,
    unread: Option<String>,
}

/// The occurrence kinds of ISO 10303-44. One that the structure reader did
/// not take as an occurrence leaves a parent out, so no path is proved.
const USAGE_KINDS: [&str; 6] = [
    "ASSEMBLY_COMPONENT_USAGE",
    "NEXT_ASSEMBLY_USAGE_OCCURRENCE",
    "PRODUCT_DEFINITION_USAGE",
    "PROMISSORY_USAGE_OCCURRENCE",
    "QUANTIFIED_ASSEMBLY_COMPONENT_USAGE",
    "SPECIFIED_HIGHER_USAGE_OCCURRENCE",
];

impl StepAssembly {
    /// The paths of the file `ex`, from its product structure as
    /// `solidcore_record::step::product::read` gave it.
    pub(crate) fn from_structure(ex: &Exchange, structure: &Result<ProductStructure, String>) -> Self {
        let structure = match structure {
            Ok(s) => s,
            Err(e) => return Self::unread(e.clone()),
        };
        let mut out = Self::default();
        for rep in &structure.representations {
            for item in &rep.items {
                if matches!(item.kind, ItemKind::Body(_)) {
                    out.bodies.entry(item.entity).or_default().name.clone_from(&item.name);
                }
            }
        }
        if let Some(why) = untaken_occurrence(ex, structure) {
            out.unread = Some(why);
            return out;
        }
        if let Err(why) = out.expand(structure) {
            out.unread = Some(why);
            return out;
        }
        out.list_bodies(structure);
        out
    }

    fn unread(why: String) -> Self {
        Self { unread: Some(why), ..Self::default() }
    }

    /// One node for each instance of the expanded tree that the next-level
    /// occurrences make.
    fn expand(&mut self, s: &ProductStructure) -> Result<(), String> {
        let expanded = s.instances()?;
        // The node of each instance; `None`: under a higher-usage occurrence.
        let mut node_of: Vec<Option<usize>> = Vec::with_capacity(expanded.len());
        for inst in &expanded {
            let product = s
                .definitions
                .get(inst.definition)
                .and_then(|d| s.products.get(d.product))
                .ok_or_else(|| format!("definition {} has no product", inst.definition))?;
            let (instance, occurrence, parent) = match (inst.occurrence, inst.parent) {
                (None, _) => (String::new(), None, None),
                (Some(o), parent) => {
                    let occ = s.occurrences.get(o).ok_or_else(|| format!("occurrence {o} is missing"))?;
                    let above = parent.and_then(|p| node_of.get(p).copied().flatten());
                    if occ.kind == OccurrenceKind::SpecifiedHigherUsage || above.is_none() {
                        node_of.push(None);
                        continue;
                    }
                    (occ.name.clone(), Some(occ.entity), above)
                }
            };
            node_of.push(Some(self.nodes.len()));
            self.instances.entry(inst.definition).or_default().push(self.nodes.len());
            self.nodes.push(Node { level: AssemblyLevel { product: product.name.clone(), instance, occurrence }, parent });
        }
        Ok(())
    }

    /// Says which definitions list each body, and which bodies a mapped
    /// item of another product's shape places.
    fn list_bodies(&mut self, s: &ProductStructure) {
        // Representations joined by a relationship without a transformation
        // are one shape.
        let mut joined: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for link in s.links.iter().filter(|l| l.transformation.is_none()) {
            joined.entry(link.rep_1).or_default().push(link.rep_2);
            joined.entry(link.rep_2).or_default().push(link.rep_1);
        }
        let shape = |start: &[usize]| {
            let mut seen = BTreeSet::new();
            let mut stack = start.to_vec();
            while let Some(rep) = stack.pop() {
                if seen.insert(rep) {
                    stack.extend(joined.get(&rep).into_iter().flatten().copied());
                }
            }
            seen
        };
        let shapes: Vec<BTreeSet<usize>> = s.definitions.iter().map(|d| shape(&d.shapes)).collect();
        let owned: BTreeSet<usize> = shapes.iter().flatten().copied().collect();
        // The shapes of other products that a mapped item places.
        let mut foreign: Vec<usize> = Vec::new();
        for (definition, own) in shapes.iter().enumerate() {
            let mut seen = own.clone();
            let mut stack: Vec<usize> = own.iter().copied().collect();
            while let Some(rep) = stack.pop() {
                for item in s.representations.get(rep).map_or(&[][..], |r| r.items.as_slice()) {
                    match &item.kind {
                        ItemKind::Body(_) => {
                            self.bodies.entry(item.entity).or_default().definitions.insert(definition);
                        }
                        ItemKind::Mapped { map, .. } => {
                            let Some(map) = s.maps.get(*map) else { continue };
                            if own.contains(&map.representation) {
                                continue;
                            }
                            let mapped = shape(&[map.representation]);
                            if mapped.iter().any(|r| owned.contains(r)) {
                                foreign.extend(mapped);
                            } else {
                                stack.extend(mapped.into_iter().filter(|r| seen.insert(*r)));
                            }
                        }
                        ItemKind::Other(_) => {}
                    }
                }
            }
        }
        let mut seen = BTreeSet::new();
        while let Some(rep) = foreign.pop() {
            if !seen.insert(rep) {
                continue;
            }
            for item in s.representations.get(rep).map_or(&[][..], |r| r.items.as_slice()) {
                match &item.kind {
                    ItemKind::Body(_) => self.bodies.entry(item.entity).or_default().mapped = true,
                    ItemKind::Mapped { map, .. } => {
                        foreign.extend(s.maps.get(*map).map(|m| shape(&[m.representation])).into_iter().flatten());
                    }
                    ItemKind::Other(_) => {}
                }
            }
        }
    }

    /// The bodies that the representations of the file list: the entity id
    /// of each (`#id`, the `item` of a solid or a sheet) and its own name,
    /// in id order. Empty when the product structure cannot be read.
    pub fn bodies(&self) -> impl Iterator<Item = (u64, &str)> {
        self.bodies.iter().map(|(item, b)| (*item, b.name.as_str()))
    }

    /// The assembly paths of the body `item` (the `item` of a solid or a
    /// sheet), one for each instance of a product whose shape lists it, in
    /// the order of the file's tree. `Err` says why the body has none.
    pub fn paths(&self, item: u64) -> Result<Vec<AssemblyPath>, NoAssemblyPath> {
        if let Some(why) = &self.unread {
            return Err(NoAssemblyPath::Unread(why.clone()));
        }
        let body = self.bodies.get(&item).ok_or(NoAssemblyPath::NoProduct)?;
        if body.mapped {
            return Err(NoAssemblyPath::MappedAssembly);
        }
        let mut leaves: Vec<usize> =
            body.definitions.iter().filter_map(|d| self.instances.get(d)).flatten().copied().collect();
        leaves.sort_unstable();
        if leaves.is_empty() {
            return Err(NoAssemblyPath::NoProduct);
        }
        Ok(leaves.into_iter().map(|leaf| self.path(leaf)).collect())
    }

    /// The path of the instance `leaf`, root first.
    fn path(&self, leaf: usize) -> AssemblyPath {
        let mut levels = Vec::new();
        let mut at = Some(leaf);
        while let Some(node) = at.and_then(|i| self.nodes.get(i)) {
            levels.push(node.level.clone());
            at = node.parent;
        }
        levels.reverse();
        AssemblyPath { levels }
    }
}

/// The first entity that is an assembly occurrence by its type, and that
/// the structure reader did not take as one.
fn untaken_occurrence(ex: &Exchange, s: &ProductStructure) -> Option<String> {
    let taken: BTreeSet<u64> = s.occurrences.iter().map(|o| o.entity).collect();
    ex.entities.iter().find_map(|(id, e)| {
        let kind = e.records.iter().find(|r| USAGE_KINDS.contains(&r.name.as_str()))?;
        (!taken.contains(id)).then(|| format!("#{id} is a {} that the reader does not take as an occurrence", kind.name))
    })
}
