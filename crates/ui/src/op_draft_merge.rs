//! The three-way merge of an open draft (`op_draft`): the draft over the
//! document that it was read from (`base`), and the document as it is now. A
//! field that the user changed keeps the draft's value; each other field
//! takes the new one.
//!
//! The parameters merge by the names of the project file, so a new field needs
//! no line here. A value with parts that belong together (a height, a lead) is
//! one field: half of one and half of the other would be a value that nobody
//! chose.
//! Provenance: the textbook three-way merge over our own file format.

use serde_json::{Map, Value};

use camcraft_app::commands::PageEdit;
use camcraft_app::open_feeds::{OpenFeeds, pair};
use camcraft_app::operation::OpParams;
use camcraft_app::project::{params_from_stored_json, params_to_json};

use super::Fields;

/// Fields whose parts are fields of their own.
const OPEN: [&str; 3] = ["links", "approach", "picks"];

/// The own fields, by the names that [`changed_paths`] gives them.
pub(super) const TOOL: &str = "@tool";
pub(super) const SOURCE: &str = "@source";
pub(super) const AREA: &str = "@area";
pub(super) const COOLANT: &str = "@coolant";
pub(super) const SPINDLE: &str = "@spindle";
const LOST: &str = "@lost";

/// The two feeds, by their names in the project file.
const FEED: &str = "feed";
const PLUNGE: &str = "plunge_feed";

/// The marks of the merged feeds: a mark belongs to its number. A feed that the user typed is
/// given. The number of the draft that another tool brought has the mark only while the
/// document has it too: somebody can give that feed while the page is open.
fn merged_open(base: &Fields, draft: &Fields, now: &Fields) -> OpenFeeds {
    let (a, b) = (pair(&base.params), pair(&draft.params));
    let of = |differs: bool, base: bool, draft: bool, now: bool| if differs || base != draft { draft && now } else { now };
    OpenFeeds {
        feed: of(a.map(|p| p.0) != b.map(|p| p.0), base.open.feed, draft.open.feed, now.open.feed),
        plunge_feed: of(a.map(|p| p.1) != b.map(|p| p.1), base.open.plunge_feed, draft.open.plunge_feed, now.open.plunge_feed),
    }
}

/// `draft`'s edits of `base`, on `now`. `None` when there are none, or when
/// they are for another kind of operation.
pub(super) fn onto(base: &Fields, draft: &Fields, now: &Fields) -> Option<Fields> {
    if draft == base || draft.params.kind() != now.params.kind() {
        return None;
    }
    let pick = |mine: bool| if mine { draft } else { now };
    let params = if draft.params == base.params || draft.params == now.params {
        now.params.clone()
    } else if now.params == base.params {
        draft.params.clone()
    } else {
        // Numbers that are not finite have no JSON: the draft stays whole then,
        // and the document refuses it by name.
        params(&base.params, &draft.params, &now.params).unwrap_or_else(|| draft.params.clone())
    };
    Some(Fields {
        tool: pick(draft.tool != base.tool).tool.clone(),
        src: pick(draft.src != base.src).src.clone(),
        area: pick(draft.area != base.area).area.clone(),
        coolant: pick(draft.coolant != base.coolant).coolant,
        spindle_rpm: pick(draft.spindle_rpm != base.spindle_rpm).spindle_rpm,
        open: merged_open(base, draft, now),
        lost: pick(draft.lost != base.lost).lost,
        params,
    })
}

/// The draft after its edit landed: the document as it is now, with what the
/// user changed after the edit was sent kept on top. A door of the document
/// can rewrite an edit on its way in (#2599 the tilt basis, #3843 the entry of
/// a start side): the page then shows what the door wrote, and no way out
/// sends the old value again.
pub(super) fn landed(base: Option<&Fields>, before: &Fields, edit: &PageEdit, draft: &Fields, now: &Fields) -> Fields {
    let sent = Fields {
        tool: edit.tool.clone().unwrap_or_else(|| before.tool.clone()),
        src: edit.src.clone().unwrap_or_else(|| before.src.clone()),
        params: edit.params.clone().unwrap_or_else(|| before.params.clone()),
        area: edit.area.clone().unwrap_or_else(|| before.area.clone()),
        coolant: edit.coolant.unwrap_or(before.coolant),
        spindle_rpm: edit.spindle_rpm.unwrap_or(before.spindle_rpm),
        open: edit.open.unwrap_or(before.open),
        lost: draft.lost, // it is told now, or new places answered it
    };
    // A draft equal to its base has nothing left to send (a parked page): it
    // is a mirror of the document, whatever moved under it.
    if base == Some(draft) {
        return now.clone();
    }
    // The draft as the user means it, on the document before the edit.
    let meant = match base {
        Some(base) if base != before => onto(base, draft, before).unwrap_or_else(|| draft.clone()),
        _ => draft.clone(),
    };
    onto(&sent, &meant, now).unwrap_or_else(|| now.clone())
}

/// `draft` with the fields `paths` as they are in `now`.
pub(super) fn without(now: &Fields, draft: &Fields, paths: &[String]) -> Option<Fields> {
    let own = |name: &str| paths.iter().any(|p| p == name);
    let pick = |back: bool| if back { now } else { draft };
    let (mut mine, theirs) = (fields_of(&draft.params)?, fields_of(&now.params)?);
    for path in paths.iter().filter(|p| !p.starts_with('@')) {
        put(&mut mine, path, get(&theirs, path).cloned());
    }
    Some(Fields {
        tool: pick(own(TOOL)).tool.clone(),
        src: pick(own(SOURCE)).src.clone(),
        area: pick(own(AREA)).area.clone(),
        coolant: pick(own(COOLANT)).coolant,
        spindle_rpm: pick(own(SPINDLE)).spindle_rpm,
        open: OpenFeeds { feed: pick(own(FEED)).open.feed, plunge_feed: pick(own(PLUNGE)).open.plunge_feed },
        lost: pick(own(LOST)).lost,
        params: back(&draft.params, mine)?,
    })
}

/// The paths of the fields that differ, own fields first.
pub(super) fn changed_paths(from: &Fields, to: &Fields) -> Vec<String> {
    let own = [
        (TOOL, from.tool != to.tool),
        (SOURCE, from.src != to.src),
        (AREA, from.area != to.area),
        (COOLANT, from.coolant != to.coolant),
        (SPINDLE, from.spindle_rpm != to.spindle_rpm),
        (LOST, from.lost != to.lost),
    ];
    let mut out: Vec<String> = own.into_iter().filter(|(_, changed)| *changed).map(|(name, _)| name.to_owned()).collect();
    if from.params != to.params
        && let (Some(a), Some(b)) = (fields_of(&from.params), fields_of(&to.params))
    {
        diff("", &a, &b, &mut out);
    }
    // A feed that the user typed as the number that is stored.
    for (path, was, is) in [(FEED, from.open.feed, to.open.feed), (PLUNGE, from.open.plunge_feed, to.open.plunge_feed)] {
        if was != is && !out.iter().any(|p| p == path) {
            out.push(path.to_owned());
        }
    }
    out
}

fn params(base: &OpParams, draft: &OpParams, now: &OpParams) -> Option<OpParams> {
    let (a, b, n) = (fields_of(base)?, fields_of(draft)?, fields_of(now)?);
    let mut merged = n.clone();
    let mut paths = Vec::new();
    diff("", &a, &b, &mut paths);
    for path in &paths {
        put(&mut merged, path, get(&b, path).cloned());
    }
    // A value that the file does not write keeps its own bits.
    if merged == n {
        return Some(now.clone());
    }
    if merged == b {
        return Some(draft.clone());
    }
    back(draft, merged)
}

/// The fields of the tagged object that the project file writes.
fn fields_of(p: &OpParams) -> Option<Map<String, Value>> {
    match params_to_json(p) {
        Value::Object(tagged) => tagged.into_iter().next().and_then(|(_, fields)| match fields {
            Value::Object(fields) => Some(fields),
            _ => None,
        }),
        _ => None,
    }
}

/// The parameters of `fields`, of the kind of `like`.
fn back(like: &OpParams, fields: Map<String, Value>) -> Option<OpParams> {
    let Value::Object(tagged) = params_to_json(like) else { return None };
    let (tag, _) = tagged.into_iter().next()?;
    params_from_stored_json(&Value::Object(Map::from_iter([(tag, Value::Object(fields))]))).ok()
}

fn diff(prefix: &str, a: &Map<String, Value>, b: &Map<String, Value>, out: &mut Vec<String>) {
    let empty = Map::new();
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for key in keys {
        let (x, y) = (a.get(key), b.get(key));
        if x == y {
            continue;
        }
        let path = format!("{prefix}{key}");
        let part = |v: Option<&Value>| match v {
            None | Some(Value::Null) => Some(empty.clone()),
            Some(Value::Object(m)) => Some(m.clone()),
            Some(_) => None,
        };
        match (part(x), part(y)) {
            (Some(m), Some(n)) if OPEN.contains(&key.as_str()) => diff(&format!("{path}."), &m, &n, out),
            _ => out.push(path),
        }
    }
}

fn get<'a>(fields: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    match path.split_once('.') {
        None => fields.get(path),
        Some((head, rest)) => fields.get(head)?.as_object().and_then(|m| get(m, rest)),
    }
}

fn put(fields: &mut Map<String, Value>, path: &str, value: Option<Value>) {
    match path.split_once('.') {
        None => match value {
            Some(v) => {
                fields.insert(path.to_owned(), v);
            }
            None => {
                fields.remove(path);
            }
        },
        Some((head, rest)) => {
            let part = fields.entry(head.to_owned()).or_insert_with(|| Value::Object(Map::new()));
            if part.is_null() {
                *part = Value::Object(Map::new());
            }
            if let Value::Object(part) = part {
                put(part, rest, value);
            }
        }
    }
}
