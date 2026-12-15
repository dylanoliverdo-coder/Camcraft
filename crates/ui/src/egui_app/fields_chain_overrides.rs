//! #1864 / #1870: the per-chain side and direction override rows for DXF
//! sketch contours (split from `fields.rs` at its 400-line seam).
//! Provenance: our own egui form rows over the app's sketch chain infos;
//! no vendor material involved.

use super::*;

/// #1864: Per-chain side and direction overrides for DXF sketch contours.
pub(in crate::egui_app) fn sketch_chain_overrides_ui(
    ui: &mut Ui,
    world: &World,
    src: &SrcRef,
    overrides: &mut Vec<ChainOverride>,
) {
    sketch_chain_overrides_inner(ui, world, src, overrides, true);
}

/// #1870: the same rows where an open chain cuts on its centerline only.
pub(in crate::egui_app) fn sketch_chain_overrides_closed_ui(
    ui: &mut Ui,
    world: &World,
    src: &SrcRef,
    overrides: &mut Vec<ChainOverride>,
) {
    sketch_chain_overrides_inner(ui, world, src, overrides, false);
}

fn sketch_chain_overrides_inner(
    ui: &mut Ui,
    world: &World,
    src: &SrcRef,
    overrides: &mut Vec<ChainOverride>,
    allow_open_sides: bool,
) {
    let infos = crate::frame_cost::time("ui/properties.op.fields.sketch_chain_overrides", || {
        operation::sketch_chain_infos(world, src)
    });
    if infos.is_empty() {
        return;
    }
    group(ui, "Per-chain overrides", None, |ui| {
        if allow_open_sides {
            hint(ui, "Closed: Auto/Inside/Outside. Open: Centerline/Left/Right after Reverse.");
        } else {
            hint(ui, "Closed: Auto/Inside/Outside. Open: Centerline only with optional Reverse.");
        }
        for (i, info) in infos.iter().enumerate() {
            let existing = overrides
                .iter()
                .position(|o| o.entity == info.entity && o.chain == info.chain);
            let mut side = existing.and_then(|k| overrides[k].side);
            let mut reverse = existing.is_some_and(|k| overrides[k].reverse);
            let auto_tag = if !info.closed {
                "Centerline"
            } else {
                match info.auto_side {
                    Some(Side::Inside) => "Auto: Inside",
                    Some(Side::Outside) => "Auto: Outside",
                    _ => "Auto",
                }
            };
            ui.horizontal(|ui| {
                // #1119: the chain's line names its side combo.
                let lab = ui.label(format!("{} · {} ({auto_tag})", info.label, info.layer));
                let (mut choices, mut names) = if info.closed {
                    (vec![None, Some(ChainSide::Inside), Some(ChainSide::Outside)],
                     vec!["Auto".to_owned(), "Inside".to_owned(), "Outside".to_owned()])
                } else if allow_open_sides {
                    (vec![None, Some(ChainSide::Left), Some(ChainSide::Right)],
                     vec!["Centerline".to_owned(), "Left".to_owned(), "Right".to_owned()])
                } else {
                    (vec![None], vec!["Centerline".to_owned()])
                };
                // A bad loaded draft stays visible until the operator changes it.
                if !choices.contains(&side) {
                    choices.push(side);
                    names.push(format!("Invalid: {}", side.map(ChainSide::word).unwrap_or("unset")));
                }
                let mut idx = choices.iter().position(|value| *value == side).unwrap_or(0);
                crate::egui_app::layout::named_by(ui, lab.id, |ui| combo_owned(ui, &format!("c_ov_side_{i}"), &mut idx, &names));
                side = choices.get(idx).copied().flatten();
                ui.checkbox(&mut reverse, "Reverse");
            });
            match (existing, side, reverse) {
                (Some(k), None, false) => {
                    overrides.remove(k);
                }
                (Some(k), s, rev) => {
                    overrides[k].side = s;
                    overrides[k].reverse = rev;
                }
                (None, s, rev) => {
                    if s.is_some() || rev {
                        overrides.push(ChainOverride {
                            entity: info.entity.clone(),
                            chain: info.chain,
                            side: s,
                            reverse: rev,
                        });
                    }
                }
            }
        }
    });
}
