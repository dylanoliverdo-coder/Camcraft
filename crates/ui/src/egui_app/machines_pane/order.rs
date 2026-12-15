//! The Machines list order (#5987): natural order of the machine name, display
//! only. Split out of `machines_pane` to keep that file under 400 lines (#6300).
//! Provenance: our own code; natural order is the usual digit-run compare.

use camcraft_app::machine::Kind;
use camcraft_app::machine::library::MachineEntry;

use super::{matches_filter, row_label};

/// Natural order of two machine names (#5987): case-insensitive, and a
/// run of digits counts by its value, so "Tormach 770M" stands before
/// "Tormach 1100MX". Plain text order breaks a tie.
pub(crate) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let run = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut d = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) {
                        d.push(c);
                    }
                    d.trim_start_matches('0').to_owned()
                };
                let (m, n) = (run(&mut x), run(&mut y));
                let by = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if by != Ordering::Equal {
                    return by;
                }
            }
            (Some(p), Some(q)) => {
                let by = p.to_lowercase().cmp(q.to_lowercase());
                if by != Ordering::Equal {
                    return by;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The rows the list shows, as indices into `list`, in natural order of
/// the machine name. Display only: `list`, the ids and the selection
/// (an index into `list`) are not touched.
pub(crate) fn display_order(list: &[MachineEntry], want: Option<Kind>) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..list.len()).filter(|&i| list.get(i).is_some_and(|e| matches_filter(e, want))).collect();
    rows.sort_by(|&a, &b| match (list.get(a), list.get(b)) {
        (Some(x), Some(y)) => natural_cmp(&x.name, &y.name).then_with(|| row_label(x).cmp(&row_label(y))),
        _ => std::cmp::Ordering::Equal,
    });
    rows
}
