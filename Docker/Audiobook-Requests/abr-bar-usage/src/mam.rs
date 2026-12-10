use crate::time::iso;
use crate::{Res, format_named, truthy};
use jiff::Timestamp;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const MAM_HOST: &str = "myanonamouse.net";
const SEED: i64 = 72 * 3600;
const DAYS: i64 = 30;
const YELLOW: f64 = 0.70;
const RED: f64 = 0.90;
const SEEDING: [&str; 3] = ["uploading", "stalledUP", "forcedUP"];
const STOPPED: [&str; 6] = [
    "pausedUP",
    "pausedDL",
    "stoppedUP",
    "stoppedDL",
    "error",
    "missingFiles",
];
const HINT: (&str, &str) = (
    "Unsatisfied MAM torrents: {n} of {limit} ({cls}) — each must seed 72 h within 30 days{free}.",
    "Unerfüllte MAM-Torrents: {n} von {limit} ({cls}) — jeder muss innerhalb von 30 Tagen 72 h seeden{free}.",
);
const FREE: (&str, &str) = (
    "; oldest frees at {freesAt}",
    "; der nächste ist frei um {freesAt}",
);

/// The texts copied into usage.json: label, head, risksHead, reasons, rule (in this order).
fn texts() -> Value {
    json!({
        "label": {"en": "MAM unsatisfied", "de": "MAM unerfüllt"},
        "head": {"en": "MyAnonamouse seeding", "de": "MyAnonamouse seeden"},
        "risksHead": {"en": "Rule risk: stopped before 72 h", "de": "Regelrisiko: vor 72 h gestoppt"},
        "reasons": {"paused": {"en": "paused in qBittorrent, resume it", "de": "in qBittorrent pausiert, wieder starten"},
                    "removed": {"en": "removed from qBittorrent", "de": "aus qBittorrent entfernt"},
                    "missed": {"en": "30 days passed without 72 h", "de": "30 Tage ohne 72 h vorbei"}},
        "rule": {"en": "MAM rule: seed every download 72 h in total within 30 days (counted here from qBittorrent's seeding time). Never stop a MAM torrent early.",
                 "de": "MAM-Regel: jeden Download innerhalb von 30 Tagen insgesamt 72 h seeden (hier aus der Seed-Zeit von qBittorrent gezählt). Nie einen MAM-Torrent früher stoppen."},
    })
}

/// Python 3.13 `_check_bracketed_netloc`: a bracketed host must be an IPv6 address or IPvFuture.
fn check_brackets(netloc: &str) -> Res<()> {
    let bad = || Err("Invalid IPv6 URL".to_string());
    if netloc.contains('[') != netloc.contains(']') {
        return bad();
    }
    if !netloc.contains('[') {
        return Ok(());
    }
    let host = netloc.rsplit_once('@').map_or(netloc, |(_, h)| h);
    let Some((before, bracketed)) = host.split_once('[') else {
        return Ok(());
    };
    let (name, port) = bracketed.split_once(']').unwrap_or((bracketed, ""));
    if !before.is_empty() || !(port.is_empty() || port.starts_with(':')) {
        return bad();
    }
    if let Some(rest) = name.strip_prefix('v') {
        let ok = rest.split_once('.').is_some_and(|(hex, tail)| {
            !hex.is_empty()
                && hex.chars().all(|c| c.is_ascii_hexdigit())
                && !tail.is_empty()
                && !tail.contains('\n')
        });
        return if ok {
            Ok(())
        } else {
            Err("IPvFuture address is invalid".into())
        };
    }
    let addr = name.split_once('%').map_or(name, |(a, _)| a);
    if addr.parse::<std::net::Ipv6Addr>().is_ok() {
        Ok(())
    } else {
        bad()
    }
}

/// Python `urllib.parse.urlsplit(url).hostname` (3.13); Err = its ValueError.
fn hostname(url: &str) -> Res<Option<String>> {
    let url: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let mut rest = url.as_str();
    if let Some(i) = rest.find(':')
        && i > 0
        && rest.as_bytes()[0].is_ascii_alphabetic()
        && rest[..i]
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
    {
        rest = &rest[i + 1..];
    }
    let Some(rest) = rest.strip_prefix("//") else {
        return Ok(None);
    };
    let netloc = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    check_brackets(netloc)?;
    let host = netloc.rsplit_once('@').map_or(netloc, |(_, h)| h);
    let host = match host.split_once('[') {
        Some((_, h)) => h.split_once(']').map_or(h, |(h, _)| h),
        None => host.split_once(':').map_or(host, |(h, _)| h),
    };
    if host.is_empty() {
        return Ok(None);
    }
    Ok(Some(match host.split_once('%') {
        Some((h, zone)) => format!("{}%{zone}", h.to_lowercase()),
        None => host.to_lowercase(),
    }))
}

fn num(v: Option<&Value>) -> Res<f64> {
    match v {
        None => Ok(0.0),
        Some(Value::Bool(b)) => Ok(f64::from(u8::from(*b))),
        Some(v) => v.as_f64().ok_or_else(|| format!("not a number: {v}")),
    }
}

/// Python `int(s // 3600)`.
fn whole_hours(v: &Value) -> i64 {
    match v.as_i64() {
        Some(i) => i.div_euclid(3600),
        None => (v.as_f64().unwrap_or(0.0) / 3600.0).floor() as i64,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MamCfg {
    pub class: String,
    pub unsatisfied_limit: i64,
}

pub type Trackers = HashMap<String, Vec<String>>;

/// The `{"en", "de"}` label shown when qBittorrent is down.
pub fn label() -> Value {
    texts()["label"].clone()
}

/// Host of `url` is myanonamouse.net or a subdomain (Python `urllib.parse.urlparse(url).hostname`).
pub fn is_mam(url: &str) -> Res<bool> {
    Ok(hostname(url)?.is_some_and(|h| h == MAM_HOST || h.ends_with(&format!(".{MAM_HOST}"))))
}

/// Unsatisfied count, next free slot and rule risks; seen = last run's MAM torrents under 72 h (hash -> name, added, seeded, gone), returned updated.
pub fn mam(
    torrents: &Value,
    trackers: &Trackers,
    seen: &Value,
    cfg: &MamCfg,
    now: Timestamp,
) -> Res<(Value, Map<String, Value>)> {
    let t_now = now.as_microsecond() as f64 / 1e6;
    let cutoff = t_now - (DAYS * 86400) as f64;
    let mut current = Map::new();
    let mut unsat: i64 = 0;
    let mut frees: Vec<f64> = Vec::new();
    let mut risks: Vec<(Value, &str, Value)> = Vec::new();
    for t in torrents.as_array().ok_or("torrent list is not a list")? {
        let t = t.as_object().ok_or("torrent is not an object")?;
        let Some(h) = t.get("hash").filter(|h| truthy(h)) else {
            continue;
        };
        let h = h.as_str().ok_or("torrent hash is not a string")?;
        let tracker = match t.get("tracker") {
            None | Some(Value::Null) => "",
            Some(Value::String(s)) => s,
            Some(v) if !truthy(v) => "",
            Some(v) => return Err(format!("torrent tracker is not a string: {v}")),
        };
        let mut ours = is_mam(tracker)?;
        for u in trackers.get(h).map(Vec::as_slice).unwrap_or_default() {
            if ours {
                break;
            }
            ours = is_mam(u)?;
        }
        if !ours {
            continue;
        }
        let name = t.get("name").cloned().unwrap_or_else(|| "".into());
        let seeded_v = t.get("seeding_time").cloned().unwrap_or(json!(0));
        let added_v = t.get("added_on").cloned().unwrap_or(json!(0));
        let (seeded, added) = (num(Some(&seeded_v))?, num(Some(&added_v))?);
        let state = t.get("state").and_then(Value::as_str).unwrap_or("");
        if seeded >= SEED as f64 {
            continue;
        }
        current.insert(
            h.into(),
            json!({"name": name, "added": added_v, "seeded": seeded_v, "gone": false}),
        );
        if added < cutoff {
            risks.push((name, "missed", seeded_v));
            continue;
        }
        unsat += 1;
        if STOPPED.contains(&state) {
            risks.push((name, "paused", seeded_v));
        } else if SEEDING.contains(&state) {
            frees.push(t_now + SEED as f64 - seeded);
        }
    }
    for (h, s) in seen.as_object().ok_or("mam-seen.json is not an object")? {
        let s = s
            .as_object()
            .ok_or("mam-seen.json entry is not an object")?;
        if current.contains_key(h) || num(s.get("added"))? < cutoff {
            continue;
        }
        let mut gone = s.clone();
        gone.insert("gone".into(), true.into());
        current.insert(h.clone(), Value::Object(gone));
        risks.push((
            s.get("name").cloned().unwrap_or_else(|| "".into()),
            "removed",
            s.get("seeded").cloned().unwrap_or(json!(0)),
        ));
    }
    let limit = cfg.unsatisfied_limit;
    let ratio = if limit != 0 {
        unsat as f64 / limit as f64
    } else {
        1.0
    };
    let level = if !risks.is_empty() || ratio >= RED {
        "full"
    } else if ratio >= YELLOW {
        "yellow"
    } else {
        "ok"
    };
    let free_at = frees.into_iter().reduce(f64::min).map(|f| {
        let us = (f * 1e6).round_ties_even() as i64;
        Timestamp::from_microsecond(us).unwrap_or(now)
    });
    let (n, lim) = (unsat.to_string(), limit.to_string());
    let hint = |tpl: &str, free: &str| {
        format_named(
            tpl,
            &[
                ("n", &n),
                ("limit", &lim),
                ("cls", &cfg.class),
                ("free", if free_at.is_some() { free } else { "" }),
            ],
        )
    };
    let mut out = json!({"ok": true, "unsatisfied": unsat, "limit": limit, "class": cfg.class, "level": level, "freesAt": free_at.map(iso),
                         "seedHours": SEED / 3600, "windowDays": DAYS,
                         "risks": risks.iter().map(|(n, r, s)| json!({"name": n, "reason": r, "seededHours": whole_hours(s)})).collect::<Vec<_>>()});
    let o = out.as_object_mut().expect("object");
    if let Value::Object(t) = texts() {
        o.extend(t);
    }
    o.insert(
        "hint".into(),
        json!({"en": hint(HINT.0, FREE.0), "de": hint(HINT.1, FREE.1)}),
    );
    Ok((out, current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use serde_json::json;

    fn now() -> Timestamp {
        utc(2026, 10, 28, 12, 0)
    }

    fn cfg() -> MamCfg {
        MamCfg {
            class: "VIP".into(),
            unsatisfied_limit: 150,
        }
    }

    fn m(torrents: Vec<Value>) -> (Value, Map<String, Value>) {
        m_full(torrents, json!({}), cfg(), Trackers::new())
    }

    fn m_full(
        torrents: Vec<Value>,
        seen: Value,
        cfg: MamCfg,
        trackers: Trackers,
    ) -> (Value, Map<String, Value>) {
        mam(&Value::Array(torrents), &trackers, &seen, &cfg, now()).unwrap()
    }

    fn risks(out: &Value) -> Vec<(String, String, i64)> {
        out["risks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["name"].as_str().unwrap().into(),
                    r["reason"].as_str().unwrap().into(),
                    r["seededHours"].as_i64().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn test_counts_mam_torrents_under_72h_added_within_30_days() {
        let ts = vec![
            tor("a", 1, 10.0),
            tor("b", 29, 71.9),
            tor("c", 2, 72.0),
            tor_with("d", 31, 1.0, "stalledUP", MAMT, None),
            tor_with(
                "e",
                1,
                1.0,
                "stalledUP",
                "udp://tracker.torrent.eu.org:451/announce",
                None,
            ),
            tor_with("f", 0, 0.0, "downloading", MAMT, None),
        ];
        let (out, _) = m(ts);
        assert_eq!(
            (&out["unsatisfied"], &out["limit"], &out["class"]),
            (&json!(3), &json!(150), &json!("VIP"))
        );
        let reasons: Vec<String> = risks(&out).into_iter().map(|r| r.1).collect();
        assert_eq!(reasons, ["missed"]);
    }

    #[test]
    fn test_levels_green_below_70_yellow_to_90_red_from_90() {
        for (n, level) in [
            (6, "ok"),
            (7, "yellow"),
            (8, "yellow"),
            (9, "full"),
            (10, "full"),
        ] {
            let ts = (0..n).map(|i| tor(&i.to_string(), 1, 1.0)).collect();
            let (out, _) = m_full(
                ts,
                json!({}),
                MamCfg {
                    unsatisfied_limit: 10,
                    ..cfg()
                },
                Trackers::new(),
            );
            assert_eq!(out["level"], level, "{n}");
        }
    }

    #[test]
    fn test_next_free_is_the_seeding_torrent_closest_to_72h() {
        let (out, _) = m(vec![
            tor("a", 1, 10.0),
            tor("b", 3, 70.0),
            tor_with("c", 3, 71.0, "stoppedUP", MAMT, None),
        ]);
        assert_eq!(out["freesAt"], "2026-10-28T14:00:00Z");
    }

    #[test]
    fn test_no_unsatisfied_no_free_time() {
        let (out, _) = m(vec![tor("a", 5, 100.0)]);
        assert_eq!(
            (&out["unsatisfied"], &out["freesAt"], &out["risks"]),
            (&json!(0), &Value::Null, &json!([]))
        );
    }

    #[test]
    fn test_paused_or_stopped_before_72h_is_a_red_risk() {
        let (out, _) = m(vec![
            tor_with("a", 2, 5.0, "stoppedUP", MAMT, Some("Paused Book")),
            tor_with("b", 2, 5.0, "pausedDL", MAMT, None),
            tor_with("c", 2, 80.0, "stoppedUP", MAMT, None),
        ]);
        assert_eq!(
            risks(&out),
            [
                ("Paused Book".into(), "paused".into(), 5),
                ("Book b".into(), "paused".into(), 5)
            ]
        );
        assert_eq!(out["level"], "full");
    }

    #[test]
    fn test_removed_before_72h_is_remembered_as_risk() {
        let (_, seen) = m(vec![
            tor_with("a", 2, 5.0, "stalledUP", MAMT, Some("Gone Book")),
            tor("b", 4, 80.0),
        ]);
        let (out, seen2) = m_full(vec![], Value::Object(seen), cfg(), Trackers::new());
        assert_eq!(risks(&out), [("Gone Book".into(), "removed".into(), 5)]);
        assert!(seen2.contains_key("a"));
        assert!(!seen2.contains_key("b"));
    }

    #[test]
    fn test_removed_risk_is_dropped_30_days_after_download() {
        let added = (now() - hours(31 * 24)).as_second();
        let seen = json!({"a": {"name": "Old", "added": added, "seeded": 5 * H, "gone": true}});
        let (out, seen2) = m_full(vec![], seen, cfg(), Trackers::new());
        assert_eq!((&out["risks"], &seen2), (&json!([]), &Map::new()));
    }

    #[test]
    fn test_older_than_30_days_without_72h_is_a_missed_risk() {
        let (out, _) = m(vec![tor_with(
            "a",
            31,
            50.0,
            "stalledUP",
            MAMT,
            Some("Late Book"),
        )]);
        let got: Vec<(String, String)> = risks(&out).into_iter().map(|r| (r.0, r.1)).collect();
        assert_eq!(got, [("Late Book".into(), "missed".into())]);
    }

    #[test]
    fn test_tracker_from_the_tracker_list_when_the_torrent_has_none() {
        let trackers = Trackers::from([(
            "a".into(),
            vec!["https://t.myanonamouse.net/tracker.php/X/announce".into()],
        )]);
        let (out, _) = m_full(
            vec![tor_with("a", 1, 1.0, "stalledUP", "", None)],
            json!({}),
            cfg(),
            trackers,
        );
        assert_eq!(out["unsatisfied"], 1);
    }

    #[test]
    fn test_texts_and_no_tracker_url() {
        let (out, seen) = m(vec![tor("a", 1, 1.0)]);
        assert_eq!(
            out["label"],
            json!({"en": "MAM unsatisfied", "de": "MAM unerfüllt"})
        );
        assert_eq!(
            out["hint"]["en"],
            "Unsatisfied MAM torrents: 1 of 150 (VIP) — each must seed 72 h within 30 days; oldest frees at {freesAt}."
        );
        assert!(
            out["hint"]["de"]
                .as_str()
                .unwrap()
                .starts_with("Unerfüllte MAM-Torrents: 1 von 150 (VIP)")
        );
        assert!(!json!([out, seen]).to_string().contains("PASSKEY"));
    }

    #[test]
    fn test_mam_config() {
        let d = TempDir::new("mamcfg");
        let p = d.0.join("l.toml");
        std::fs::write(&p, "[mam]\nclass = \"VIP\"\nunsatisfied_limit = 150\n").unwrap();
        assert_eq!(crate::config::load_config(&p).unwrap().mam, Some(cfg()));
        std::fs::write(&p, "[mam]\nclass = \"VIP\"\nunsatisfied_limit = \"many\"\n").unwrap();
        assert!(crate::config::load_config(&p).is_err());
    }
}
