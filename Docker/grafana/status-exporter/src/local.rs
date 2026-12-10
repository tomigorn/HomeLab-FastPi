use crate::common::{Res, esc, iso_date, local_midnight, py_str, truthy, ts, write_atomic};
use jiff::civil::Date;
use serde_json::Value;
use std::path::Path;

pub fn subscription_lines(due_json: &str) -> Res<String> {
    let data: Value = serde_json::from_str(due_json).map_err(|e| e.to_string())?;
    let items = data
        .get("items")
        .ok_or("'items'")?
        .as_array()
        .ok_or("items must be a list")?;
    // One series per label set (node-exporter rejects the whole file on a duplicate); the earliest expiry wins.
    let mut lifetime: Vec<String> = vec![];
    let mut expiry: Vec<(String, Date)> = vec![];
    for s in items {
        let kind = s.get("kind").and_then(Value::as_str);
        let manual = s.get("source").and_then(Value::as_str) == Some("manual");
        if !matches!(kind, Some("subscription" | "ddns")) && !(kind == Some("domain") && manual) {
            continue;
        }
        let title = py_str(s.get("title").ok_or("'title'")?);
        let category = s.get("category").map_or(String::new(), py_str);
        let lab = format!("name=\"{}\",kind=\"{}\"", esc(&title), esc(&category));
        if truthy(s.get("lifetime")) {
            if !lifetime.contains(&lab) {
                lifetime.push(lab);
            }
        } else if truthy(s.get("date")) {
            let d = iso_date(s["date"].as_str().ok_or("date must be a string")?)?;
            match expiry.iter_mut().find(|(l, _)| *l == lab) {
                Some((_, e)) => *e = (*e).min(d),
                None => expiry.push((lab, d)),
            }
        }
    }
    let mut out: Vec<String> = lifetime
        .iter()
        .map(|lab| format!("subscription_lifetime{{{lab}}} 1"))
        .collect();
    out.extend(expiry.iter().map(|(lab, d)| {
        format!(
            "subscription_expiry_timestamp_seconds{{{lab}}} {}",
            local_midnight(*d)
        )
    }));
    let generated = data.get("generated").ok_or("'generated'")?;
    let generated = ts(generated.as_str().ok_or("generated must be a string")?)?;
    out.push(format!(
        "subscription_list_updated_timestamp_seconds {generated}"
    ));
    Ok(out.join("\n") + "\n")
}

pub fn indexer_lines(usage: &Value, host: &str) -> Res<String> {
    let h = format!("host=\"{}\"", esc(host));
    let mut out = vec![];
    let indexers: &[Value] = match usage.get("indexers") {
        None => &[],
        Some(v) => v.as_array().ok_or("indexers must be a list")?,
    };
    for ix in indexers {
        for kind in ["searches", "downloads"] {
            let Some(q) = ix.get(kind).filter(|q| q.is_object()) else {
                continue;
            };
            let Some(used) = q.get("used").filter(|u| !u.is_null()) else {
                continue;
            };
            let name = py_str(ix.get("name").ok_or("'name'")?);
            let lab = format!("{h},indexer=\"{}\",kind=\"{kind}\"", esc(&name));
            out.push(format!("indexer_used{{{lab}}} {}", py_str(used)));
            if let Some(limit) = q.get("limit").filter(|l| !l.is_null()) {
                out.push(format!("indexer_limit{{{lab}}} {}", py_str(limit)));
            }
        }
    }
    out.push(format!(
        "indexer_bar_ok{{{h}}} {}",
        u8::from(truthy(usage.get("ok")))
    ));
    if truthy(usage.get("generated")) {
        let generated = usage["generated"]
            .as_str()
            .ok_or("generated must be a string")?;
        out.push(format!(
            "indexer_bar_generated_timestamp_seconds{{{h}}} {}",
            ts(generated)?
        ));
    }
    Ok(out.join("\n") + "\n")
}

pub fn run_subscriptions(due_json: &Path, textfiles: &Path) -> Res<i32> {
    let text = read(due_json)?;
    write_atomic(
        &textfiles.join("status_subscriptions.prom"),
        &subscription_lines(&text)?,
    )
    .map_err(|e| e.to_string())?;
    Ok(0)
}

pub fn run_indexers(usage: &Path, textfiles: &Path) -> Res<i32> {
    let usage: Value = serde_json::from_str(&read(usage)?).map_err(|e| e.to_string())?;
    if !usage.is_object() {
        return Err("usage.json is not a JSON object".into());
    }
    let text = indexer_lines(&usage, "fastpi")?;
    write_atomic(&textfiles.join("status_indexers_fastpi.prom"), &text)
        .map_err(|e| e.to_string())?;
    Ok(0)
}

fn read(path: &Path) -> Res<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn midnight(y: i16, m: i8, d: i8) -> i64 {
        local_midnight(Date::new(y, m, d).unwrap())
    }

    mod subscriptions {
        use super::*;

        fn due(id: &str, title: &str, kind: &str, date: Option<&str>, category: &str) -> Value {
            due_with(id, title, kind, date, category, "manual")
        }

        fn due_with(
            id: &str,
            title: &str,
            kind: &str,
            date: Option<&str>,
            category: &str,
            source: &str,
        ) -> Value {
            json!({"id": id, "title": title, "kind": kind, "category": category, "date": date,
                   "lifetime": date.is_none() && kind == "subscription",
                   "source": source, "lead": [30, 7, 0], "alert": "telegram", "show": []})
        }

        fn items() -> Vec<Value> {
            let mut noip = due(
                "noip",
                "a.ddns.net",
                "ddns",
                Some("2026-12-10"),
                "No-IP hostname",
            );
            noip["confirmed"] = json!("2026-11-10");
            vec![
                due(
                    "ew",
                    "Eweka",
                    "subscription",
                    Some("2026-11-18"),
                    "Usenet provider",
                ),
                due("geek", "NZBgeek", "subscription", None, "indexer"),
                due(
                    "mam",
                    "MAM VIP",
                    "subscription",
                    Some("2027-01-27"),
                    "MyAnonamouse class",
                ),
                due(
                    "dom",
                    "holy-grail.ch",
                    "domain",
                    Some("2027-02-17"),
                    "domain, GoDaddy (DNS Cloudflare)",
                ),
                due_with(
                    "ann",
                    "other.ch",
                    "domain",
                    Some("2027-03-01"),
                    "domain",
                    "anniversary",
                ),
                noip,
                due("hub", "Docker Hub token", "token", Some("2027-11-15"), ""),
                due("bak", "Backup decision", "reminder", Some("2026-12-22"), ""),
                due_with(
                    "tls:x",
                    "TLS certificate x",
                    "certificate",
                    Some("2027-01-15"),
                    "",
                    "tls",
                ),
            ]
        }

        fn text(items: Vec<Value>) -> String {
            subscription_lines(
                &json!({"version": 1, "generated": "2026-10-30T02:13:20Z", "items": items})
                    .to_string(),
            )
            .unwrap()
        }

        #[test]
        fn lines() {
            let text = text(items());
            assert!(text.contains(&format!(r#"subscription_expiry_timestamp_seconds{{name="Eweka",kind="Usenet provider"}} {}"#, midnight(2026, 11, 18))));
            assert!(text.contains(r#"subscription_lifetime{name="NZBgeek",kind="indexer"} 1"#));
            assert!(text.contains(&format!(r#"subscription_expiry_timestamp_seconds{{name="MAM VIP",kind="MyAnonamouse class"}} {}"#, midnight(2027, 1, 27))));
            assert!(text.contains("subscription_list_updated_timestamp_seconds 1793326400"));
        }

        #[test]
        fn duplicates_once_earliest_expiry() {
            let mut all = items();
            all.push(due(
                "ew2",
                "Eweka",
                "subscription",
                Some("2026-12-01"),
                "Usenet provider",
            ));
            let text = text(all);
            assert_eq!(
                text.matches(r#"{name="Eweka",kind="Usenet provider"}"#)
                    .count(),
                1
            );
            assert!(text.contains(&format!(r#"subscription_expiry_timestamp_seconds{{name="Eweka",kind="Usenet provider"}} {}"#, midnight(2026, 11, 18))));
        }

        #[test]
        fn domains_only_with_a_date_set_by_hand() {
            let text = text(items());
            assert!(text.contains(&format!(r#"subscription_expiry_timestamp_seconds{{name="holy-grail.ch",kind="domain, GoDaddy (DNS Cloudflare)"}} {}"#, midnight(2027, 2, 17))));
            assert!(!text.contains("other.ch"));
        }

        #[test]
        fn ddns_end_date() {
            assert!(text(items()).contains(&format!(r#"subscription_expiry_timestamp_seconds{{name="a.ddns.net",kind="No-IP hostname"}} {}"#, midnight(2026, 12, 10))));
        }

        #[test]
        fn tokens_reminders_and_certificates_are_not_subscriptions() {
            let text = text(items());
            for name in ["Docker Hub token", "Backup decision", "TLS certificate"] {
                assert!(!text.contains(name), "{name}");
            }
        }
    }

    mod indexers {
        use super::*;

        #[test]
        fn lines() {
            let usage = json!({"ok": true, "generated": "2026-10-29T00:28:03Z", "indexers": [
                {"name": "MAM", "searches": {"used": 10, "limit": 100}, "downloads": {"used": 2, "limit": null}},
                {"name": "Other \"x\"", "searches": {"used": 5, "limit": null}}]});
            let text = indexer_lines(&usage, "fastpi").unwrap();
            assert!(
                text.contains(r#"indexer_used{host="fastpi",indexer="MAM",kind="searches"} 10"#)
            );
            assert!(
                text.contains(r#"indexer_limit{host="fastpi",indexer="MAM",kind="searches"} 100"#)
            );
            assert!(
                !text.contains(r#"indexer_limit{host="fastpi",indexer="MAM",kind="downloads"}"#)
            );
            assert!(text.contains(
                r#"indexer_used{host="fastpi",indexer="Other \"x\"",kind="searches"} 5"#
            ));
            assert!(text.contains(r#"indexer_bar_ok{host="fastpi"} 1"#));
            assert!(
                text.contains(
                    r#"indexer_bar_generated_timestamp_seconds{host="fastpi"} 1793233683"#
                )
            );
        }
    }
}
