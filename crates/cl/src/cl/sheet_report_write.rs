//! The sheet job report as a file (#4590): CSV for a spreadsheet, one
//! self-contained HTML page for the shop floor, JSON for scripts and
//! agents. Each writer is deterministic: the same report gives the same
//! bytes, with no time stamp, no locale and fixed decimals (lengths
//! 0.001 mm, times 0.1 s, the use 0.01 %).
//!
//! Provenance: our own layout. CSV per RFC 4180 (a field with a comma, a
//! quote or a line break is quoted, an inner quote is doubled), JSON per
//! RFC 8259 (strings escaped, keys in a fixed order), HTML text escaped
//! for `&`, `<`, `>` and `"`. No vendor material consulted.

use std::fmt::Write as _;

use super::sheet_report::{SheetOp, SheetReport, SheetTotals};

const OP_HEADER: [&str; 10] =
    ["Operation", "Kind", "Tool", "Generated", "Pierces", "Cut mm", "Rapid mm", "Motion s", "Pierce delay s", "Cycle s"];

fn mm(v: f64) -> String {
    format!("{v:.3}")
}

fn secs(v: f64) -> String {
    format!("{v:.1}")
}

fn pct(v: f64) -> String {
    format!("{v:.2}")
}

/// The fields of the summary block, in order: (label, CSV value).
fn summary(r: &SheetReport, t: &SheetTotals) -> Vec<(&'static str, String)> {
    let mut rows = vec![("Setup", r.setup.clone())];
    if let Some(s) = &r.stock {
        rows.push(("Sheet length mm", mm(s.length)));
        rows.push(("Sheet width mm", mm(s.width)));
        rows.push(("Sheet thickness mm", mm(s.thickness)));
        rows.push(("Sheet size from", s.source.to_owned()));
        rows.push(("Material", s.material.clone().unwrap_or_else(|| "not stated".to_owned())));
    }
    if let Some(n) = &r.nest {
        rows.push(("Sheets", n.sheet_count.to_string()));
        rows.push(("Material use %", pct(n.utilization_pct)));
    }
    let stale = r.stale();
    if !stale.is_empty() {
        rows.push(("Stale paths", stale.join(", ")));
    }
    rows.push(("Pierces", t.pierces.to_string()));
    rows.push(("Cut mm", mm(t.cut_mm)));
    rows.push(("Rapid mm", mm(t.rapid_mm)));
    rows.push(("Motion s", secs(t.motion_s)));
    rows.push(("Pierce delay s", secs(t.delay_s)));
    rows.push(("Cycle s", secs(t.cycle_s)));
    rows
}

/// The Generated cell: "yes", "stale" for a path that predates an edit
/// of its operation, or "no".
fn generated_cell(o: &SheetOp) -> &'static str {
    match (o.generated, o.stale) {
        (true, false) => "yes",
        (true, true) => "stale",
        (false, _) => "no",
    }
}

fn op_cells(o: &SheetOp) -> [String; 10] {
    [
        o.name.clone(),
        o.kind.clone(),
        o.tool.clone(),
        generated_cell(o).to_owned(),
        o.pierces.to_string(),
        mm(o.cut_mm),
        mm(o.rapid_mm),
        secs(o.motion_s),
        secs(o.delay_s()),
        secs(o.cycle_s()),
    ]
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn csv_line<S: AsRef<str>>(out: &mut String, cells: &[S]) {
    let line: Vec<String> = cells.iter().map(|c| csv_field(c.as_ref())).collect();
    out.push_str(&line.join(","));
    out.push_str("\r\n");
}

/// The report as CSV: a "Field,Value" block, a blank line, the
/// operations table with a total row, and, with a nest, a blank line and
/// the parts table. Lines end with CRLF (RFC 4180).
#[must_use]
pub fn to_csv(r: &SheetReport) -> String {
    let t = r.totals();
    let mut out = String::new();
    csv_line(&mut out, &["Field", "Value"]);
    for (k, v) in summary(r, &t) {
        csv_line(&mut out, &[k, v.as_str()]);
    }
    out.push_str("\r\n");
    csv_line(&mut out, &OP_HEADER);
    for o in &r.ops {
        csv_line(&mut out, &op_cells(o));
    }
    let total = ["Total".to_owned(), String::new(), String::new(), String::new(), t.pierces.to_string(), mm(t.cut_mm), mm(t.rapid_mm), secs(t.motion_s), secs(t.delay_s), secs(t.cycle_s)];
    csv_line(&mut out, &total);
    if let Some(n) = &r.nest {
        out.push_str("\r\n");
        csv_line(&mut out, &["Part", "Requested", "Placed"]);
        for p in &n.parts {
            csv_line(&mut out, &[p.name.clone(), p.requested.to_string(), p.placed.to_string()]);
        }
    }
    out
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_opt(s: Option<&str>) -> String {
    s.map_or_else(|| "null".to_owned(), json_str)
}

/// The report as JSON, keys in a fixed order, numbers with the fixed
/// decimals of the module head. One object, ended by a line feed.
#[must_use]
pub fn to_json(r: &SheetReport) -> String {
    let t = r.totals();
    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"setup\": {},", json_str(&r.setup));
    match &r.stock {
        Some(s) => {
            let _ = writeln!(
                out,
                "  \"sheet\": {{\"length_mm\": {}, \"width_mm\": {}, \"thickness_mm\": {}, \"material\": {}, \"source\": {}}},",
                mm(s.length),
                mm(s.width),
                mm(s.thickness),
                json_opt(s.material.as_deref()),
                json_str(s.source)
            );
        }
        None => out.push_str("  \"sheet\": null,\n"),
    }
    match &r.nest {
        Some(n) => {
            let parts: Vec<String> = n
                .parts
                .iter()
                .map(|p| format!("{{\"name\": {}, \"requested\": {}, \"placed\": {}}}", json_str(&p.name), p.requested, p.placed))
                .collect();
            let _ = writeln!(
                out,
                "  \"nest\": {{\"sheets\": {}, \"use_pct\": {}, \"parts\": [{}]}},",
                n.sheet_count,
                pct(n.utilization_pct),
                parts.join(", ")
            );
        }
        None => out.push_str("  \"nest\": null,\n"),
    }
    out.push_str("  \"operations\": [");
    for (i, o) in r.ops.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        let _ = write!(
            out,
            "    {{\"name\": {}, \"kind\": {}, \"tool\": {}, \"generated\": {}, \"stale\": {}, \"pierces\": {}, \"cut_mm\": {}, \"rapid_mm\": {}, \"motion_s\": {}, \"pierce_s\": {}, \"delay_s\": {}, \"cycle_s\": {}}}",
            json_str(&o.name),
            json_str(&o.kind),
            json_str(&o.tool),
            o.generated,
            o.generated && o.stale,
            o.pierces,
            mm(o.cut_mm),
            mm(o.rapid_mm),
            secs(o.motion_s),
            secs(o.pierce_s),
            secs(o.delay_s()),
            secs(o.cycle_s())
        );
    }
    out.push_str(if r.ops.is_empty() { "],\n" } else { "\n  ],\n" });
    let _ = writeln!(
        out,
        "  \"totals\": {{\"pierces\": {}, \"cut_mm\": {}, \"rapid_mm\": {}, \"motion_s\": {}, \"delay_s\": {}, \"cycle_s\": {}}}",
        t.pierces,
        mm(t.cut_mm),
        mm(t.rapid_mm),
        secs(t.motion_s),
        secs(t.delay_s),
        secs(t.cycle_s)
    );
    out.push_str("}\n");
    out
}

fn html_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn html_row(out: &mut String, cell: &str, cells: &[String]) {
    out.push_str("<tr>");
    for c in cells {
        let _ = write!(out, "<{cell}>{}</{cell}>", html_text(c));
    }
    out.push_str("</tr>\n");
}

/// The report as one self-contained HTML page: no script, no outside
/// file, the style inline in the head.
#[must_use]
pub fn to_html(r: &SheetReport) -> String {
    let t = r.totals();
    let title = format!("Sheet job report: {}", r.setup);
    let mut out = String::from("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    let _ = writeln!(out, "<title>{}</title>", html_text(&title));
    out.push_str("<style>body{font-family:sans-serif;margin:2em}table{border-collapse:collapse;margin:1em 0}th,td{border:1px solid #888;padding:0.25em 0.6em;text-align:left}</style>\n</head>\n<body>\n");
    let _ = writeln!(out, "<h1>{}</h1>", html_text(&title));
    out.push_str("<table>\n");
    for (k, v) in summary(r, &t) {
        html_row(&mut out, "td", &[k.to_owned(), v]);
    }
    out.push_str("</table>\n<h2>Operations</h2>\n<table>\n");
    html_row(&mut out, "th", &OP_HEADER.map(str::to_owned));
    for o in &r.ops {
        html_row(&mut out, "td", &op_cells(o));
    }
    let total = ["Total".to_owned(), String::new(), String::new(), String::new(), t.pierces.to_string(), mm(t.cut_mm), mm(t.rapid_mm), secs(t.motion_s), secs(t.delay_s), secs(t.cycle_s)];
    html_row(&mut out, "th", &total);
    out.push_str("</table>\n");
    let missing = r.not_generated();
    if !missing.is_empty() {
        let _ = writeln!(out, "<p>Not generated, counted as zero: {}.</p>", html_text(&missing.join(", ")));
    }
    let stale = r.stale();
    if !stale.is_empty() {
        let _ = writeln!(out, "<p>Stale, the numbers are those of the path before the last edit: {}. Generate again for current numbers.</p>", html_text(&stale.join(", ")));
    }
    if let Some(n) = &r.nest {
        out.push_str("<h2>Parts</h2>\n<table>\n");
        html_row(&mut out, "th", &["Part".to_owned(), "Requested".to_owned(), "Placed".to_owned()]);
        for p in &n.parts {
            html_row(&mut out, "td", &[p.name.clone(), p.requested.to_string(), p.placed.to_string()]);
        }
        out.push_str("</table>\n");
    }
    out.push_str("<p>Times are estimates: each move's length over its feed, rapids at the rapid rate, and the stated delay at each pierce.</p>\n</body>\n</html>\n");
    out
}
