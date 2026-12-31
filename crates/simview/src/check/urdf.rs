//! The URDF machine model of `camcraft-sim check` (#3641): the
//! `kinematics.default.urdf` block of the machine file (#3638) mapped into
//! the loader input of `camcraft_sim::machine_model::urdf` (#3640), the
//! loaded model, and the side of the machine that each link is on.
//! Without the block there is no URDF model and the generated model of
//! #2584 is used, unchanged.
//! Provenance: the joint-map contract of research #2593 and the public
//! URDF XML specification (a link tree; `tool_link` and `table_link`).

use std::path::{Path, PathBuf};

use camcraft_post::machine::{MachineTree, PartKind, UrdfSpec};
use camcraft_sim::machine_model::urdf::{self, AxisKind, UrdfAxis, UrdfLoadSpec, UrdfRootFrame, UrdfSource};
use camcraft_sim::machine_model::MachineModel;

/// A machine file's URDF model and the axis letters that pose it.
#[derive(Clone, Debug)]
pub struct UrdfModel {
    /// The `urdf.file` of the block, as the machine file states it.
    pub file: String,
    pub model: MachineModel,
    /// Each driven axis letter, in the order of the joint map.
    pub letters: Vec<String>,
    /// Whether the block states `tool_link`.
    pub tool_link: bool,
}

/// The program axis (0 = X, 1 = Y, 2 = Z) of a letter; `None` for a
/// rotary or other letter, which this 3-axis check poses at zero.
#[must_use]
pub fn program_axis(letter: &str) -> Option<usize> {
    ["X", "Y", "Z"].iter().position(|l| l.eq_ignore_ascii_case(letter))
}

/// The loader input of `u`. `mch` is the path of the machine file: the
/// URDF file is read from its folder, and each mesh from the folder of
/// the URDF file.
fn spec(mch: &str, tree: &MachineTree, u: &UrdfSpec) -> UrdfLoadSpec {
    let dir = Path::new(mch).parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let file = dir.join(&u.file);
    let base_dir = file.parent().map_or_else(|| dir.clone(), Path::to_path_buf);
    let name = file.file_name().map_or_else(|| PathBuf::from(&u.file), PathBuf::from);
    let mut axes = Vec::new();
    for p in &tree.parts {
        let kind = match p.kind {
            PartKind::Linear => AxisKind::Linear,
            PartKind::Rotary => AxisKind::Rotary,
            PartKind::Table | PartKind::Head => continue,
        };
        let letter = p.name.to_uppercase();
        let map = u.joints.iter().find(|j| j.axis == letter);
        axes.push(UrdfAxis {
            letter,
            kind,
            joint: map.map(|j| j.joint.clone()),
            sign: map.map_or(1.0, |j| j.sign),
            zero: map.map_or(0.0, |j| j.zero),
            travel: p.travel,
        });
    }
    UrdfLoadSpec {
        base_dir,
        source: UrdfSource::File(name),
        axes,
        root_frame: u.root_frame.map(|r| UrdfRootFrame { offset: r.offset, rpy: r.rpy }),
        tool_link: u.tool_link.clone(),
        table_link: u.table_link.clone(),
    }
}

/// The URDF model of the machine file at `mch`, or `None` when its tree
/// states no `urdf` block. A missing, unreadable or invalid URDF file or
/// mesh refuses with the loader's named message: there is no fallback
/// to a generated model.
pub fn load(mch: &str, tree: &MachineTree) -> Result<Option<UrdfModel>, String> {
    let Some(u) = &tree.urdf else { return Ok(None) };
    let model = urdf::load(&spec(mch, tree, u))?;
    let letters = u.joints.iter().map(|j| j.axis.clone()).collect();
    Ok(Some(UrdfModel { file: u.file.clone(), model, letters, tool_link: u.tool_link.is_some() }))
}

/// For each part of `model`: whether it is on the spindle side. That is
/// the branch of the link tree that carries the tool link, cut where it
/// leaves the chain of the table link (the root when no table link is
/// stated). The other links (the bed, the frame, the table and what
/// carries it) are on the work side. `None` when the model states no
/// tool link, or when the tool link carries the table link.
#[must_use]
pub fn head_side(model: &MachineModel) -> Option<Vec<bool>> {
    let n = model.part_ids().count();
    let chain = |mut at: usize| {
        let mut out = vec![at];
        while let Some(p) = model.part_parent(at).filter(|_| out.len() <= n) {
            out.push(p);
            at = p;
        }
        out.reverse();
        out
    };
    let tool = chain(model.tool_part()?);
    let table = model.table_part().map_or_else(|| tool.iter().take(1).copied().collect(), chain);
    let common = tool.iter().zip(&table).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let branch = *tool.get(common)?;
    let mut head = vec![false; n];
    // A parent is ahead of its child, so one pass in part order marks
    // each link under the branch.
    for i in 0..n {
        let under = model.part_parent(i).is_some_and(|p| p < i && head.get(p).copied().unwrap_or(false));
        if let Some(h) = head.get_mut(i) {
            *h = i == branch || under;
        }
    }
    Some(head)
}
