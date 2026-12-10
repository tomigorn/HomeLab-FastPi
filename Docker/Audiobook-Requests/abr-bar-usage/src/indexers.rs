use crate::time::{DAY, iso, local_date, local_midnight, parse_time};
use crate::{Res, truthy};
use jiff::Timestamp;
use serde_json::{Value, json};

const SEARCH_EVENTS: [&str; 2] = ["indexerQuery", "indexerRss"];
const GRAB_EVENTS: [&str; 1] = ["releaseGrabbed"];
const AMBER: f64 = 0.70;
const RED: f64 = 0.95;

pub fn rank(level: &str) -> u8 {
    match level {
        "yellow" => 1,
        "warn" => 2,
        "orange" => 3,
        "full" => 4,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Window {
    #[default]
    Rolling,
    Day,
}

/// One `[indexers."Name"]` table; `set` = the table has any key (Python `bool(cfg)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit {
    pub searches: Option<i64>,
    pub downloads: Option<i64>,
    pub window: Window,
    pub set: bool,
}

pub type Limits = Vec<(String, Limit)>;

fn window_start(window: Window, now: Timestamp) -> Timestamp {
    match window {
        Window::Rolling => now - DAY,
        Window::Day => local_midnight(local_date(now)),
    }
}

pub fn since(limits: &Limits, now: Timestamp) -> Timestamp {
    limits
        .iter()
        .map(|(_, c)| window_start(c.window, now))
        .fold(now - DAY, Timestamp::min)
}

fn level(used: usize, limit: Option<i64>) -> &'static str {
    let Some(limit) = limit else { return "ok" };
    let ratio = used as f64 / limit as f64;
    if limit <= 0 || ratio >= RED {
        "full"
    } else if ratio >= AMBER {
        "warn"
    } else {
        "ok"
    }
}

fn metric(
    mut times: Vec<Timestamp>,
    limit: Option<i64>,
    window: Window,
    now: Timestamp,
) -> Res<Value> {
    times.sort();
    let used = times.len();
    let mut resets = None;
    if let (Some(limit), false) = (limit, times.is_empty()) {
        resets = Some(match window {
            Window::Rolling => {
                let i = (used as i64 - limit).max(0) as usize;
                *times.get(i).ok_or("list index out of range")? + DAY
            }
            Window::Day => local_midnight(local_date(now).tomorrow().map_err(|e| e.to_string())?),
        });
    }
    Ok(
        json!({"used": used, "limit": limit, "level": level(used, limit), "resetsAt": resets.map(iso)}),
    )
}

/// Python dict-key equality for the indexer ids (1 == 1.0).
fn same_id(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            x == y || (x.as_f64().is_some() && x.as_f64() == y.as_f64())
        }
        _ => a == b,
    }
}

pub fn usage(indexers: &Value, history: &Value, limits: &Limits, now: Timestamp) -> Res<Value> {
    let mut events: Vec<(&Value, Vec<(&str, Timestamp)>)> = Vec::new();
    for e in history.as_array().map(Vec::as_slice).unwrap_or_default() {
        let (Some(id), Some(kind), Some(date)) =
            (e.get("indexerId"), e.get("eventType"), e.get("date"))
        else {
            continue;
        };
        if matches!(id, Value::Array(_) | Value::Object(_)) {
            continue;
        }
        let Some(date) = date.as_str() else {
            return Err("history date is not a string".into());
        };
        let Some(t) = parse_time(date) else { continue };
        let kind = kind.as_str().unwrap_or("");
        match events.iter_mut().find(|(k, _)| same_id(k, id)) {
            Some((_, v)) => v.push((kind, t)),
            None => events.push((id, vec![(kind, t)])),
        }
    }
    let unset = Limit::default();
    let mut rows = Vec::new();
    for ix in indexers.as_array().ok_or("indexer list is not a list")? {
        let ix = ix.as_object().ok_or("indexer is not an object")?;
        if !ix.get("enable").is_none_or(truthy) {
            continue;
        }
        let name = ix
            .get("name")
            .and_then(Value::as_str)
            .ok_or("indexer without a name")?;
        let id = ix.get("id").ok_or("indexer without an id")?;
        let cfg = limits
            .iter()
            .find(|(n, _)| n == name)
            .map_or(&unset, |(_, c)| c);
        let start = window_start(cfg.window, now);
        let inside: Vec<(&str, Timestamp)> = events
            .iter()
            .find(|(k, _)| same_id(k, id))
            .map(|(_, v)| v.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|(_, t)| {
                (if cfg.window == Window::Rolling {
                    *t > start
                } else {
                    *t >= start
                }) && *t <= now
            })
            .copied()
            .collect();
        let pick = |set: &[&str]| {
            inside
                .iter()
                .filter(|(k, _)| set.contains(k))
                .map(|e| e.1)
                .collect::<Vec<_>>()
        };
        let searches = metric(pick(&SEARCH_EVENTS), cfg.searches, cfg.window, now)?;
        let downloads = metric(pick(&GRAB_EVENTS), cfg.downloads, cfg.window, now)?;
        let (ls, ld) = (
            searches["level"].as_str().unwrap_or("ok"),
            downloads["level"].as_str().unwrap_or("ok"),
        );
        let lvl = if rank(ld) > rank(ls) { ld } else { ls };
        let window = if cfg.window == Window::Rolling {
            "rolling"
        } else {
            "day"
        };
        rows.push(json!({"name": name, "protocol": ix.get("protocol").cloned().unwrap_or(Value::Null), "limited": cfg.set,
                         "window": window, "level": lvl, "searches": searches, "downloads": downloads}));
    }
    let key = |r: &Value| {
        let name = r["name"].as_str().unwrap_or_default();
        match limits
            .iter()
            .position(|(n, _)| n == name)
            .filter(|_| r["limited"] == true)
        {
            Some(i) => (0, i, String::new()),
            None => (1, 0, name.to_lowercase()),
        }
    };
    rows.sort_by_key(key);
    Ok(json!({"indexers": rows}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn now() -> Timestamp {
        utc(2026, 10, 28, 12, 0)
    }

    #[test]
    fn test_unlimited_mam_counts_searches_and_grabs_over_24h() {
        let n = now();
        let h = Value::Array(vec![
            ev(1, n - hours(1), "indexerQuery"),
            ev(1, n - hours(2), "indexerRss"),
            ev(1, n - hours(3), "releaseGrabbed"),
            ev(1, n - hours(25), "indexerQuery"),
            ev(1, n - hours(4), "indexerAuth"),
        ]);
        let u = usage(&indexers(), &h, &limits(), n).unwrap();
        let r = row(&u, "MyAnonamouse");
        assert_eq!(r["limited"], false);
        assert_eq!(
            (
                &r["searches"]["used"],
                &r["searches"]["limit"],
                &r["downloads"]["used"],
                &r["level"]
            ),
            (
                &Value::from(2),
                &Value::Null,
                &Value::from(1),
                &Value::from("ok")
            )
        );
    }

    #[test]
    fn test_limited_indexer_levels_and_reset() {
        let n = now();
        let h = Value::Array(vec![
            ev(2, n - hours(20), "releaseGrabbed"),
            ev(2, n - hours(1), "releaseGrabbed"),
        ]);
        let u = usage(&indexers(), &h, &limits(), n).unwrap();
        let r = row(&u, "Other");
        assert_eq!(r["limited"], true);
        assert_eq!(
            (
                &r["downloads"]["used"],
                &r["downloads"]["limit"],
                &r["downloads"]["level"]
            ),
            (&Value::from(2), &Value::from(2), &Value::from("full"))
        );
        assert_eq!(r["downloads"]["resetsAt"], "2026-10-28T16:00:00Z");
        assert_eq!(r["level"], "full");
    }

    #[test]
    fn test_warn_from_70_percent() {
        let n = now();
        let h = Value::Array(
            (0..7)
                .map(|i| {
                    ev(
                        2,
                        n - jiff::SignedDuration::from_mins(i + 1),
                        "indexerQuery",
                    )
                })
                .collect(),
        );
        assert_eq!(
            row(&usage(&indexers(), &h, &limits(), n).unwrap(), "Other")["searches"]["level"],
            "warn"
        );
    }

    #[test]
    fn test_calendar_day_window_resets_at_zurich_midnight() {
        let n = utc(2026, 7, 10, 10, 0);
        let lim = vec![(
            "Other".to_string(),
            Limit {
                searches: Some(100),
                downloads: None,
                window: Window::Day,
                set: true,
            },
        )];
        let h = Value::Array(vec![
            ev(2, utc(2026, 7, 9, 22, 30), "indexerQuery"),
            ev(2, utc(2026, 7, 9, 21, 59), "indexerQuery"),
        ]);
        let u = usage(&indexers(), &h, &lim, n).unwrap();
        let s = &row(&u, "Other")["searches"];
        assert_eq!(
            (&s["used"], &s["resetsAt"]),
            (&Value::from(1), &Value::from("2026-07-10T22:00:00Z"))
        );
    }

    #[test]
    fn test_order_limited_first_and_disabled_hidden() {
        let u = usage(&indexers(), &Value::Array(vec![]), &limits(), now()).unwrap();
        let names: Vec<&str> = u["indexers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Other", "MyAnonamouse"]);
    }
}
