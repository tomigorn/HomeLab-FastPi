//! Problem reports for audiobooks (books-proxy /_hg/report/): a listener reports a broken book, admins set a status and reply. Report only, nothing is fixed automatically.
use serde_json::{json, Map, Value};
use std::path::Path;

pub const REASONS: [&str; 6] = ["chapters", "audio", "wrong-book", "metadata", "cover", "other"];
pub const STATUSES: [&str; 4] = ["open", "progress", "fixed", "wontfix"];
pub const DAILY: usize = 5;
pub const NOTE_MAX: usize = 1000;
pub const POSITION_MAX: usize = 20;
pub const REPLY_MAX: usize = 500;
const ITEM_MAX: usize = 64;

/// A refusal: HTTP status plus a short code the page turns into text.
#[derive(Debug, PartialEq)]
pub struct Refused(pub u16, pub Value);

fn refused(status: u16, code: &str) -> Refused {
    Refused(status, json!({"error": code}))
}

/// What the browser may send: the book id, reason, note, position. Everything about the book itself comes from ABS.
#[derive(Debug, PartialEq, Clone)]
pub struct Fields {
    pub reason: String,
    pub note: String,
    pub position: String,
}

#[derive(Debug, Default)]
pub struct Store {
    pub reports: Vec<Value>,
    /// user → timestamps of every report filed (deleting a report keeps its entry, so it still counts for the day)
    pub filed: Map<String, Value>,
    pub next: u64,
}

fn text(body: &Value, key: &str) -> Result<String, Refused> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(s.trim().to_string()),
        Some(_) => Err(refused(400, key)),
    }
}

pub fn item_id(body: &Value) -> Result<String, Refused> {
    let id = text(body, "item").map_err(|_| refused(400, "item"))?;
    let ok = !id.is_empty() && id.len() <= ITEM_MAX && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok { Ok(id) } else { Err(refused(400, "item")) }
}

pub fn fields(body: &Value) -> Result<Fields, Refused> {
    let reason = text(body, "reason").map_err(|_| refused(400, "reason"))?;
    if !REASONS.contains(&reason.as_str()) {
        return Err(refused(400, "reason"));
    }
    let note = text(body, "note")?;
    let position = text(body, "position")?;
    if reason == "other" && note.is_empty() {
        return Err(refused(400, "note-required"));
    }
    if note.chars().count() > NOTE_MAX {
        return Err(refused(400, "note-too-long"));
    }
    if position.chars().count() > POSITION_MAX {
        return Err(refused(400, "position-too-long"));
    }
    Ok(Fields { reason, note, position })
}

pub fn local_day(ts: f64) -> chrono::NaiveDate {
    chrono::DateTime::from_timestamp(ts as i64, 0).unwrap_or_default().with_timezone(&chrono_tz::Europe::Zurich).date_naive()
}

fn id_of(body: &Value) -> String {
    body.get("id").and_then(Value::as_str).unwrap_or("").to_string()
}

fn find<'a>(store: &'a mut Store, id: &str) -> Result<&'a mut Value, Refused> {
    store.reports.iter_mut().find(|r| r["id"] == id).ok_or_else(|| refused(404, "unknown"))
}

fn is_active(r: &Value) -> bool {
    matches!(r["status"].as_str(), Some("open" | "progress"))
}

pub fn create(store: &mut Store, user: &str, admin: bool, book: &Value, f: Fields, at: f64) -> Result<Value, Refused> {
    let item = book["id"].as_str().unwrap_or("");
    if let Some(open) = store.reports.iter().find(|r| r["item"] == item && is_active(r)) {
        return Err(Refused(409, json!({"error": "open", "existing": {"status": open["status"], "created": open["created"]}})));
    }
    let today = local_day(at);
    let mut times: Vec<f64> = store.filed.get(user).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    times.retain(|t| at - t < 2.0 * 86400.0);
    if !admin && times.iter().filter(|t| local_day(**t) == today).count() >= DAILY {
        return Err(refused(429, "limit"));
    }
    times.push(at);
    store.filed.insert(user.to_string(), json!(times));
    store.next += 1;
    let report = json!({
        "id": format!("r{}", store.next), "item": item, "title": book["title"], "author": book["author"], "library": book["library"],
        "user": user, "reason": f.reason, "note": f.note, "position": f.position, "status": "open", "reply": "",
        "created": at, "updated": at,
    });
    store.reports.push(report.clone());
    Ok(report)
}

pub fn list(store: &Store, user: &str, admin: bool) -> Vec<Value> {
    let mut out: Vec<Value> = store.reports.iter().filter(|r| admin || r["user"] == user).cloned().collect();
    out.sort_by(|a, b| b["created"].as_f64().unwrap_or(0.0).total_cmp(&a["created"].as_f64().unwrap_or(0.0)));
    out
}

pub fn set_status(store: &mut Store, admin: bool, body: &Value, at: f64) -> Result<Value, Refused> {
    if !admin {
        return Err(refused(403, "admin"));
    }
    let status = text(body, "status").map_err(|_| refused(400, "status"))?;
    if !STATUSES.contains(&status.as_str()) {
        return Err(refused(400, "status"));
    }
    let reply = text(body, "reply").map_err(|_| refused(400, "reply"))?;
    if reply.chars().count() > REPLY_MAX {
        return Err(refused(400, "reply-too-long"));
    }
    let r = find(store, &id_of(body))?;
    r["status"] = json!(status);
    r["reply"] = json!(reply);
    r["updated"] = json!(at);
    Ok(r.clone())
}

fn own_open<'a>(store: &'a mut Store, user: &str, body: &Value) -> Result<&'a mut Value, Refused> {
    let r = find(store, &id_of(body))?;
    if r["user"] != user {
        return Err(refused(403, "owner"));
    }
    if r["status"] != "open" {
        return Err(refused(409, "locked"));
    }
    Ok(r)
}

pub fn edit(store: &mut Store, user: &str, body: &Value, at: f64) -> Result<Value, Refused> {
    own_open(store, user, body)?;
    let f = fields(body)?;
    let r = own_open(store, user, body)?;
    r["reason"] = json!(f.reason);
    r["note"] = json!(f.note);
    r["position"] = json!(f.position);
    r["updated"] = json!(at);
    Ok(r.clone())
}

pub fn delete(store: &mut Store, user: &str, body: &Value) -> Result<(), Refused> {
    own_open(store, user, body)?;
    let id = id_of(body);
    store.reports.retain(|r| r["id"] != id.as_str());
    Ok(())
}

/// A missing file is an empty store; an unreadable one is an error, so it is never overwritten.
pub fn load(path: &Path) -> Result<Store, String> {
    let raw = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    let reports = v.get("reports").and_then(Value::as_array).cloned().ok_or_else(|| format!("{}: no reports list", path.display()))?;
    let filed = v.get("filed").and_then(Value::as_object).cloned().unwrap_or_default();
    let next = v.get("next").and_then(Value::as_u64).unwrap_or(reports.len() as u64);
    Ok(Store { reports, filed, next })
}

pub fn save(path: &Path, store: &Store) -> std::io::Result<()> {
    let v = json!({"next": store.next, "reports": store.reports, "filed": store.filed});
    crate::util::write_atomic(path, &serde_json::to_string_pretty(&v).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-23 10:00 in Zurich (UTC+1)
    const T: f64 = 1798016400.0;
    const DAY: f64 = 86400.0;

    fn book(id: &str) -> Value {
        json!({"id": id, "title": format!("Title {id}"), "author": "Jane Doe", "library": "[EN] Audiobooks"})
    }

    fn f(reason: &str, note: &str) -> Fields {
        Fields { reason: reason.into(), note: note.into(), position: String::new() }
    }

    fn code(r: Result<impl std::fmt::Debug, Refused>) -> (u16, String) {
        let e = r.expect_err("should be refused");
        (e.0, e.1["error"].as_str().unwrap_or("").to_string())
    }

    #[test]
    fn valid_report_is_stored_open() {
        let mut s = Store::default();
        let fl = Fields { reason: "audio".into(), note: "cuts out".into(), position: "ch 3, 12:40".into() };
        let r = create(&mut s, "jane", false, &book("li_1"), fl, T).unwrap();
        assert_eq!(r["status"], "open");
        assert_eq!(r["user"], "jane");
        assert_eq!(r["item"], "li_1");
        assert_eq!(r["title"], "Title li_1");
        assert_eq!(r["author"], "Jane Doe");
        assert_eq!(r["library"], "[EN] Audiobooks");
        assert_eq!(r["reason"], "audio");
        assert_eq!(r["note"], "cuts out");
        assert_eq!(r["position"], "ch 3, 12:40");
        assert_eq!(r["created"], T);
        assert_eq!(r["reply"], "");
        assert!(r["id"].as_str().is_some_and(|id| !id.is_empty()));
        assert_eq!(s.reports.len(), 1);
        let r2 = create(&mut s, "jane", false, &book("li_2"), f("cover", ""), T + 1.0).unwrap();
        assert_ne!(r["id"], r2["id"]);
    }

    #[test]
    fn input_rules() {
        let ok = |b: Value| fields(&b);
        assert_eq!(ok(json!({"reason": "cover"})).unwrap(), f("cover", ""));
        for reason in REASONS.iter().filter(|r| **r != "other") {
            assert!(ok(json!({"reason": reason})).is_ok(), "{reason}");
        }
        assert_eq!(code(ok(json!({"reason": "boring"}))), (400, "reason".into()));
        assert_eq!(code(ok(json!({}))), (400, "reason".into()));
        assert_eq!(code(ok(json!({"reason": "other"}))), (400, "note-required".into()));
        assert_eq!(code(ok(json!({"reason": "other", "note": "  \n "}))), (400, "note-required".into()));
        assert!(ok(json!({"reason": "other", "note": "x"})).is_ok());
        assert!(ok(json!({"reason": "audio", "note": "é".repeat(NOTE_MAX)})).is_ok());
        assert_eq!(code(ok(json!({"reason": "audio", "note": "a".repeat(NOTE_MAX + 1)}))), (400, "note-too-long".into()));
        assert!(ok(json!({"reason": "audio", "position": "p".repeat(POSITION_MAX)})).is_ok());
        assert_eq!(code(ok(json!({"reason": "audio", "position": "p".repeat(POSITION_MAX + 1)}))), (400, "position-too-long".into()));
        assert_eq!(code(ok(json!({"reason": "audio", "note": 5}))), (400, "note".into()));
        assert_eq!(code(item_id(&json!({}))), (400, "item".into()));
        assert_eq!(code(item_id(&json!({"item": ""}))), (400, "item".into()));
        assert_eq!(code(item_id(&json!({"item": "../x"}))), (400, "item".into()));
        assert_eq!(code(item_id(&json!({"item": "x".repeat(ITEM_MAX + 1)}))), (400, "item".into()));
        assert_eq!(item_id(&json!({"item": "li_abc-123"})).unwrap(), "li_abc-123");
    }

    #[test]
    fn local_days_are_zurich() {
        // 2026-12-23 23:30 Zurich = 22:30 UTC: still the 23rd
        assert_eq!(local_day(1798065000.0).to_string(), "2026-12-23");
        // 2026-12-24 00:30 Zurich = 2026-12-23 23:30 UTC: already the 24th
        assert_eq!(local_day(1798068600.0).to_string(), "2026-12-24");
    }

    #[test]
    fn five_per_local_day_deleted_still_count_admins_unlimited() {
        let mut s = Store::default();
        for i in 0..DAILY {
            create(&mut s, "jane", false, &book(&format!("b{i}")), f("cover", ""), T + i as f64).unwrap();
        }
        assert_eq!(code(create(&mut s, "jane", false, &book("b9"), f("cover", ""), T + 10.0)), (429, "limit".into()));
        let first = s.reports[0]["id"].as_str().unwrap().to_string();
        delete(&mut s, "jane", &json!({"id": first})).unwrap();
        assert_eq!(code(create(&mut s, "jane", false, &book("b9"), f("cover", ""), T + 11.0)), (429, "limit".into()));
        assert!(create(&mut s, "bob", false, &book("b9"), f("cover", ""), T + 12.0).is_ok());
        assert!(create(&mut s, "jane", false, &book("b10"), f("cover", ""), T + DAY).is_ok());
        let mut a = Store::default();
        for i in 0..DAILY + 3 {
            assert!(create(&mut a, "boss", true, &book(&format!("b{i}")), f("cover", ""), T).is_ok());
        }
    }

    #[test]
    fn one_open_report_per_book() {
        let mut s = Store::default();
        let r = create(&mut s, "jane", false, &book("li_1"), f("cover", ""), T).unwrap();
        let e = create(&mut s, "bob", false, &book("li_1"), f("audio", ""), T + 5.0).expect_err("duplicate");
        assert_eq!(e.0, 409);
        assert_eq!(e.1["error"], "open");
        assert_eq!(e.1["existing"]["status"], "open");
        assert_eq!(e.1["existing"]["created"], T);
        set_status(&mut s, true, &json!({"id": r["id"], "status": "progress", "reply": ""}), T + 6.0).unwrap();
        assert_eq!(code(create(&mut s, "bob", false, &book("li_1"), f("audio", ""), T + 7.0)), (409, "open".into()));
        set_status(&mut s, true, &json!({"id": r["id"], "status": "fixed", "reply": "new cover"}), T + 8.0).unwrap();
        assert!(create(&mut s, "bob", false, &book("li_1"), f("audio", ""), T + 9.0).is_ok());
    }

    #[test]
    fn own_list_for_users_all_for_admins_newest_first() {
        let mut s = Store::default();
        create(&mut s, "jane", false, &book("a"), f("cover", ""), T).unwrap();
        create(&mut s, "bob", false, &book("b"), f("cover", ""), T + 1.0).unwrap();
        create(&mut s, "jane", false, &book("c"), f("cover", ""), T + 2.0).unwrap();
        let jane: Vec<_> = list(&s, "jane", false).iter().map(|r| r["item"].as_str().unwrap().to_string()).collect();
        assert_eq!(jane, ["c", "a"]);
        assert_eq!(list(&s, "carol", false).len(), 0);
        let all: Vec<_> = list(&s, "boss", true).iter().map(|r| r["item"].as_str().unwrap().to_string()).collect();
        assert_eq!(all, ["c", "b", "a"]);
    }

    #[test]
    fn status_only_by_admins_with_a_short_reply() {
        let mut s = Store::default();
        let r = create(&mut s, "jane", false, &book("a"), f("cover", ""), T).unwrap();
        let id = r["id"].clone();
        assert_eq!(code(set_status(&mut s, false, &json!({"id": id, "status": "fixed", "reply": ""}), T)), (403, "admin".into()));
        assert_eq!(code(set_status(&mut s, true, &json!({"id": id, "status": "done", "reply": ""}), T)), (400, "status".into()));
        assert_eq!(code(set_status(&mut s, true, &json!({"id": id, "status": "fixed", "reply": "r".repeat(REPLY_MAX + 1)}), T)), (400, "reply-too-long".into()));
        assert_eq!(code(set_status(&mut s, true, &json!({"id": "nope", "status": "fixed", "reply": ""}), T)), (404, "unknown".into()));
        let done = set_status(&mut s, true, &json!({"id": id, "status": "fixed", "reply": "New cover is in"}), T + 60.0).unwrap();
        assert_eq!((done["status"].as_str(), done["reply"].as_str()), (Some("fixed"), Some("New cover is in")));
        let mine = &list(&s, "jane", false)[0];
        assert_eq!((mine["status"].as_str(), mine["reply"].as_str()), (Some("fixed"), Some("New cover is in")));
    }

    #[test]
    fn reporter_edits_and_deletes_only_while_open() {
        let mut s = Store::default();
        let r = create(&mut s, "jane", false, &book("a"), f("cover", ""), T).unwrap();
        let id = r["id"].clone();
        let edited = edit(&mut s, "jane", &json!({"id": id, "reason": "metadata", "note": "wrong year"}), T + 1.0).unwrap();
        assert_eq!((edited["reason"].as_str(), edited["note"].as_str()), (Some("metadata"), Some("wrong year")));
        assert_eq!(code(edit(&mut s, "jane", &json!({"id": id, "reason": "other"}), T)), (400, "note-required".into()));
        assert_eq!(code(edit(&mut s, "bob", &json!({"id": id, "reason": "cover"}), T)), (403, "owner".into()));
        assert_eq!(code(edit(&mut s, "boss", &json!({"id": id, "reason": "cover"}), T)), (403, "owner".into()));
        assert_eq!(code(delete(&mut s, "bob", &json!({"id": id}))), (403, "owner".into()));
        assert_eq!(code(delete(&mut s, "jane", &json!({"id": "nope"}))), (404, "unknown".into()));
        set_status(&mut s, true, &json!({"id": id, "status": "progress", "reply": ""}), T + 2.0).unwrap();
        assert_eq!(code(edit(&mut s, "jane", &json!({"id": id, "reason": "cover"}), T)), (409, "locked".into()));
        assert_eq!(code(delete(&mut s, "jane", &json!({"id": id}))), (409, "locked".into()));
        set_status(&mut s, true, &json!({"id": id, "status": "open", "reply": ""}), T + 3.0).unwrap();
        assert!(edit(&mut s, "jane", &json!({"id": id, "reason": "cover"}), T + 4.0).is_ok());
        delete(&mut s, "jane", &json!({"id": id})).unwrap();
        assert!(s.reports.is_empty());
    }

    #[test]
    fn file_round_trip_and_corrupt_file_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("reports-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("reports.json");
        let _ = std::fs::remove_file(&p);
        assert!(load(&p).unwrap().reports.is_empty());
        let mut s = Store::default();
        create(&mut s, "jane", false, &book("a"), f("cover", ""), T).unwrap();
        save(&p, &s).unwrap();
        assert!(!dir.join("reports.tmp").exists());
        let back = load(&p).unwrap();
        assert_eq!(back.reports, s.reports);
        assert_eq!(back.filed, s.filed);
        std::fs::write(&p, "{not json").unwrap();
        assert!(load(&p).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{not json");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
