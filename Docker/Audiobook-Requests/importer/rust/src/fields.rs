//! Per-item metadata state: a fingerprint of every field as the importer last left it in Audiobookshelf, so a later pass never overwrites a hand edit.
use crate::util::{str_of, write_atomic, Result};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const FIELDS: [&str; 14] =
    ["title", "subtitle", "authors", "narrators", "series", "publishedYear", "publisher", "language", "genres", "tags", "description", "isbn", "asin", "cover"];

fn names(v: Option<&Value>) -> Value {
    let list: Vec<Value> = v
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| match x {
            Value::String(s) => Some(s.trim().to_string()),
            other => str_of(other.get("name")).map(|s| s.trim().to_string()),
        })
        .filter(|s| !s.is_empty())
        .map(Value::String)
        .collect();
    Value::Array(list)
}

fn series(v: Option<&Value>) -> Value {
    let list: Vec<Value> = v
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let name = str_of(s.get("name")).map(str::trim).filter(|n| !n.is_empty())?;
            Some(json!(match s.get("sequence").and_then(|q| q.as_str().map(String::from).or_else(|| q.as_number().map(|n| n.to_string()))) {
                Some(seq) if !seq.trim().is_empty() => format!("{name} #{}", seq.trim()),
                _ => name.to_string(),
            }))
        })
        .collect();
    Value::Array(list)
}

fn text(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => json!(s.trim()),
        Some(Value::Number(n)) => json!(n.to_string()),
        _ => json!(""),
    }
}

/// The comparable value of each field of an ABS item (`GET /api/items/<id>?expanded=1`); `cover` is the caller's cover stamp.
pub fn snapshot(item: &Value, cover: &str) -> Map<String, Value> {
    let m = item.pointer("/media/metadata").unwrap_or(&Value::Null);
    let mut out = Map::new();
    for f in FIELDS {
        let v = match f {
            "authors" | "narrators" | "genres" => names(m.get(f)),
            "tags" => names(item.pointer("/media/tags")),
            "series" => series(m.get("series")),
            "cover" => json!(cover),
            _ => text(m.get(f)),
        };
        out.insert(f.to_string(), v);
    }
    out
}

/// FNV-1a 64 of the value's JSON: enough to notice a change, short enough to keep for every item.
pub fn fingerprint(v: &Value) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in v.to_string().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

pub fn fingerprints(snap: &Map<String, Value>) -> Map<String, Value> {
    snap.iter().map(|(k, v)| (k.clone(), json!(fingerprint(v)))).collect()
}

pub fn is_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// empty in ABS, the new source has a value
    pub fill: Vec<String>,
    /// unchanged since our last write, the new source differs
    pub replace: Vec<String>,
    /// differs from the new source but was changed by hand after our last write, or never written by us: left alone
    pub kept: Vec<String>,
}

impl Plan {
    pub fn writes(&self) -> Vec<String> {
        self.fill.iter().chain(&self.replace).cloned().collect()
    }
}

/// What a new source may change: an empty field is filled; a field still as we last left it is replaced; any other field
/// (changed by hand since, or never written by us) is kept. A source never clears a field.
pub fn plan(current: &Map<String, Value>, last: Option<&Map<String, Value>>, proposed: &Map<String, Value>) -> Plan {
    let mut p = Plan::default();
    for f in FIELDS {
        let Some(new) = proposed.get(f).filter(|v| !is_empty(v)) else { continue };
        let now = current.get(f).unwrap_or(&Value::Null);
        if now == new {
            continue;
        }
        if is_empty(now) {
            p.fill.push(f.to_string());
        } else if last.and_then(|l| str_of(l.get(f))) == Some(fingerprint(now).as_str()) {
            p.replace.push(f.to_string());
        } else {
            p.kept.push(f.to_string());
        }
    }
    p
}

/// `data/metadata.json`: {"items": {item id: {"at", "source", "fields": {field: fingerprint}}}, "authors": {author id: {...}}}.
pub fn load_state(path: &Path) -> Result<Map<String, Value>> {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text)? {
            Value::Object(o) => Ok(o),
            _ => Err(format!("{} is not a JSON object", path.display()).into()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e.into()),
    }
}

pub fn save_state(path: &Path, state: &Map<String, Value>) -> Result<()> {
    write_atomic(path, &serde_json::to_string(state)?)?;
    Ok(())
}

pub fn record_item(state: &mut Map<String, Value>, id: &str, snap: &Map<String, Value>, source: &str, at: f64) {
    let items = state.entry("items").or_insert_with(|| json!({}));
    if let Some(o) = items.as_object_mut() {
        o.insert(id.to_string(), json!({"at": at, "source": source, "fields": fingerprints(snap)}));
    }
}

/// Records only the fields this pass wrote (`Some(list)`), keeping the other fingerprints; `None` = every field (a first match).
pub fn record_fields(state: &mut Map<String, Value>, id: &str, snap: &Map<String, Value>, only: Option<&[String]>, source: &str, at: f64) {
    let Some(only) = only else { return record_item(state, id, snap, source, at) };
    let mut fps = last_fields(state, id).cloned().unwrap_or_default();
    for f in only {
        if let Some(v) = snap.get(f) {
            fps.insert(f.clone(), json!(fingerprint(v)));
        }
    }
    let items = state.entry("items").or_insert_with(|| json!({}));
    if let Some(o) = items.as_object_mut() {
        o.insert(id.to_string(), json!({"at": at, "source": source, "fields": fps}));
    }
}

/// Read-modify-write of `data/metadata.json` under an exclusive lock (`metadata.json.lock`); an unreadable file is an error, never an empty state.
pub fn with_state<T>(path: &Path, f: impl FnOnce(&mut Map<String, Value>) -> T) -> Result<T> {
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path.with_extension("json.lock"))?;
    lock.lock()?;
    let mut state = load_state(path)?;
    let out = f(&mut state);
    save_state(path, &state)?;
    Ok(out)
}

pub fn last_fields<'a>(state: &'a Map<String, Value>, id: &str) -> Option<&'a Map<String, Value>> {
    state.get("items")?.get(id)?.get("fields")?.as_object()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Value {
        json!({"id": "li1", "media": {"tags": ["Fantasy", " Epic "], "metadata": {
            "title": "The Final Empire", "subtitle": null, "authors": [{"id": "a1", "name": "Brandon Sanderson"}], "narrators": ["Michael Kramer"],
            "series": [{"id": "s1", "name": "Mistborn", "sequence": "1"}, {"id": "s2", "name": "Cosmere", "sequence": null}],
            "publishedYear": "2006", "publisher": "Macmillan Audio", "language": "English", "genres": ["Science Fiction & Fantasy"],
            "description": "<p>Ash falls.</p>", "isbn": null, "asin": "B002UZMLXM"}}})
    }

    fn m(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn snapshot_reads_every_field() {
        let s = snapshot(&item(), "/audiobooks/EN/x/cover.jpg|100|5");
        assert_eq!(s.len(), FIELDS.len());
        assert_eq!(s["authors"], json!(["Brandon Sanderson"]));
        assert_eq!(s["narrators"], json!(["Michael Kramer"]));
        assert_eq!(s["series"], json!(["Mistborn #1", "Cosmere"]));
        assert_eq!(s["tags"], json!(["Fantasy", "Epic"]));
        assert_eq!((s["subtitle"].clone(), s["isbn"].clone(), s["publishedYear"].clone()), (json!(""), json!(""), json!("2006")));
        assert_eq!(s["cover"], "/audiobooks/EN/x/cover.jpg|100|5");
        assert_eq!(snapshot(&json!({}), "")["authors"], json!([]));
    }

    #[test]
    fn fingerprint_changes_with_the_value() {
        assert_eq!(fingerprint(&json!("a")), fingerprint(&json!("a")));
        assert_ne!(fingerprint(&json!("a")), fingerprint(&json!("b")));
        assert_ne!(fingerprint(&json!(["a", "b"])), fingerprint(&json!(["b", "a"])));
        assert_eq!(fingerprint(&json!("x")).len(), 16);
    }

    #[test]
    fn never_matched_fills_empty_fields_only() {
        let current = m(json!({"title": "The Final Empire", "subtitle": "", "publisher": "Tor", "genres": [], "year": ""}));
        let proposed = m(json!({"title": "The Final Empire", "subtitle": "Mistborn, Book 1", "publisher": "Macmillan Audio", "genres": ["Fantasy"], "isbn": ""}));
        let p = plan(&current, None, &proposed);
        assert_eq!(p.fill, ["subtitle", "genres"]);
        assert!(p.replace.is_empty());
        assert_eq!(p.kept, ["publisher"]);
    }

    #[test]
    fn hand_edits_after_the_last_match_are_kept() {
        let at_match = m(json!({"title": "The Final Empire", "publisher": "Macmillan Audio", "description": "old", "cover": "c|1|1"}));
        let last = fingerprints(&at_match);
        let current = m(json!({"title": "Mistborn 1", "publisher": "Macmillan Audio", "description": "old", "cover": "c|2|9"}));
        let proposed = m(json!({"title": "The Final Empire: Mistborn", "publisher": "Tor", "description": "new", "cover": "s|3|3"}));
        let p = plan(&current, Some(&last), &proposed);
        assert_eq!(p.replace, ["publisher", "description"]);
        assert_eq!(p.kept, ["title", "cover"]);
        assert_eq!(p.writes(), ["publisher", "description"]);
    }

    #[test]
    fn a_source_never_clears_and_equal_values_are_no_change() {
        let current = m(json!({"title": "T", "subtitle": "S", "narrators": ["N"]}));
        let last = fingerprints(&current);
        let p = plan(&current, Some(&last), &m(json!({"title": "T", "subtitle": "", "narrators": []})));
        assert_eq!(p, Plan::default());
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("importer-fields-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unreadable_state_is_an_error_and_stays_untouched() {
        let dir = tmp("broken");
        let path = dir.join("metadata.json");
        for broken in ["{\"items\": {", "[1, 2]", "\"text\""] {
            std::fs::write(&path, broken).unwrap();
            assert!(with_state(&path, |s| s.insert("x".into(), json!(1))).is_err(), "{broken}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn concurrent_writers_lose_nothing() {
        let dir = tmp("lock");
        let path = dir.join("metadata.json");
        let workers: Vec<_> = (0..4)
            .map(|w| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for i in 0..25 {
                        with_state(&path, |s| {
                            let n = s.get("n").and_then(Value::as_u64).unwrap_or(0);
                            std::thread::yield_now();
                            s.insert("n".into(), json!(n + 1));
                            s.insert(format!("w{w}-{i}"), json!(true));
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for w in workers {
            w.join().unwrap();
        }
        let state = load_state(&path).unwrap();
        assert_eq!(state["n"], json!(100));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_pass_re_fingerprints_only_what_it_wrote() {
        let mut state = Map::new();
        let first = m(json!({"title": "T", "narrators": ["Edition Narrator"], "cover": "c|1|1"}));
        record_fields(&mut state, "li", &first, None, "audible match after import", 1.0);
        let now = m(json!({"title": "T", "narrators": ["Jill Tanner"], "cover": "s|2|2"}));
        record_fields(&mut state, "li", &now, Some(&["cover".to_string()]), "series cover", 2.0);
        let last = last_fields(&state, "li").unwrap();
        assert_eq!(last["narrators"], json!(fingerprint(&json!(["Edition Narrator"]))), "the hand edit stays a hand edit");
        assert_eq!(last["cover"], json!(fingerprint(&json!("s|2|2"))));
        assert_eq!(state["items"]["li"]["source"], "series cover");
    }

    #[test]
    fn state_round_trip() {
        let mut state = Map::new();
        let snap = snapshot(&item(), "c");
        record_item(&mut state, "li1", &snap, "audible:B002UZMLXM", 5.0);
        let last = last_fields(&state, "li1").unwrap();
        assert_eq!(last["title"], json!(fingerprint(&json!("The Final Empire"))));
        assert_eq!(state["items"]["li1"]["source"], "audible:B002UZMLXM");
        assert!(last_fields(&state, "nope").is_none());
        let dir = std::env::temp_dir().join(format!("importer-fields-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("metadata.json");
        save_state(&path, &state).unwrap();
        assert_eq!(load_state(&path).unwrap(), state);
        assert!(load_state(&dir.join("missing.json")).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
