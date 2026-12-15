//! Saved panel setups (#2339) on the panel engine (#5229): the whole
//! arrangement as one JSON value - the engine's own versioned, bounded
//! `LayoutEnvelope` (which panels are open, in which card, column or
//! float, at which size, which tab is active and which card is folded)
//! under our own mark. A folded side card is saved open-but-collapsed at
//! its open width, so a load unfolds it to the width it had (#4483).
//!
//! A setup that an older build saved (egui_dock's form) loads through the
//! one-way converter (`convert`); the saved file itself is never rewritten
//! by a load - it stays readable by the older build. A setup that neither
//! reads nor converts is refused by name on the status line and the
//! default layout stands; so is one that names a panel this build lacks.
//! Provenance: our own code, specced from the panel-layout crate's public
//! persistence API; no HSMWorks material involved.

use serde_json::Value;
use solidcraft_panel_layout::{Layout, LayoutEnvelope, decode, encode};

use crate::state::{PanelSetupAsk, State};

use super::engine::{self, Engine};
use super::{convert, fold, places, Workspace};

/// The key that marks a setup in this build's form, with its version.
pub(super) const LAYOUT_MARK: &str = "camcraft_layout";
const LAYOUT_VERSION: u64 = 2;
const ENVELOPE: &str = "envelope";

/// The arrangement as the file keeps it, folded cards included.
pub(super) fn encode_setup(ws: &Workspace) -> Result<Value, String> {
    let layout = ws.layout().ok_or("no panel engine")?;
    let layout = fold::saved_copy(layout, &ws.folds)?;
    let registry = engine::registry().map_err(|e| engine::err(&e))?;
    let bytes = encode(&LayoutEnvelope::new(layout), &registry).map_err(|e| format!("the panel arrangement is not writable ({})", engine::err(&e)))?;
    let envelope: Value = serde_json::from_slice(&bytes).map_err(|e| format!("the panel arrangement is not writable ({e})"))?;
    let mut map = serde_json::Map::new();
    map.insert(LAYOUT_MARK.to_owned(), Value::from(LAYOUT_VERSION));
    map.insert(ENVELOPE.to_owned(), envelope);
    Ok(Value::Object(map))
}

/// Read a saved arrangement back: this build's form, or an older build's
/// through the converter. A shape neither knows is refused by name.
pub(super) fn decode_setup(value: &Value) -> Result<Layout, String> {
    match value.get(LAYOUT_MARK) {
        Some(v) if v.as_u64() == Some(LAYOUT_VERSION) => {
            let envelope = value.get(ENVELOPE).ok_or("a panel arrangement without its layout")?;
            let bytes = serde_json::to_vec(envelope).map_err(|e| format!("not a panel arrangement ({e})"))?;
            let registry = engine::registry().map_err(|e| engine::err(&e))?;
            let fallback = places::default_layout()?;
            let outcome = decode(&bytes, &registry, &fallback).map_err(|e| format!("not a panel arrangement ({})", engine::err(&e)))?;
            if let Some(notice) = outcome.notice {
                return Err(format!("not a panel arrangement ({})", engine::err(&notice)));
            }
            known_panels(&outcome.envelope)?;
            let layout = outcome.envelope.layout;
            // The engine validates the whole placement once more.
            Engine::new(layout.clone())?;
            Ok(layout)
        }
        Some(v) => Err(format!("a panel arrangement of another build (version {v})")),
        None if value.get("surfaces").is_some() => convert::convert(value),
        None => Err(String::from("not a panel arrangement")),
    }
}

/// Refuse by name a setup that names a panel this build does not have: a
/// kind the engine set aside (it would drop the card without a word), or
/// an instance id that is not the one of its kind (its card would show no
/// page). Pre-review of #5484, should-fix 1.
fn known_panels(envelope: &LayoutEnvelope) -> Result<(), String> {
    if let Some(q) = envelope.quarantine.first() {
        return Err(format!("unknown panel '{}' (instance '{}')", q.kind.0, q.instance.0));
    }
    match envelope.layout.instances.iter().find(|p| !engine::is_known(&p.id.0, &p.kind.0)) {
        Some(p) => Err(format!("unknown panel instance '{}' of '{}'", p.id.0, p.kind.0)),
        None => Ok(()),
    }
}

/// The layout the window starts with: the last setup the user saved or
/// loaded, when auto-load is on and it reads back; otherwise the default,
/// with the refusal on the status line.
pub(super) fn start_layout(state: &mut State) -> Option<Layout> {
    if !state.panel_setups.auto_load {
        return None;
    }
    let name = state.panel_setups.last.clone()?;
    let saved = state.panel_setups.find(&name).map(|s| s.dock.clone())?;
    match decode_setup(&saved) {
        Ok(layout) => Some(layout),
        Err(why) => {
            let line = format!("panel setup '{name}' not restored: {why} - the default layout is in use");
            diag_warn!("{line}");
            *state.status = line;
            None
        }
    }
}

/// Carry out one ask from the Panel setups window (#2339). The layout
/// belongs to the shell, so the window only files the ask and this reads
/// it, writes it, or swaps it. A load that fails puts the default layout
/// back and says why - the saved file stays untouched.
pub(super) fn apply_ask(state: &mut State, ws: &mut Workspace, ask: PanelSetupAsk) {
    match ask {
        PanelSetupAsk::Save(raw) => {
            *state.status = match camcraft_app::prefs::setup_name(&raw) {
                Err(why) => format!("panel setup not saved: {why}"),
                Ok(name) => match encode_setup(ws) {
                    Err(why) => format!("panel setup not saved: {why}"),
                    Ok(json) => match state.save_panel_setup(name, json) {
                        Ok(()) => format!("panel setup '{name}' saved"),
                        Err(why) => format!("panel setup not saved: {why}"),
                    },
                },
            };
        }
        PanelSetupAsk::Load(name) => {
            let saved = state.panel_setups.find(&name).map(|s| s.dock.clone());
            *state.status = match saved {
                Some(json) => match decode_setup(&json).and_then(|layout| ws.replace(layout)) {
                    Ok(()) => {
                        state.remember_setup(&name);
                        format!("panel setup '{name}' loaded")
                    }
                    Err(why) => {
                        ws.reset();
                        format!("panel setup '{name}' not loaded: {why} - the default layout is in use")
                    }
                },
                None => {
                    ws.reset();
                    format!("panel setup '{name}' is not saved - the default layout is in use")
                }
            };
        }
        PanelSetupAsk::Delete(name) => {
            *state.status = if state.delete_panel_setup(&name) {
                format!("panel setup '{name}' deleted")
            } else {
                format!("panel setup '{name}' is not saved")
            };
        }
    }
}

#[cfg(test)]
#[path = "setups_tests.rs"]
mod tests;
