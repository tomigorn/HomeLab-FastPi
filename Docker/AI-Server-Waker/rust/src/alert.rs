//! Wake failure alerts (Alertmanager API, plain HTTP on the LAN) and the node-exporter textfile.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const PHASES: [&str; 4] = ["idle", "waking", "power_cycle", "broken"];
pub const REASONS: [&str; 5] = ["no_boot", "service_down", "model_not_loaded", "box_on", "no_power_reading"];
const TIMEOUT: Duration = Duration::from_secs(5);

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// (year, month, day, hour, minute, second) in UTC.
fn civil(t: u64) -> (i64, u64, u64, u64, u64, u64) {
    let days = (t / 86400) as i64;
    let s = t % 86400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u64;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u64;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, s / 3600, s % 3600 / 60, s % 60)
}

fn stamp(t: u64, fmt: u8) -> String {
    let (y, mo, d, h, mi, s) = civil(t);
    match fmt {
        b'a' => format!("{y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}"),
        b'i' => format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z"),
        _ => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC"),
    }
}

fn js(v: &str) -> String {
    let mut o = String::with_capacity(v.len() + 2);
    o.push('"');
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn obj(pairs: &[(&str, &str)]) -> String {
    let inner: Vec<String> = pairs.iter().map(|(k, v)| format!("{}: {}", js(k), js(v))).collect();
    format!("{{{}}}", inner.join(", "))
}

pub struct Alert<'a> {
    pub name: &'a str,
    pub severity: &'a str,
    pub reason: &'a str,
    pub summary: &'a str,
    pub details: &'a str,
    pub description: &'a str,
}

pub fn body(a: &Alert, t: u64) -> String {
    let at = stamp(t, b'a');
    let mut labels = vec![("alertname", a.name), ("host", "ai-server"), ("severity", a.severity), ("source", "ai-server-waker"), ("at", at.as_str())];
    if !a.reason.is_empty() {
        labels.push(("reason", a.reason));
    }
    let time = stamp(t, b't');
    let annotations = [("summary", a.summary), ("time", time.as_str()), ("details", a.details), ("description", a.description)];
    format!(
        "[{{\"labels\": {}, \"annotations\": {}, \"startsAt\": {}, \"endsAt\": {}}}]",
        obj(&labels),
        obj(&annotations),
        js(&stamp(t, b'i')),
        js(&stamp(t + 3600, b'i'))
    )
}

/// `http://host[:port][/base]`
fn parse_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.trim_end_matches('/').strip_prefix("http://")?;
    let (hostport, base) = rest.find('/').map_or((rest, ""), |i| (&rest[..i], &rest[i..]));
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (hostport, 80),
    };
    (!host.is_empty()).then(|| (host.to_string(), port, base.to_string()))
}

fn post_blocking(host: &str, port: u16, path: &str, payload: &str) -> Option<u16> {
    let addr = (host, port).to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    s.write_all(head.as_bytes()).ok()?;
    s.write_all(payload.as_bytes()).ok()?;
    let mut buf = [0u8; 64];
    let mut n = 0;
    while n < 12 {
        let r = s.read(&mut buf[n..]).ok()?;
        if r == 0 {
            break;
        }
        n += r;
    }
    std::str::from_utf8(&buf[..n]).ok()?.split(' ').nth(1)?.parse().ok()
}

/// POST one alert to Alertmanager; true on a 2xx answer.
pub async fn post(url: &str, a: &Alert<'_>) -> bool {
    let Some((host, port, base)) = parse_url(url) else { return false };
    let payload = body(a, now());
    let path = format!("{base}/api/v2/alerts");
    let r = tokio::task::spawn_blocking(move || post_blocking(&host, port, &path, &payload)).await;
    matches!(r, Ok(Some(200..=299)))
}

#[derive(Default)]
pub struct Stats {
    pub phase: usize,
    pub campaigns: u64,
    pub power_cycles: u64,
    pub failures: [u64; 5],
    pub recoveries: u64,
    pub last: BTreeMap<&'static str, u64>,
}

pub fn textfile(s: &Stats) -> String {
    let mut out = vec![
        "# HELP ai_wake_phase Current wake phase (1 = active).".to_string(),
        "# TYPE ai_wake_phase gauge".to_string(),
    ];
    for (i, p) in PHASES.iter().enumerate() {
        out.push(format!("ai_wake_phase{{phase=\"{p}\"}} {}", u8::from(s.phase == i)));
    }
    out.push("# HELP ai_wake_campaigns_total Wake campaigns started.".into());
    out.push("# TYPE ai_wake_campaigns_total counter".into());
    out.push(format!("ai_wake_campaigns_total {}", s.campaigns));
    out.push("# HELP ai_wake_power_cycles_total Plug power-cycles through Home Assistant.".into());
    out.push("# TYPE ai_wake_power_cycles_total counter".into());
    out.push(format!("ai_wake_power_cycles_total {}", s.power_cycles));
    out.push("# HELP ai_wake_failures_total Wake campaigns that ended without the chat getting ready.".into());
    out.push("# TYPE ai_wake_failures_total counter".into());
    for (i, r) in REASONS.iter().enumerate() {
        out.push(format!("ai_wake_failures_total{{reason=\"{r}\"}} {}", s.failures[i]));
    }
    out.push("# HELP ai_wake_recoveries_total Times ai-server got ready again after an alerted failure or a plug power-cycle.".into());
    out.push("# TYPE ai_wake_recoveries_total counter".into());
    out.push(format!("ai_wake_recoveries_total {}", s.recoveries));
    out.push("# HELP ai_wake_last_event_timestamp_seconds Unix time of the last event.".into());
    out.push("# TYPE ai_wake_last_event_timestamp_seconds gauge".into());
    for (e, t) in &s.last {
        out.push(format!("ai_wake_last_event_timestamp_seconds{{event=\"{e}\"}} {t}"));
    }
    out.join("\n") + "\n"
}

pub fn write_textfile(path: &str, s: &Stats) {
    if path.is_empty() {
        return;
    }
    let tmp = format!("{path}.tmp");
    if let Err(e) = std::fs::write(&tmp, textfile(s)).and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        eprintln!("textfile write failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamps() {
        assert_eq!(stamp(0, b't'), "1970-01-01 00:00:00 UTC");
        assert_eq!(stamp(1_796_003_421, b'a'), "20261130015021");
        assert_eq!(stamp(1_796_003_421, b'i'), "2026-11-30T01:50:21Z");
        assert_eq!(stamp(951_782_400, b't'), "2000-02-29 00:00:00 UTC");
    }

    #[test]
    fn json_escapes() {
        assert_eq!(js("a\"b\\c\nd\u{1}"), r#""a\"b\\c\nd\u0001""#);
    }

    #[test]
    fn body_shape() {
        let a = Alert { name: "AiServerWakeFailed", severity: "critical", reason: "no_boot", summary: "s", details: "d", description: "x" };
        assert_eq!(
            body(&a, 0),
            r#"[{"labels": {"alertname": "AiServerWakeFailed", "host": "ai-server", "severity": "critical", "source": "ai-server-waker", "at": "19700101000000", "reason": "no_boot"}, "annotations": {"summary": "s", "time": "1970-01-01 00:00:00 UTC", "details": "d", "description": "x"}, "startsAt": "1970-01-01T00:00:00Z", "endsAt": "1970-01-01T01:00:00Z"}]"#
        );
    }

    #[test]
    fn urls() {
        assert_eq!(parse_url("http://127.0.0.1:9093/"), Some(("127.0.0.1".into(), 9093, String::new())));
        assert_eq!(parse_url("http://am/x"), Some(("am".into(), 80, "/x".into())));
        assert_eq!(parse_url("https://am"), None);
        assert_eq!(parse_url(""), None);
    }

    #[test]
    fn textfile_lines() {
        let mut s = Stats { phase: 3, campaigns: 3, power_cycles: 2, failures: [1, 0, 0, 0, 0], ..Default::default() };
        s.last.insert("failure", 5);
        let t = textfile(&s);
        assert!(t.contains("ai_wake_phase{phase=\"broken\"} 1\n"));
        assert!(t.contains("ai_wake_phase{phase=\"idle\"} 0\n"));
        assert!(t.contains("ai_wake_failures_total{reason=\"no_boot\"} 1\n"));
        assert!(t.contains("ai_wake_failures_total{reason=\"model_not_loaded\"} 0\n"));
        assert!(t.contains("ai_wake_power_cycles_total 2\n"));
        assert!(t.contains("ai_wake_phase{phase=\"power_cycle\"} 0\n"));
        assert!(t.contains("ai_wake_last_event_timestamp_seconds{event=\"failure\"} 5\n"));
    }
}
