//! Saved cut recipes (#3073): an operation's settings - its kind and
//! every parameter (depths, stepdown, stepover, feeds, tabs, leads,
//! ramps), its tool by name and the workpiece material it was cut in -
//! stored under a name, so a repeat job applies them to new geometry in
//! one step (`commands::ApplyCutRecipe`). The geometry is not part of a
//! recipe: the caller names the new source when it applies one.
//!
//! The library is one `recipes.camrecipes` file. It uses version 1 unless
//! any recipe has a nonzero floor allowance (version 2) or a spindle speed
//! override (version 3, #7206), so an older reader refuses the file rather
//! than drop the value. An invalid entry causes the reader to refuse the whole file
//! by entry name. Save -> load -> save is byte-stable. Parameters are
//! written in the same form as in a `.camproj` (`project::ParamsDto`).
//!
//! Provenance: our own format and domain model; no vendor recipe,
//! template or wording was consulted (#3066 clean-room boundary).

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use crate::open_feeds::OpenFeeds;
use crate::model;
use crate::operation::OpParams;
use crate::project;
use crate::tools::WorkMaterial;

mod store;

pub use store::{ENV_VAR, LIBRARY_FILE, LibraryError, add, find, library_path, load, remove, rename, user_dir, user_dir_for};

/// The envelope's `format` tag.
pub const FORMAT: &str = "camcraft-recipes";
/// The original envelope version, also written for all-zero libraries.
pub const VERSION: u64 = 1;
const FLOOR_STOCK_VERSION: u64 = 2;
/// #7206: some recipe keeps the operation's spindle speed override.
const SPINDLE_RPM_VERSION: u64 = 3;
/// A recipe of another kind than a Face says that nobody gave its feeds. A build that reads the mark
/// on a Face only would run the stored numbers.
const OPEN_FEEDS_VERSION: u64 = 4;

/// One saved recipe.
#[derive(Clone, Debug, PartialEq)]
pub struct CutRecipe {
    /// The user's handle for the recipe; unique in a library.
    pub name: String,
    /// The document tool the recipe cuts with, by name (empty for a kind
    /// that mounts no tool).
    pub tool: String,
    /// The workpiece material word (`WorkMaterial::word`) in force when
    /// it was saved; `None` = no material was stated.
    pub material: Option<String>,
    /// The operation kind and all its parameters.
    pub params: OpParams,
    /// The operation's spindle speed override in rpm (#7206); `None` = the
    /// tool's speed. Kept so the saved feed meets the saved speed.
    pub spindle_rpm: Option<f64>,
    /// The feeds of `params` that nobody gave (`open_feeds`): they run at most what the
    /// tool gives where the recipe is used. An older build ignores the key.
    pub open_feeds: OpenFeeds,
}

impl CutRecipe {
    /// The recipe of operation `operation` (its key) under `name`.
    /// Refused by name: an empty name, or no such operation.
    pub fn capture(world: &World, operation: &str, name: &str) -> Result<Self, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a cut recipe needs a name".into());
        }
        let (op, open_feeds) = model::find_by_name(world, operation)
            .and_then(|e| Some((model::stored_operation_of(world, &e)?, crate::open_feeds::of(world, &e))))
            .ok_or_else(|| format!("no operation named '{operation}'"))?;
        let material = crate::stock_material::in_force(world, op.setup.as_deref()).map(|m| m.word().to_owned());
        Ok(Self { name: name.to_owned(), tool: op.tool, material, params: op.params, spindle_rpm: op.spindle_rpm, open_feeds })
    }

    /// The recipe's material as the table knows it. A word the table no
    /// longer has is refused with the recipe's name and the word.
    pub fn material(&self) -> Result<Option<WorkMaterial>, String> {
        match &self.material {
            None => Ok(None),
            Some(w) => WorkMaterial::from_word(w)
                .map(Some)
                .ok_or_else(|| format!("cut recipe '{}': its material '{w}' is not a known workpiece material", self.name)),
        }
    }
}

/// The entry and the envelope version it needs.
fn entry_to_json(r: &CutRecipe) -> Result<(Value, u64), String> {
    let dto = project::ParamsDto::from_params(&r.params);
    let mut version = if dto.has_nonzero_floor_stock() { FLOOR_STOCK_VERSION } else { VERSION };
    let params = serde_json::to_value(dto).unwrap_or(Value::Null);
    if params.is_null() {
        return Err(format!("cut recipe '{}': its parameters cannot be written", r.name));
    }
    let mut entry = json!({ "name": r.name, "tool": r.tool, "material": r.material, "params": params });
    if let Some(obj) = entry.as_object_mut().filter(|_| r.open_feeds.any()) {
        obj.insert("open_feeds".into(), json!(r.open_feeds));
    }
    // #7206: no key when the op has no override, so such libraries stay byte-stable.
    if let Some(rpm) = r.spindle_rpm {
        let rpm = valid_rpm(&r.name, &json!(rpm))?;
        if let Some(obj) = entry.as_object_mut() {
            obj.insert("spindle_rpm".into(), json!(rpm));
        }
        version = SPINDLE_RPM_VERSION;
    }
    if marks_another_kind(r) {
        version = OPEN_FEEDS_VERSION;
    }
    Ok((entry, version))
}

/// Does the recipe of another kind than a Face say that nobody gave its feeds?
fn marks_another_kind(r: &CutRecipe) -> bool {
    r.open_feeds.any() && !matches!(r.params, OpParams::Face { .. })
}

/// A stored spindle speed: a finite number over 0, else refused by name.
fn valid_rpm(name: &str, v: &Value) -> Result<f64, String> {
    v.as_f64()
        .filter(|rpm| rpm.is_finite() && *rpm > 0.0)
        .ok_or_else(|| format!("cut recipe '{name}': spindle_rpm {v} is not a spindle speed over 0 rpm"))
}

fn entry_from_json(v: &Value, index: usize) -> Result<CutRecipe, String> {
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or_else(|| format!("cut recipe {index} has no name"))?
        .to_owned();
    let tool = match v.get("tool") {
        Some(Value::String(t)) => t.clone(),
        _ => return Err(format!("cut recipe '{name}' has no tool")),
    };
    let material = match v.get("material") {
        None | Some(Value::Null) => None,
        Some(Value::String(m)) => Some(m.clone()),
        Some(_) => return Err(format!("cut recipe '{name}': material is not a word")),
    };
    let params = v.get("params").ok_or_else(|| format!("cut recipe '{name}' has no params"))?;
    let params = project::params_from_stored_json(params).map_err(|e| format!("cut recipe '{name}': {e}"))?;
    let spindle_rpm = match v.get("spindle_rpm") {
        None | Some(Value::Null) => None,
        Some(rpm) => Some(valid_rpm(&name, rpm)?),
    };
    let open_feeds = match v.get("open_feeds") {
        None | Some(Value::Null) => OpenFeeds::default(),
        Some(open) => serde_json::from_value(open.clone()).map_err(|e| format!("cut recipe '{name}': open_feeds: {e}"))?,
    };
    Ok(CutRecipe { name, tool, material, params, spindle_rpm, open_feeds })
}

/// The library text for `recipes`. Two recipes with one name are refused.
pub fn to_text(recipes: &[CutRecipe]) -> Result<String, String> {
    let mut entries = Vec::with_capacity(recipes.len());
    let mut version = VERSION;
    for (i, r) in recipes.iter().enumerate() {
        if recipes[..i].iter().any(|o| o.name == r.name) {
            return Err(format!("cut recipe '{}' is saved twice", r.name));
        }
        let (entry, needs) = entry_to_json(r)?;
        version = version.max(needs);
        entries.push(entry);
    }
    let doc = json!({ "format": FORMAT, "version": version, "recipes": entries });
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

/// Read a library text. A wrong envelope, a malformed entry or a name
/// used twice refuses the whole file, by entry name.
pub fn parse(text: &str) -> Result<Vec<CutRecipe>, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("not a cut recipe library: {e}"))?;
    if doc.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(format!("not a cut recipe library (format is not '{FORMAT}')"));
    }
    let version = doc.get("version").and_then(Value::as_u64);
    match version {
        Some(VERSION | FLOOR_STOCK_VERSION | SPINDLE_RPM_VERSION | OPEN_FEEDS_VERSION) => {}
        other => {
            return Err(format!(
                "cut recipe library version {other:?} is not {VERSION}, {FLOOR_STOCK_VERSION}, {SPINDLE_RPM_VERSION} or {OPEN_FEEDS_VERSION}"
            ));
        }
    }
    let list = doc.get("recipes").and_then(Value::as_array).ok_or("cut recipe library has no recipes list")?;
    let mut out: Vec<CutRecipe> = Vec::with_capacity(list.len());
    for (i, v) in list.iter().enumerate() {
        let mut r = entry_from_json(v, i)?;
        // Put there by hand: the numbers run as in each build that knows this version.
        if marks_another_kind(&r) && version != Some(OPEN_FEEDS_VERSION) {
            tracing::warn!("cut recipe '{}': the library says that nobody gave its feeds, and its version does not know that for this kind; it runs the feeds in the file", r.name);
            r.open_feeds = OpenFeeds::default();
        }
        if out.iter().any(|o| o.name == r.name) {
            return Err(format!("cut recipe '{}' is in the library twice", r.name));
        }
        out.push(r);
    }
    Ok(out)
}
