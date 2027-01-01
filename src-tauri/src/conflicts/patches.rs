use super::{ConflictLevel, Result};
use serde_json::Value;
use std::{fs::File, io::Read, path::Path};

const MAX_PATCH_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
enum Step {
    Field(String),
    Selector(String, String),
    Any,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Write,
    Add,
    Remove,
}

pub(super) struct Change {
    pub scope: (String, String),
    pub target: String,
    pub method_name: String,
    pub value: Value,
    method: Method,
    path: Vec<Step>,
}

pub(super) fn read(path: &Path) -> Result<(Vec<Change>, usize)> {
    let file = File::open(path).map_err(crate::err)?;
    let mut bytes = Vec::new();
    file.take(MAX_PATCH_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(crate::err)?;
    if bytes.len() as u64 > MAX_PATCH_BYTES {
        return Err("JsonPatch exceeds the size limit".into());
    }
    let mut document = crate::manifest_value(&bytes)?;
    let table = document
        .get("Struct")
        .and_then(Value::as_str)
        .filter(|table| !table.is_empty())
        .ok_or("JsonPatch has no Struct")?
        .to_owned();
    let records = document
        .get_mut("PatchList")
        .and_then(Value::as_array_mut)
        .ok_or("JsonPatch has no PatchList")?;
    let mut changes = Vec::new();
    let mut unknown = 0;
    for record in records {
        if record.get("Enabled").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        if let Some(change) = parse(&table, record) {
            changes.push(change);
        } else {
            unknown += 1;
        }
    }
    Ok((changes, unknown))
}

fn parse(table: &str, record: &mut Value) -> Option<Change> {
    let method_name = record.get("Method")?.as_str()?.to_owned();
    let method = match method_name.as_str() {
        "Override" | "Replace" => Method::Write,
        "Append" | "Insert" | "Add" => Method::Add,
        "Remove" | "Delete" => Method::Remove,
        _ => return None,
    };
    let query = record.get("Query")?.as_str()?.trim().to_owned();
    let (mut path, anchor) = parse_path(&query)?;
    if anchor && method != Method::Add {
        return None;
    }
    let Step::Field(root) = path.first()? else {
        return None;
    };
    let scope = (table.to_owned(), root.clone());
    let value = record
        .get_mut("Value")
        .map(Value::take)
        .unwrap_or(Value::Null);
    let mut target = query.clone();
    if method == Method::Add {
        let id = value
            .as_object()?
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("id"))?
            .1
            .as_str()?;
        if id.is_empty() {
            return None;
        }
        // An insert placement points to a neighbor. The row being added is
        // identified by Value.Id and belongs to the enclosing collection.
        if anchor {
            path.pop();
            target.truncate(query.rfind('[')?);
        }
        target.push_str(&format!("[Id={id}]"));
        path.push(Step::Selector("id".into(), id.to_owned()));
    }
    Some(Change {
        scope,
        target,
        method_name,
        value,
        method,
        path,
    })
}

fn parse_path(query: &str) -> Option<(Vec<Step>, bool)> {
    if query.len() > 4096 {
        return None;
    }
    let mut path = Vec::new();
    let mut remaining = query;
    let mut anchor = false;
    while !remaining.is_empty() {
        let boundary = remaining.find(['.', '[']).unwrap_or(remaining.len());
        let field = remaining[..boundary].trim();
        if !identifier(field) {
            return None;
        }
        path.push(Step::Field(field.to_owned()));
        remaining = &remaining[boundary..];
        while let Some(selectors) = remaining.strip_prefix('[') {
            let end = selectors.find(']')?;
            let selector = selectors[..end].trim();
            remaining = &selectors[end + 1..];
            if selector == "*" {
                path.push(Step::Any);
                continue;
            }
            let (raw_key, value) = selector.split_once('=')?;
            let raw_key = raw_key.trim();
            let key = raw_key
                .strip_prefix("B@")
                .or_else(|| raw_key.strip_prefix("A@"));
            if key.is_some() {
                if !remaining.is_empty() {
                    return None;
                }
                anchor = true;
            }
            let key = key.unwrap_or(raw_key);
            let value = value.trim();
            if !identifier(key) || value.is_empty() || value.contains(['[', '=', '*', '"', '\'']) {
                return None;
            }
            path.push(Step::Selector(
                if key.eq_ignore_ascii_case("id") {
                    "id"
                } else {
                    key
                }
                .to_owned(),
                value.to_owned(),
            ));
        }
        if remaining.is_empty() {
            break;
        }
        remaining = remaining.strip_prefix('.')?;
        if remaining.is_empty() {
            return None;
        }
    }
    (!path.is_empty()).then_some((path, anchor))
}

fn identifier(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
}

pub(super) fn overlaps(a: &Change, b: &Change) -> Option<ConflictLevel> {
    let mut uncertain = a.path.len() != b.path.len();
    for (left, right) in a.path.iter().zip(&b.path) {
        match (left, right) {
            (Step::Any, Step::Any | Step::Selector(..)) | (Step::Selector(..), Step::Any) => {
                uncertain = true
            }
            (Step::Selector(a_key, _), Step::Selector(b_key, _)) if a_key != b_key => {
                uncertain = true
            }
            _ if left == right => {}
            _ => return None,
        }
    }
    if uncertain {
        return Some(ConflictLevel::Overlap);
    }
    match (a.method, b.method) {
        (Method::Write, Method::Write) if a.value == b.value => None,
        (Method::Remove, Method::Remove) => Some(ConflictLevel::Overlap),
        _ => Some(ConflictLevel::Conflict),
    }
}

pub(super) fn evidence(change: &Change) -> String {
    if change.method == Method::Remove || change.value.is_null() {
        return change.method_name.clone();
    }
    let value = change.value.to_string();
    let (end, shortened) = value
        .char_indices()
        .nth(160)
        .map_or((value.len(), false), |(index, _)| (index, true));
    format!(
        "{} {}{}",
        change.method_name,
        &value[..end],
        if shortened { "…" } else { "" }
    )
}
