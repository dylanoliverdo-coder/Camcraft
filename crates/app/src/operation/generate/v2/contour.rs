//! 2D Contour under the V2 path planner (#7774): the job's inputs for
//! `machining2d::contour_v2`, built from the operation's parameters and the
//! job values that `generate` resolved, each option that the V2 planner does
//! not honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/7774-v2-contour.md`.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::links::Links;
use crate::machining2d::{self, AutoSide, ContourJob, ContourParams, GenError, Side, V2_CONTOUR, WallPass};
use crate::operation::OpParams;
use crate::operation::heights::ResolvedHeights;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;
use crate::operation::selection::SelectionGeometry;

/// The job values that each V2 kind reads, resolved once in `generate`.
pub(in crate::operation::generate) struct Job {
    /// The tool diameter.
    pub d: f64,
    pub hl: ResolvedHeights,
    pub links: Links,
    /// A 3+2 frame is set for the job.
    pub framed: bool,
    /// The rotated WCS of the job (#7781): the walls are already in its
    /// frame, and the wall passes are carried into it here.
    pub yaw: Option<crate::operation::wcs_yaw::WcsYaw>,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    /// The corner radius of a bull-nose tool (#8185); `None` for each other kind.
    pub corner: Option<f64>,
    /// The stock outline in the frame of the walls (#7775: an outside
    /// contour laps inside it). `None` where the kind does not read it.
    pub stock: Option<Region>,
}

/// The walls and the V2 path of one 2D Contour job. `selection` and
/// `passes` are the picked walls and the wall passes that `generate` resolved.
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job,
    selection: Option<Result<SelectionGeometry, GenError>>,
    passes: &[WallPass],
) -> Result<(Region, Toolpath), GenError> {
    let OpParams::Contour {
        floor_stock,
        stock_to_leave,
        stepdown,
        feed,
        plunge_feed,
        climb,
        side,
        lead,
        tolerance,
        tab_count,
        tab_width,
        tab_height,
        entry,
        helix_radius,
        blend_turns,
        blend_radius,
        picks,
        finish,
        finish_feed,
        tilt,
        chain_overrides,
        ..
    } = params
    else {
        return Err(GenError::Invalid("the V2 2D Contour planner was called for a different operation kind".to_string()));
    };
    let cp = ContourParams {
        tool_diameter: job.d,
        stock_to_leave: *stock_to_leave,
        clearance_z: job.hl.clearance,
        retract_z: req_z(job.hl.retract, "Retract Z")?,
        top_z: req_z(job.hl.top, "Top of Part Z")?,
        bottom_z: req_z(job.hl.bottom, "Bottom of Part Z")?,
        stepdown: *stepdown,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        side: *side,
        lead: *lead,
        tolerance: *tolerance,
        tab_count: *tab_count,
        tab_width: *tab_width,
        tab_height: *tab_height,
        entry: *entry,
        helix_radius: *helix_radius,
        blend_turns: *blend_turns,
        blend_radius: *blend_radius,
        links: job.links,
        picks: picks.clone(),
        stock_footprint: None,
        stock_solid: None,
    };
    // #7781: the cached passes are in the setup frame; the walls are in the
    // frame of the rotated WCS, so the passes go there the same way.
    let turned: Vec<WallPass>;
    let passes = match job.yaw {
        Some(yw) => {
            turned = passes.iter().map(|p| WallPass { moves: yw.enter_moves(&p.moves), leave: p.leave }).collect();
            &turned[..]
        }
        None => passes,
    };
    let extras = Extras {
        floor_stock: *floor_stock,
        tilted: tilt.is_some() || job.framed,
        finish: finish.is_some() || finish_feed.is_some(),
        chain_overrides: !chain_overrides.is_empty(),
        sketch: job.sketch,
        boundary: job.boundary,
        avoid: job.avoid,
        flat_end_mill: job.flat_end_mill,
        corner: job.corner,
        selection,
        passes,
        stock: job.stock,
    };
    plan(cp, extras)
}

/// The options of the operation that live outside [`ContourParams`].
struct Extras<'a> {
    pub floor_stock: f64,
    pub tilted: bool,
    pub finish: bool,
    pub chain_overrides: bool,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    pub corner: Option<f64>,
    pub selection: Option<Result<SelectionGeometry, GenError>>,
    pub passes: &'a [WallPass],
    pub stock: Option<Region>,
}

/// The job settings that no V2 kind honours yet (#7786): the text of the
/// first one set, after the operation's lead.
pub(super) fn common_refusal(
    floor_stock: f64,
    tilted: bool,
    sketch: bool,
    boundary: bool,
    avoid: bool,
    flat_end_mill: bool,
) -> Option<&'static str> {
    [
        (floor_stock != 0.0, "does not plan floor stock yet: set it to 0"),
        (tilted, "does not plan a 3+2 tilt yet"),
        (sketch, "does not plan a DXF sketch source yet"),
        (boundary, "does not plan Boundary settings (an open boundary too) yet"),
        (avoid, "does not plan 'Do not touch' items yet"),
        (!flat_end_mill, "plans a flat end mill only"),
    ]
    .into_iter()
    .find_map(|(yes, what)| yes.then_some(what))
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// The walls of the job (picked closed rings), the side that the contour
/// cuts (Auto read from the picks, #7775) and the passes that cleared it.
fn walls(e: Extras<'_>, side: Side) -> Result<(Region, Side, &[WallPass]), GenError> {
    if e.tilted {
        return Err(refuse("does not plan a 3+2 tilt yet: a tilted job plans a whole model, and V2 plans picked walls only"));
    }
    // #8185: the old planner reads the per-chain overrides only on a DXF
    // sketch source; on picked walls no value of them changes its path.
    if e.chain_overrides && e.sketch {
        return Err(refuse("does not plan the per-chain overrides of a DXF sketch yet"));
    }
    // #8185: the kinds of the tool law of 2D Contour (`FLAT_MILLS`); its
    // door refuses each other kind on both planners before this one.
    if !e.flat_end_mill && e.corner.is_none() {
        return Err(refuse("plans a flat end mill or a bull nose only, the tools of the 2D Contour tool law"));
    }
    // The tilt is refused above with the Contour's own text.
    if let Some(what) = common_refusal(e.floor_stock, false, e.sketch, e.boundary, e.avoid, true) {
        return Err(refuse(what));
    }
    if e.finish {
        return Err(refuse("does not plan the finish sequence yet"));
    }
    let Some(selection) = e.selection else {
        return Err(refuse("plans picked closed walls only, not a whole model or the stock"));
    };
    let (loops, runs, auto): (Vec<Loop>, _, _) = selection?;
    if !runs.is_empty() {
        return Err(refuse("does not plan open chains yet"));
    }
    if loops.is_empty() {
        return Err(refuse("needs a picked closed wall"));
    }
    let side = match (side, auto) {
        (Side::Inside, _) | (Side::Auto, AutoSide::Inside) => Side::Inside,
        (Side::Outside, _) | (Side::Auto, AutoSide::Outside) => Side::Outside,
        (Side::Auto, AutoSide::Undecided(why)) => return Err(GenError::Invalid(why)),
    };
    if side == Side::Outside && e.stock.is_none() {
        return Err(refuse("needs the stock of the setup for an outside contour: define the stock"));
    }
    Ok((Region::new(loops)?, side, e.passes))
}

/// The walls and the V2 path of one job.
fn plan(cp: ContourParams, extras: Extras<'_>) -> Result<(Region, crate::cl::Toolpath), GenError> {
    let (stock, corner) = (extras.stock.clone(), extras.corner);
    let (walls, side, passes) = walls(extras, cp.side)?;
    let cp = ContourParams { side, ..cp };
    let job = ContourJob { walls: &walls, stock: stock.as_ref(), passes, corner: corner.unwrap_or(0.0) };
    let mut path = machining2d::contour_v2(&cp, job)?;
    path.notes.push(format!(
        "{V2_EXPERIMENTAL} the path kernel planned this 2D Contour; it can be shown and simulated, and it cannot be posted"
    ));
    // #8185: the side of a bull nose cuts the wall as the flat end mill
    // does; its corner leaves a round at the foot of the wall.
    if let Some(rc) = corner.filter(|rc| *rc > 0.0) {
        path.notes.push(bull_nose_note(rc, cp.bottom_z, cp.top_z));
    }
    Ok((walls, path))
}

/// The note of the round that a bull nose of corner `rc` leaves at the foot
/// of the wall of a cut from `top_z` down to `bottom_z`. A corner as tall
/// as the cut or taller gives no part of the wall its full face.
fn bull_nose_note(rc: f64, bottom_z: f64, top_z: f64) -> String {
    let round = format!("the bull nose leaves a round of {rc:.3} mm at the foot of the wall");
    if bottom_z + rc >= top_z {
        format!("{round}: the round covers the full depth of the cut, Z{bottom_z:.3} to Z{top_z:.3}, so no part of the wall is cut to its face")
    } else {
        format!("{round}: the wall is cut to its face down to Z{:.3}", bottom_z + rc)
    }
}

#[cfg(test)]
mod tests {
    use super::{Extras, Side, bull_nose_note, walls};
    use crate::geo2d::Point2;
    use crate::machining2d::AutoSide;

    fn none() -> Extras<'static> {
        Extras {
            floor_stock: 0.0,
            tilted: false,
            finish: false,
            chain_overrides: false,
            sketch: false,
            boundary: false,
            avoid: false,
            flat_end_mill: true,
            corner: None,
            selection: Some(Ok((Vec::new(), Vec::new(), AutoSide::Inside))),
            passes: &[],
            stock: None,
        }
    }

    /// #7785: each option of the operation that V2 does not honour is
    /// refused by name, never dropped.
    #[test]
    fn each_app_option_that_v2_does_not_honour_is_refused_by_name() {
        let open = vec![vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0)]];
        let cases: Vec<(Extras<'static>, &str)> = vec![
            (Extras { floor_stock: 0.1, ..none() }, "floor stock"),
            (Extras { tilted: true, ..none() }, "3+2 tilt"),
            (Extras { finish: true, ..none() }, "finish sequence"),
            (Extras { chain_overrides: true, sketch: true, ..none() }, "per-chain overrides of a DXF sketch"),
            (Extras { sketch: true, ..none() }, "DXF sketch"),
            (Extras { boundary: true, ..none() }, "Boundary settings"),
            (Extras { avoid: true, ..none() }, "'Do not touch'"),
            (Extras { flat_end_mill: false, ..none() }, "a flat end mill or a bull nose only"),
            (Extras { selection: None, ..none() }, "not a whole model"),
            (Extras { selection: Some(Ok((Vec::new(), open, AutoSide::Inside))), ..none() }, "open chains"),
            (none(), "needs a picked closed wall"),
        ];
        for (e, what) in cases {
            let Err(err) = walls(e, Side::Inside) else { panic!("{what}: not refused") };
            let text = err.to_string();
            assert!(text.contains(what) && text.contains("DEBUGGING V2 PATHS"), "{what}: {text}");
        }
    }

    /// #8185: a corner as tall as the cut or taller never names a Z at or
    /// above the top of the cut; a lower corner names the foot of the face.
    #[test]
    fn the_bull_nose_note_never_names_a_face_above_the_cut() {
        assert!(bull_nose_note(1.0, 3.0, 8.0).ends_with("the wall is cut to its face down to Z4.000"));
        for top in [3.5, 4.0] {
            let note = bull_nose_note(1.0, 3.0, top);
            assert!(note.contains(&format!("covers the full depth of the cut, Z3.000 to Z{top:.3}")), "{note}");
            assert!(!note.contains("down to Z"), "{note}");
        }
    }

    /// #7775: an outside contour (or Auto that reads Outside) needs the
    /// stock; Auto that the picks cannot decide is refused with their reason.
    #[test]
    fn an_outside_contour_without_stock_or_an_undecided_auto_is_refused_by_name() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| Point2::new(x, y)).to_vec();
        let picked = |auto: AutoSide| Extras { selection: Some(Ok((vec![crate::geo2d::Loop::new(square.clone()).expect("loop")], Vec::new(), auto))), ..none() };
        for (side, auto) in [(Side::Outside, AutoSide::Inside), (Side::Auto, AutoSide::Outside)] {
            let Err(err) = walls(picked(auto), side) else { panic!("{side:?}: not refused") };
            assert!(err.to_string().contains("needs the stock of the setup"), "{err}");
        }
        let Err(err) = walls(picked(AutoSide::Undecided("the picks disagree".into())), Side::Auto) else { panic!("undecided: not refused") };
        assert!(err.to_string().contains("the picks disagree"), "{err}");
        let stock = crate::geo2d::Region::new(vec![crate::geo2d::Loop::new(square.clone()).expect("loop")]).expect("stock");
        let Ok((_, side, _)) = walls(Extras { stock: Some(stock), ..picked(AutoSide::Outside) }, Side::Auto) else { panic!("planned") };
        assert_eq!(side, Side::Outside, "Auto reads Outside from the picks");
    }
}
