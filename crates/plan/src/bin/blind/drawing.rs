//! Provenance: drawing schedule with datum C/B coordinates and decimal limits.
use super::*;
#[derive(Deserialize)]
pub(super) struct Indexed {
    tag: String,
    text: String,
    back: bool,
    mm_per_unit: f64,
    quantity: usize,
    #[serde(default)]
    cylinders: Vec<usize>,
    general: Vec<(usize, f64)>,
}
pub(super) struct Row {
    pub tag: String,
    pub text: String,
    pub back: bool,
    pub centres: Vec<[f64; 2]>,
    pub scale: f64,
    pub count: usize,
    pub general: Vec<(usize, f64)>,
}
fn num(s: &str) -> R<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("unreadable dimension {s}"))
}
fn digits(s: &str) -> usize {
    s.split_once('.').map_or(0, |(_, t)| t.len())
}
impl Row {
    pub fn mm(&self, s: &str) -> R<f64> {
        Ok(num(s)? * self.scale)
    }
    pub fn same(&self, s: &str, actual: f64) -> R<()> {
        let nominal = self.mm(s)?;
        let half = 0.5 * self.scale * 10f64.powi(-(digits(s) as i32));
        if (nominal - actual).abs() > half + 1e-5 {
            return Err(format!(
                "drawing {s}, STEP {actual:.5} mm. Which size governs?"
            ));
        }
        Ok(())
    }
    pub fn limits(&self, d: &str, tol: Option<&str>) -> R<[f64; 2]> {
        let base = self.mm(d)?;
        let (upper, lower) = if let Some(s) = tol {
            if let Some(u) = s.strip_prefix("+/-") {
                (self.mm(u)?, self.mm(u)?)
            } else if let Some((up, lo)) = s.trim_start_matches('+').split_once("/-") {
                (self.mm(up)?, self.mm(lo)?)
            } else {
                return Err(format!("unknown size limits {s}"));
            }
        } else {
            let (_, u) = one(
                self.general.iter().filter(|x| x.0 == digits(d)),
                "general tolerance for this precision",
            )?;
            (*u, *u)
        };
        if upper < 0. || lower < 0. {
            return Err("negative tolerance magnitude".into());
        }
        Ok([base - lower, base + upper])
    }
}
pub(super) fn rows(t: &Input) -> R<Vec<Row>> {
    if !t.callouts.is_empty() {
        if !t.drawing.is_empty() {
            return Err("Two sets of print limits supplied".into());
        }
        let mut rows = vec![];
        for r in &t.callouts {
            if r.tag.trim().is_empty()
                || r.quantity == 0
                || !matches!(r.mm_per_unit, 1.0 | 25.4)
                || rows.iter().any(|a: &Row| a.tag == r.tag)
                || r.general.iter().any(|(_, v)| !v.is_finite() || *v < 0.)
            {
                return Err("Confirm unique callouts, tolerances and drawing units".into());
            }
            if (!r.cylinders.is_empty() || r.text.starts_with("DIA") || r.text.contains("THRD"))
                && r.cylinders.len() != r.quantity
            {
                return Err(format!("{}: match the callout to each hole", r.tag));
            }
            let mut centres = vec![];
            for &i in &r.cylinders {
                let a = t
                    .faces
                    .get(i)
                    .filter(|a| close(a[5], TAU))
                    .ok_or_else(|| format!("{}: need a full cylinder", r.tag))?;
                centres.push([a[0], a[1]]);
            }
            rows.push(Row {
                tag: r.tag.clone(),
                text: r.text.clone(),
                back: r.back,
                scale: r.mm_per_unit,
                count: r.quantity,
                centres,
                general: r.general.clone(),
            })
        }
        return Ok(rows);
    }
    let (head, coords) = t
        .drawing
        .split_once("HOLE CENTERS (X FROM DATUM C, Y FROM DATUM B)")
        .ok_or("missing datum centre list")?;
    let scale = match head.lines().next() {
        Some("MILLIMETERS)") => 1.0,
        Some("INCHES)") => 25.4,
        _ => return Err("missing drawing units".into()),
    };
    let words: Vec<_> = t
        .general
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    let mut general = vec![];
    for pair in words.chunks_exact(2) {
        let u = num(pair[1].strip_prefix("+/-").ok_or("general tolerance")?)?;
        general.push((pair[0].matches('X').count(), u * scale))
    }
    let tags: Vec<_> = head
        .split_once("CALLOUT / LIMITS")
        .ok_or("missing drawing schedule")?
        .1
        .trim()
        .lines()
        .collect();
    if tags.len() % 3 != 0 {
        return Err("incomplete drawing row".into());
    }
    let mut rows: Vec<Row> = vec![];
    for group in tags.chunks_exact(3) {
        let tag = group[0];
        if rows.iter().any(|r| r.tag == tag) {
            return Err(format!("duplicate tag {tag}"));
        }
        let back = match group[1] {
            "BACK" => true,
            "TOP" => false,
            "ALL" if tag == "CR" => false,
            _ => return Err(format!("{tag}: unknown side")),
        };
        let line = group[2].split('|').next().unwrap_or_default().trim();
        let (count, text) = if let Some((s, rest)) = line
            .split_once("X ")
            .filter(|(a, _)| a.chars().all(|x| x.is_ascii_digit()))
        {
            (s.parse().map_err(|_| "bad multiplicity")?, rest)
        } else {
            (1, line)
        };
        let mut row = Row {
            tag: tag.into(),
            text: text.into(),
            back,
            scale,
            count,
            centres: vec![],
            general: general.clone(),
        };
        for line in coords
            .lines()
            .filter(|s| s.split_whitespace().next() == Some(tag))
        {
            for pair in line.split_whitespace().skip(1) {
                let (x, y) = pair
                    .trim_matches(['(', ')'])
                    .split_once(',')
                    .ok_or("unreadable centre")?;
                row.centres
                    .push([row.mm(x)? + t.bounds[0], row.mm(y)? + t.bounds[1]]);
            }
        }
        if (tag.starts_with('H') || text.starts_with("STEPPED") || !row.centres.is_empty())
            && (count == 0 || row.centres.len() != count)
        {
            return Err(format!(
                "{tag}: need {count} unique locations from datums C and B"
            ));
        }
        rows.push(row)
    }
    for line in coords.trim().lines() {
        if !rows
            .iter()
            .any(|r| Some(r.tag.as_str()) == line.split_whitespace().next())
        {
            return Err("unmatched centre row".into());
        }
    }
    Ok(rows)
}
