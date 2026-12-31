//! The component rows of a saved tool against a different table (#7637). A
//! component id is unique in one document only: two jobs can hold `arbor-1`
//! for two arbors. Here a stack is fitted to a table by the content of its
//! rows, never by the id alone: an equal row is shared, and a row whose id
//! stands for something else gets an id of its own, in the stack too, so both
//! tools stay whole.
//! Provenance: our own design over our own component records; the numbered id
//! is the one of "Copy as user component".

use crate::commands::tool_import::same_content;
use crate::component_library::BUILTIN_PREFIX;
use crate::component::ToolComponent;
use crate::schema::DocumentComponent;
use crate::tool_assembly::Mount;
use crate::tool_library::{LibraryAssembly, LibraryTool};

/// The id space of a user's copy of a built-in component.
const USER_PREFIX: &str = "user:";

/// `row` under the id `id`; everything else is as it was.
fn with_id(row: &DocumentComponent, id: &str) -> Result<DocumentComponent, String> {
    let c = &row.component;
    let component = ToolComponent::new(id, c.name(), c.kind().clone()).map_err(|e| format!("tool component '{}': {e}", c.id()))?;
    Ok(DocumentComponent { component, ..row.clone() })
}

/// The id without the number of a copy.
fn stem(id: &str) -> &str {
    let numbered = |tail: &str| tail.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    match id.rsplit_once(" (") {
        Some((head, tail)) if numbered(tail) => head,
        _ => id,
    }
}

/// What the ids of one part have in common: its stem without the id space.
fn family(id: &str) -> &str {
    let s = stem(id);
    s.strip_prefix(BUILTIN_PREFIX).or_else(|| s.strip_prefix(USER_PREFIX)).unwrap_or(s)
}

/// The first free id for a second part that also calls itself `id`. A part
/// that is not the built-in one does not say that it is.
fn free_id(id: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let s = stem(id);
    let own = s.strip_prefix(BUILTIN_PREFIX).map(|rest| format!("{USER_PREFIX}{rest}"));
    let base = own.clone().unwrap_or_else(|| s.to_owned());
    own.into_iter().chain((2..10_000).map(|k| format!("{base} ({k})"))).find(|c| !taken(c))
}

/// A stack over a table, and each id that a part had to give up: `(was, is)`.
pub(super) type Fitted = (LibraryAssembly, Vec<(String, String)>);

/// Fit `a` to `table`, which takes the rows that it does not hold yet. A row
/// is found by its id first, then by the id family ("arbor-1 (2)" of the file
/// is "arbor-1" of the job that it came from). Two rows of `a` never become one.
pub(super) fn fit(a: &LibraryAssembly, table: &mut Vec<DocumentComponent>) -> Result<Fitted, String> {
    let mut at: Vec<Option<usize>> = vec![None; a.rows.len()];
    for by_id in [true, false] {
        for (i, (_, row)) in a.rows.iter().enumerate() {
            if at[i].is_some() {
                continue;
            }
            let id = row.component.id();
            for (k, held) in table.iter().enumerate() {
                let other = held.component.id();
                let near = if by_id { other == id } else { family(other) == family(id) };
                if near && !at.contains(&Some(k)) && same_content(held, &with_id(row, other)?) {
                    at[i] = Some(k);
                    break;
                }
            }
        }
    }
    let mut renamed = Vec::new();
    let mut ids: Vec<(String, String)> = Vec::with_capacity(a.rows.len());
    let mut rows = Vec::with_capacity(a.rows.len());
    for ((_, row), at) in a.rows.iter().zip(at) {
        let id = row.component.id();
        let k = match at {
            Some(k) => k,
            None => {
                let held = |c: &str| table.iter().any(|r| r.component.id() == c);
                let new = if held(id) {
                    let free = free_id(id, held).ok_or_else(|| format!("there is no free id for another tool component '{id}'"))?;
                    renamed.push((id.to_owned(), free.clone()));
                    with_id(row, &free)?
                } else {
                    row.clone()
                };
                table.push(new);
                table.len().saturating_sub(1)
            }
        };
        let held = table.get(k).ok_or_else(|| format!("tool component '{id}' has no row"))?.clone();
        ids.push((id.to_owned(), held.component.id().to_owned()));
        rows.push((k, held));
    }
    let mut stack = a.stack.clone();
    for l in &mut stack.0 {
        let (_, id) = ids.iter().find(|(was, _)| *was == l.component).ok_or_else(|| format!("the stack names the tool component '{}', which it does not hold", l.component))?;
        l.component.clone_from(id);
    }
    Ok((LibraryAssembly { stack, rows }, renamed))
}

/// One part of a stack without its id: how it sits, and its row.
type Part = (Option<Mount>, DocumentComponent);

/// The parts of `t`'s stack in order. `None`: it has no stack.
fn parts(t: &LibraryTool) -> Result<Option<Vec<Part>>, String> {
    let Some(a) = &t.assembly else { return Ok(None) };
    let part = |l: &crate::schema::AssemblyLink| {
        let (_, row) = a.rows.iter().find(|(_, r)| r.component.id() == l.component).ok_or_else(|| format!("tool '{}': no row '{}'", t.name, l.component))?;
        Ok((l.mount.clone(), DocumentComponent { library_ref: None, ..with_id(row, "part")? }))
    };
    a.stack.0.iter().map(part).collect::<Result<Vec<_>, String>>().map(Some)
}

/// Whether two tools are the same one: the record, the holder body, the drawn
/// cutter, the stack and the content of each of its rows. The name, the number
/// of a job, the ids of the rows and their library links are not compared.
pub(super) fn same(a: &LibraryTool, b: &LibraryTool) -> Result<bool, String> {
    Ok(a.tool == b.tool && a.body == b.body && a.cutter == b.cutter && parts(a)? == parts(b)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::ComponentKind;
    use crate::component_geometry::ComponentGeometry;
    use crate::connection_code::ConnectionCode;
    use crate::schema::{AssemblyLink, ToolAssembly};

    fn row(id: &str, len: f64) -> DocumentComponent {
        let code = |c: &str| ConnectionCode::parse(c).expect("code");
        let kind = ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("CYL 20") };
        DocumentComponent::new(ToolComponent::new(id, "Arbor", kind).expect("part"), ComponentGeometry::axial("CSW", len, None).expect("geometry"))
    }

    fn tool(id: &str, len: f64) -> LibraryTool {
        let stack = ToolAssembly(vec![AssemblyLink { component: id.into(), mount: None }]);
        let one = crate::tools::catalog().into_iter().next().expect("shipped").1;
        LibraryTool { assembly: Some(LibraryAssembly { stack, rows: vec![(0, row(id, len))] }), ..LibraryTool::bare("T", one) }
    }

    /// The proof of a save sees a difference in the content of a row alone, and
    /// no difference in its id.
    #[test]
    fn two_tools_are_the_same_by_the_content_of_their_rows() {
        let one = tool("a", 50.0);
        assert_eq!(same(&one, &tool("b (2)", 50.0)), Ok(true), "the id is no content");
        assert_eq!(same(&one, &tool("a", 60.0)), Ok(false), "the row alone differs");
        assert_eq!(same(&one, &LibraryTool { assembly: None, ..one.clone() }), Ok(false), "no stack");
        let mut turned = tool("a", 50.0);
        turned.assembly.iter_mut().for_each(|a| a.stack.0[0].mount = Some(Mount { parent: 0, port: None, z_rot_deg: 90.0, projection_mm: None }));
        assert_eq!(same(&one, &turned), Ok(false), "how it sits");
        let mut lost = tool("a", 50.0);
        lost.assembly.iter_mut().for_each(|a| a.rows.clear());
        assert!(same(&one, &lost).is_err_and(|why| why.contains("no row 'a'")));
    }

    #[test]
    fn only_the_number_of_a_copy_and_the_id_space_leave_the_family() {
        for (id, want) in [("arbor-1", "arbor-1"), ("arbor-1 (2)", "arbor-1"), ("arbor (long)", "arbor (long)"), ("arbor ()", "arbor ()"), ("builtin:holder:X", "holder:X"), ("user:holder:X (12)", "holder:X")] {
            assert_eq!(family(id), want, "{id}");
        }
    }
}
