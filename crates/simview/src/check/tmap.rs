//! The T map of `--tools`: `T1=6,T2=10:ball,...` read into the tool records, each value
//! refused by name.
//! Provenance: our own command line (split from `args` for #9577); the ends of a cutter are
//! handbook terms.

use std::collections::BTreeMap;

use super::args::{number, ToolSpec};

/// A positive length, by the name of its word.
fn length(word: &str, s: &str) -> Result<f64, String> {
    number(word, s).filter(|v| *v > 0.0).ok_or_else(|| format!("--tools: {word} must be a positive length, not {s:?}"))
}

/// `<diameter>x<length>`, each positive.
fn band(word: &str, s: &str) -> Result<(f64, f64), String> {
    let (d, l) = s.split_once(['x', 'X']).ok_or_else(|| format!("--tools: {word} needs <diameter>x<length>, not {s:?}"))?;
    Ok((length(word, d)?, length(word, l)?))
}

/// The corner radius of the bull nose T`n`: under half the diameter `d`.
fn corner(n: u32, d: f64, s: &str) -> Result<f64, String> {
    let r = length("corner", s)?;
    if r >= 0.5 * d {
        return Err(format!("--tools: T{n}: the corner radius {s} is not under half the diameter (a ball end has the word ball)"));
    }
    Ok(r)
}

/// The point angle of the drill T`n` of diameter `d`, in degrees: one that draws a cone, as for a tool of a sim job.
fn point(n: u32, d: f64, s: &str) -> Result<f64, String> {
    let angle = number("point", s)
        .filter(|a| *a > 0.0 && *a < 180.0)
        .ok_or_else(|| format!("--tools: T{n}: point must be an angle over 0 and under 180 degrees (a twist drill has 118), not {s:?}"))?;
    if super::cutter::draws_cone(d, angle) { Ok(angle) } else { Err(format!("--tools: T{n} states a point angle of {s} degrees, which draws no cone")) }
}

/// `T1=6,T2=10:ball,...` into `out`. A tool stated two times refuses.
pub(super) fn tool_map(s: &str, out: &mut BTreeMap<u32, ToolSpec>) -> Result<(), String> {
    if s.to_ascii_lowercase().ends_with(".camtools") {
        return Err(format!(
            "--tools {s:?}: a .camtools library is not read yet (#4465: its reader is in camcraft-app, \
             and it states no T numbers); give a T map such as T1=6,T2=10:ball"
        ));
    }
    for item in s.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let (t, rest) = item.split_once('=').ok_or_else(|| format!("--tools: {item:?} needs T<n>=<diameter>"))?;
        let n = t
            .trim()
            .strip_prefix(['T', 't'])
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or_else(|| format!("--tools: {t:?} is not a tool number such as T1"))?;
        let mut words = rest.split(':');
        let d = length(&format!("T{n} diameter"), words.next().unwrap_or_default())?;
        let mut spec = ToolSpec {
            diameter: d,
            ball: false,
            probe: false,
            flute: None,
            shank: None,
            holder: None,
            center_cut: None,
            flat: false,
            corner: None,
            point: None,
            form: false,
        };
        for w in words {
            match w.split_once('=') {
                None if w == "ball" => spec.ball = true,
                None if w == "flat" => spec.flat = true,
                None if w == "form" => spec.form = true,
                None if w == "probe" => spec.probe = true,
                None if w == "center-cut" || w == "no-center-cut" => {
                    if spec.center_cut.replace(w == "center-cut").is_some() {
                        return Err(format!("--tools: T{n} states center-cut or no-center-cut two times"));
                    }
                }
                Some(("flute", v)) => spec.flute = Some(length("flute", v)?),
                Some(("shank", v)) => spec.shank = Some(band("shank", v)?),
                Some(("holder", v)) => spec.holder = Some(band("holder", v)?),
                Some(("corner", v)) => spec.corner = Some(corner(n, d, v)?),
                Some(("point", v)) => spec.point = Some(point(n, d, v)?),
                _ => {
                    return Err(format!(
                        "--tools: T{n}: unknown word {w:?} (flat, ball, corner=, point=, form, probe, flute=, shank=, holder=, center-cut, no-center-cut)"
                    ));
                }
            }
        }
        if [spec.flat, spec.ball, spec.corner.is_some(), spec.point.is_some(), spec.form].iter().filter(|stated| **stated).count() > 1 {
            return Err(format!("--tools: T{n} states more than one end (flat, ball, corner=, point=, form): a cutter has one"));
        }
        // A ball end and a drill point have an edge at the centre.
        if spec.ball || spec.point.is_some() {
            spec.center_cut.get_or_insert(true);
        }
        if out.insert(n, spec).is_some() {
            return Err(format!("--tools states T{n} two times"));
        }
    }
    if out.is_empty() {
        return Err("--tools states no tool".into());
    }
    Ok(())
}
