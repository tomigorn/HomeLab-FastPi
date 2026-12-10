use crate::time::parse_date;
use crate::{Res, truthy};
use jiff::civil::Date;
use serde_json::{Value, json};
use std::path::Path;

const YELLOW_DAYS: i64 = 30;
const ORANGE_DAYS: i64 = 7;
const RED_DAYS: i64 = 0;
const BAR: &str = "books";

/// A subscription before levels: from limits.toml `[[subscriptions]]` or the Due-Dates list.
#[derive(Clone, Debug, PartialEq)]
pub struct Sub {
    pub name: Value,
    pub kind: Value,
    pub lifetime: bool,
    pub expires: Option<Date>,
}

pub fn subscriptions(subs: &[Sub], today: Date) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for s in subs {
        if s.lifetime {
            out.push(json!({"name": s.name, "kind": s.kind, "lifetime": true, "expires": null, "daysLeft": null, "expired": false, "level": "ok"}));
            continue;
        }
        let Some(expires) = s.expires else {
            return Err(format!(
                "subscription {}: needs expires = YYYY-MM-DD or lifetime = true",
                s.name
            ));
        };
        let left = i64::from(today.until(expires).map_err(|e| e.to_string())?.get_days());
        let level = if left <= RED_DAYS {
            "full"
        } else if left <= ORANGE_DAYS {
            "orange"
        } else if left <= YELLOW_DAYS {
            "yellow"
        } else {
            "ok"
        };
        out.push(json!({"name": s.name, "kind": s.kind, "lifetime": false, "expires": expires.to_string(), "daysLeft": left,
                        "expired": left < 0, "level": level}));
    }
    Ok(out)
}

/// Python `"books" in show` for a list, a string (substring) or an object (key); None = TypeError.
fn shown(show: &Value) -> Option<bool> {
    match show {
        Value::Array(a) => Some(a.iter().any(|v| v == BAR)),
        Value::String(s) => Some(s.contains(BAR)),
        Value::Object(o) => Some(o.contains_key(BAR)),
        _ => None,
    }
}

/// Entries of Due-Dates' due-dates.json shown on this bar; None when the list is unreadable.
pub fn due_subscriptions(path: &Path) -> Option<Vec<Sub>> {
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let mut out = Vec::new();
    for i in doc.get("items")?.as_array()? {
        let i = i.as_object()?;
        if !shown(i.get("show").unwrap_or(&Value::Array(vec![])))? {
            continue;
        }
        let mut s = Sub {
            name: i.get("title")?.clone(),
            kind: i.get("category").cloned().unwrap_or(Value::Null),
            lifetime: false,
            expires: None,
        };
        if i.get("lifetime").is_some_and(truthy) {
            s.lifetime = true;
        } else if let Some(d) = i.get("date").filter(|d| truthy(d)) {
            s.expires = Some(parse_date(d.as_str()?)?);
        } else {
            continue;
        }
        out.push(s);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use jiff::civil::date;
    use serde_json::json;

    const TODAY: Date = date(2026, 10, 28);

    fn sub(name: &str, kind: Option<&str>, lifetime: bool, expires: Option<Date>) -> Sub {
        Sub {
            name: name.into(),
            kind: kind.map_or(Value::Null, Value::from),
            lifetime,
            expires,
        }
    }

    #[test]
    fn test_own_date_and_levels() {
        let out = subscriptions(
            &[sub(
                "MAM VIP",
                Some("indexer"),
                false,
                Some(date(2026, 11, 2)),
            )],
            TODAY,
        )
        .unwrap();
        assert_eq!(
            (&out[0]["daysLeft"], &out[0]["level"], &out[0]["expires"]),
            (&json!(5), &json!("orange"), &json!("2026-11-02"))
        );
    }

    #[test]
    fn test_lifetime() {
        let out = subscriptions(&[sub("X", None, true, None)], TODAY).unwrap();
        assert_eq!(
            (&out[0]["lifetime"], &out[0]["level"], &out[0]["daysLeft"]),
            (&json!(true), &json!("ok"), &Value::Null)
        );
    }

    #[test]
    fn test_bad_entry_is_an_error() {
        assert!(subscriptions(&[sub("Z", None, false, None)], TODAY).is_err());
    }

    #[test]
    fn test_due_dates_list_entries_for_the_books_bar() {
        let items = json!([
            {"id": "p", "title": "ProtonVPN Plus", "kind": "subscription", "category": "VPN", "date": "2027-06-15", "lifetime": false, "show": ["seerr", "books"]},
            {"id": "m", "title": "MAM VIP", "kind": "subscription", "category": "MyAnonamouse class", "date": "2027-01-27", "lifetime": false, "show": ["books"]},
            {"id": "l", "title": "Forever", "kind": "subscription", "category": "x", "date": null, "lifetime": true, "show": ["books"]},
            {"id": "e", "title": "Eweka", "kind": "subscription", "category": "Usenet provider", "date": "2028-02-19", "lifetime": false, "show": ["seerr"]},
        ]);
        let d = TempDir::new("due");
        let p = d.0.join("due-dates.json");
        std::fs::write(
            &p,
            json!({"version": 1, "generated": "2026-10-28T10:00:00Z", "items": items}).to_string(),
        )
        .unwrap();
        assert_eq!(
            due_subscriptions(&p),
            Some(vec![
                sub(
                    "ProtonVPN Plus",
                    Some("VPN"),
                    false,
                    Some(date(2027, 6, 15))
                ),
                sub(
                    "MAM VIP",
                    Some("MyAnonamouse class"),
                    false,
                    Some(date(2027, 1, 27))
                ),
                sub("Forever", Some("x"), true, None),
            ])
        );
        assert_eq!(due_subscriptions(&d.0.join("missing.json")), None);
        std::fs::write(&p, "garbage").unwrap();
        assert_eq!(due_subscriptions(&p), None);
    }
}
