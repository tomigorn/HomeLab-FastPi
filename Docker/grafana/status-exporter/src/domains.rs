use crate::common::{
    Res, esc, iso_date, local_midnight, provider, truthy, ts, write_atomic, zurich,
};
use jiff::Timestamp;
use jiff::civil::Date;
use regex_lite::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::ToSocketAddrs;
use std::path::Path;
use std::time::Duration;
use toml_edit::{DocumentMut, Item, TableLike};

const IANA: &str = "https://data.iana.org/rdap/dns.json";
const TRACE: &str = "https://1.1.1.1/cdn-cgi/trace";
// TLDs whose registry runs RDAP without being in the IANA bootstrap file.
const RDAP_EXTRA: [(&str, &str); 2] = [
    ("ch", "https://rdap.nic.ch/"),
    ("li", "https://rdap.nic.ch/"),
];
const BAD_STATUS: [&str; 5] = [
    "inactive",
    "hold",
    "pending delete",
    "redemption",
    "pending restore",
];
const UA: &str = "homelab-status-exporter";
const ACCEPT: &str = "application/rdap+json, application/json";
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
const TRACE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub struct DomainInfo {
    pub expires: Option<i64>,
    pub source: &'static str,
    pub status_ok: u8,
}

#[derive(Debug, Default, PartialEq)]
pub struct Conf {
    pub domains: BTreeMap<String, Option<Date>>,
    pub ddns: BTreeMap<String, Option<Date>>,
}

pub fn domain_info(rdap: &Value, expires: Option<Date>, now: Timestamp) -> Res<DomainInfo> {
    let mut events: BTreeMap<String, &Value> = BTreeMap::new();
    for e in list(rdap.get("events"))? {
        let action = e.get("eventAction").map_or("None".into(), py_key);
        events.insert(action, e.get("eventDate").unwrap_or(&Value::Null));
    }
    let mut status_ok = 1;
    for s in list(rdap.get("status"))? {
        let s = s.as_str().ok_or("status is not a string")?.to_lowercase();
        if BAD_STATUS.iter().any(|b| s.contains(b)) {
            status_ok = 0;
        }
    }
    let info = |expires, source| DomainInfo {
        expires,
        source,
        status_ok,
    };
    if let Some(day) = expires {
        return Ok(info(Some(local_midnight(day)), "manual"));
    }
    if let Some(exp) = events.get("expiration").filter(|v| truthy(Some(v))) {
        let exp = exp.as_str().ok_or("expiration is not a string")?;
        return Ok(info(Some(ts(exp)?), "rdap"));
    }
    let Some(reg) = events.get("registration").filter(|v| truthy(Some(v))) else {
        return Ok(info(None, "unknown"));
    };
    let reg = reg.as_str().ok_or("registration is not a string")?;
    let r = iso_date(&reg.chars().take(10).collect::<String>())?;
    let today = now.to_zoned(zurich()).date();
    let mut year = today.year();
    loop {
        let next = Date::new(year, r.month(), r.day())
            .or_else(|_| Date::new(year, 3, 1))
            .map_err(|e| e.to_string())?;
        if next > today {
            return Ok(info(Some(local_midnight(next)), "anniversary"));
        }
        year += 1;
    }
}

pub fn rdap_url(domain: &str, bootstrap: &Value) -> Res<String> {
    let tld = domain.rsplit('.').next().unwrap_or(domain);
    let mut base = RDAP_EXTRA
        .iter()
        .find(|(t, _)| *t == tld)
        .map(|(_, u)| u.to_string());
    for service in list(bootstrap.get("services"))? {
        let pair = service
            .as_array()
            .filter(|p| p.len() == 2)
            .ok_or("bad bootstrap service")?;
        if list(Some(&pair[0]))?
            .iter()
            .any(|t| t.as_str() == Some(tld))
        {
            let url = list(Some(&pair[1]))?.first().and_then(Value::as_str);
            base = Some(url.ok_or("bad bootstrap service")?.to_string());
        }
    }
    let base = base.ok_or_else(|| format!("no RDAP server for .{tld}"))?;
    Ok(format!("{}/domain/{domain}", base.trim_end_matches('/')))
}

pub fn domain_lines(infos: &BTreeMap<String, Option<DomainInfo>>, now: i64) -> String {
    let mut out = vec![];
    for (d, info) in infos {
        let lab = format!("domain=\"{}\"", esc(d));
        out.push(format!(
            "domain_rdap_success{{{lab}}} {}",
            u8::from(info.is_some())
        ));
        let Some(info) = info else { continue };
        out.push(format!("domain_rdap_status_ok{{{lab}}} {}", info.status_ok));
        if let Some(exp) = info.expires {
            out.push(format!(
                "domain_expiry_timestamp_seconds{{{lab},source=\"{}\"}} {exp}",
                info.source
            ));
        }
    }
    out.push(format!("domain_exporter_last_run_timestamp_seconds {now}"));
    out.join("\n") + "\n"
}

pub fn wan_from_trace(text: &str) -> Option<String> {
    let re = Regex::new(r"(?m)^ip=([0-9a-fA-F.:]+)$").expect("valid regex");
    re.captures(text).map(|c| c[1].to_string())
}

pub fn ddns_lines(resolved: &BTreeMap<String, Vec<String>>, wan: Option<&str>) -> String {
    let mut out = vec![];
    for (h, addrs) in resolved {
        let lab = format!("host=\"{}\"", esc(h));
        out.push(format!(
            "ddns_hostname_resolves{{{lab}}} {}",
            u8::from(!addrs.is_empty())
        ));
        if let Some(wan) = wan.filter(|w| !w.is_empty() && !addrs.is_empty()) {
            let hit = addrs.iter().any(|a| a == wan);
            out.push(format!(
                "ddns_hostname_matches_wan{{{lab}}} {}",
                u8::from(hit)
            ));
        }
    }
    out.join("\n") + "\n"
}

pub fn domain_conf(text: &str) -> Res<Conf> {
    let doc: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut out = Conf::default();
    let entries: Vec<&dyn TableLike> = match doc.get("due") {
        None => vec![],
        Some(Item::ArrayOfTables(a)) => a.iter().map(|t| t as &dyn TableLike).collect(),
        Some(Item::Value(toml_edit::Value::Array(a))) => a
            .iter()
            .map(|v| v.as_inline_table().map(|t| t as &dyn TableLike))
            .collect::<Option<_>>()
            .ok_or("due: every entry must be a table")?,
        Some(_) => return Err("due: must be a list of tables".into()),
    };
    for e in entries {
        let kind = e.get("kind").and_then(Item::as_str);
        let target = match kind {
            Some("domain") => &mut out.domains,
            Some("ddns") => &mut out.ddns,
            _ => continue,
        };
        let title = e
            .get("title")
            .ok_or("'title'")?
            .as_str()
            .ok_or("title must be a string")?;
        let field = if kind == Some("domain") {
            "date"
        } else {
            "confirmed"
        };
        target.insert(title.to_string(), toml_date(e.get(field)));
    }
    Ok(out)
}

fn toml_date(item: Option<&Item>) -> Option<Date> {
    let d = item?.as_datetime()?.date?;
    Date::new(d.year as i16, d.month as i8, d.day as i8).ok()
}

fn list(v: Option<&Value>) -> Res<&[Value]> {
    match v {
        None => Ok(&[]),
        Some(Value::Array(a)) => Ok(a),
        Some(other) => Err(format!("not a list: {other}")),
    }
}

fn py_key(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => format!("\u{0}{other}"),
    }
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .build()
        .new_agent()
}

fn get_text(agent: &ureq::Agent, url: &str, timeout: Duration) -> Res<String> {
    let t = Some(timeout);
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .header("Accept", ACCEPT)
        .config()
        .timeout_connect(t)
        .timeout_per_read(t)
        .timeout_per_write(t)
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    resp.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn get_json(agent: &ureq::Agent, url: &str) -> Res<Value> {
    let text = get_text(agent, url, HTTP_TIMEOUT)?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if v.is_object() {
        Ok(v)
    } else {
        Err("not a JSON object".into())
    }
}

fn resolve(host: &str) -> Vec<String> {
    let addrs = (host, 0).to_socket_addrs().map(|a| {
        a.filter(|s| s.is_ipv4())
            .map(|s| s.ip().to_string())
            .collect::<BTreeSet<_>>()
    });
    addrs.map(|a| a.into_iter().collect()).unwrap_or_default()
}

pub fn run(due_toml: &Path, textfiles: &Path, now: Timestamp) -> Res<i32> {
    let text = fs::read_to_string(due_toml).map_err(|e| format!("{}: {e}", due_toml.display()))?;
    let conf = domain_conf(&text)?;
    let agent = agent();
    let boot = get_json(&agent, IANA).unwrap_or_else(|e| {
        eprintln!("status-exporter: IANA bootstrap: {e}");
        json!({})
    });
    let mut infos = BTreeMap::new();
    for (d, expires) in &conf.domains {
        let info = rdap_url(d, &boot)
            .and_then(|url| get_json(&agent, &url))
            .and_then(|rdap| domain_info(&rdap, *expires, now));
        infos.insert(
            d.clone(),
            info.map_err(|e| eprintln!("status-exporter: rdap {d}: {e}"))
                .ok(),
        );
    }
    let wan = get_text(&agent, TRACE, TRACE_TIMEOUT)
        .map(|t| wan_from_trace(&t))
        .unwrap_or_else(|e| {
            eprintln!("status-exporter: WAN address: {e}");
            None
        });
    let resolved = conf.ddns.keys().map(|h| (h.clone(), resolve(h))).collect();
    let text = domain_lines(&infos, now.as_second()) + &ddns_lines(&resolved, wan.as_deref());
    write_atomic(&textfiles.join("status_domains.prom"), &text).map_err(|e| e.to_string())?;
    Ok(i32::from(infos.values().any(Option::is_none)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Timestamp {
        "2026-10-29T01:00:00Z".parse().unwrap()
    }

    mod domains {
        use super::*;

        fn ch() -> Value {
            json!({"ldhName": "holy-grail.ch", "status": ["active"], "events": [{"eventAction": "registration", "eventDate": "2021-09-12"}]})
        }

        fn net() -> Value {
            json!({"ldhName": "example.net", "status": ["client transfer prohibited"], "events": [
                {"eventAction": "registration", "eventDate": "2001-06-28T16:04:59Z"},
                {"eventAction": "expiration", "eventDate": "2027-06-28T16:04:59Z"}]})
        }

        fn day(y: i16, m: i8, d: i8) -> Date {
            Date::new(y, m, d).unwrap()
        }

        #[test]
        fn rdap_expiration_wins() {
            let d = domain_info(&net(), None, now()).unwrap();
            assert_eq!((d.source, d.status_ok), ("rdap", 1));
            let want: Timestamp = "2027-06-28T16:04:59Z".parse().unwrap();
            assert_eq!(d.expires, Some(want.as_second()));
        }

        #[test]
        fn manual_date_beats_anniversary() {
            let d = domain_info(&ch(), Some(day(2028, 9, 12)), now()).unwrap();
            assert_eq!(d.source, "manual");
            assert_eq!(d.expires, Some(local_midnight(day(2028, 9, 12))));
        }

        #[test]
        fn no_expiry_uses_next_registration_anniversary() {
            let d = domain_info(&ch(), None, now()).unwrap();
            assert_eq!(d.source, "anniversary");
            assert_eq!(d.expires, Some(local_midnight(day(2027, 9, 12))));
        }

        #[test]
        fn anniversary_later_this_year() {
            let d = domain_info(&ch(), None, "2026-03-01T00:00:00Z".parse().unwrap()).unwrap();
            assert_eq!(d.expires, Some(local_midnight(day(2026, 9, 12))));
        }

        #[test]
        fn bad_status() {
            for st in [
                json!(["inactive"]),
                json!(["active", "server hold"]),
                json!(["pending delete"]),
                json!(["redemption period"]),
                json!(["client hold"]),
            ] {
                let mut rdap = ch();
                rdap["status"] = st.clone();
                assert_eq!(
                    domain_info(&rdap, None, now()).unwrap().status_ok,
                    0,
                    "{st}"
                );
            }
        }

        #[test]
        fn lines() {
            let infos = BTreeMap::from([
                (
                    "holy-grail.ch".to_string(),
                    Some(DomainInfo {
                        expires: Some(1_820_000_000),
                        source: "anniversary",
                        status_ok: 1,
                    }),
                ),
                ("broken.ch".to_string(), None),
            ]);
            let text = domain_lines(&infos, now().as_second());
            assert!(text.contains(r#"domain_expiry_timestamp_seconds{domain="holy-grail.ch",source="anniversary"} 1820000000"#));
            assert!(text.contains(r#"domain_rdap_status_ok{domain="holy-grail.ch"} 1"#));
            assert!(text.contains(r#"domain_rdap_success{domain="holy-grail.ch"} 1"#));
            assert!(text.contains(r#"domain_rdap_success{domain="broken.ch"} 0"#));
        }

        #[test]
        fn rdap_base() {
            let boot =
                json!({"services": [[["net", "com"], ["https://rdap.verisign.com/net/v1/"]]]});
            assert_eq!(
                rdap_url("example.net", &boot).unwrap(),
                "https://rdap.verisign.com/net/v1/domain/example.net"
            );
            assert_eq!(
                rdap_url("holy-grail.ch", &boot).unwrap(),
                "https://rdap.nic.ch/domain/holy-grail.ch"
            );
        }
    }

    mod ddns {
        use super::*;

        fn resolved(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
            entries
                .iter()
                .map(|(h, a)| (h.to_string(), a.iter().map(|s| s.to_string()).collect()))
                .collect()
        }

        #[test]
        fn lines() {
            let text = ddns_lines(
                &resolved(&[
                    ("a.ddns.net", &["1.2.3.4"]),
                    ("b.ddns.net", &[]),
                    ("c.ddns.net", &["5.6.7.8"]),
                ]),
                Some("1.2.3.4"),
            );
            assert!(text.contains(r#"ddns_hostname_resolves{host="a.ddns.net"} 1"#));
            assert!(text.contains(r#"ddns_hostname_matches_wan{host="a.ddns.net"} 1"#));
            assert!(text.contains(r#"ddns_hostname_resolves{host="b.ddns.net"} 0"#));
            assert!(text.contains(r#"ddns_hostname_matches_wan{host="c.ddns.net"} 0"#));
        }

        #[test]
        fn unknown_wan_skips_match() {
            let text = ddns_lines(&resolved(&[("a.ddns.net", &["1.2.3.4"])]), None);
            assert!(!text.contains("matches_wan"));
        }

        #[test]
        fn wan_from_trace() {
            assert_eq!(
                super::super::wan_from_trace("fl=1\nip=84.1.2.3\nts=1\n").as_deref(),
                Some("84.1.2.3")
            );
            assert_eq!(super::super::wan_from_trace("garbage"), None);
        }
    }

    mod domain_conf {
        use super::*;

        const TOML: &str = r#"
[[due]]
id = "d"
title = "holy-grail.ch"
kind = "domain"
source = "rdap"
date = 2027-02-17

[[due]]
id = "e"
title = "other.ch"
kind = "domain"
source = "rdap"

[[due]]
id = "n"
title = "a.ddns.net"
kind = "ddns"
confirmed = 2026-11-10

[[due]]
id = "s"
title = "Eweka"
kind = "subscription"
date = 2028-01-01
"#;

        #[test]
        fn domains_and_ddns_from_the_due_dates_source() {
            let want = Conf {
                domains: BTreeMap::from([
                    (
                        "holy-grail.ch".to_string(),
                        Some(Date::new(2027, 2, 17).unwrap()),
                    ),
                    ("other.ch".to_string(), None),
                ]),
                ddns: BTreeMap::from([(
                    "a.ddns.net".to_string(),
                    Some(Date::new(2026, 11, 10).unwrap()),
                )]),
            };
            assert_eq!(super::super::domain_conf(TOML).unwrap(), want);
        }
    }
}
