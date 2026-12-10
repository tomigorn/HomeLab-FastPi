use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

pub const CAP: f64 = 99999.0;
pub const YELLOW: f64 = 90000.0;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const HOWTO: &str = "Update after checking the balance on MAM or spending points:\n\
<code>due-dates mam set 51655</code> (current balance)\n\
<code>due-dates mam spent 25000</code> (after spending)\n\
<code>due-dates mam rate 309.9</code> (new points per hour)\n\
<code>due-dates mam status</code>";
pub const PAGE_URL: &str = "https://due-dates.holy-grail.ch";
const SET_CMD: &str = "<code>due-dates mam set &lt;balance&gt; --rate &lt;points/hour&gt;</code>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Yellow,
    Red,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Yellow => "yellow",
            Stage::Red => "red",
        }
    }

    fn emoji(self) -> &'static str {
        match self {
            Stage::Yellow => "🟡",
            Stage::Red => "🔴",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub epoch: u64,
    #[serde(default)]
    pub last_alert: Option<String>,
    pub points: f64,
    pub rate: f64,
    #[serde(with = "pyiso")]
    pub updated: Timestamp,
}

// Same text as Python's datetime.isoformat() in UTC, so the old tool can still read the file.
mod pyiso {
    use jiff::Timestamp;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(t: &Timestamp, s: S) -> Result<S::Ok, S::Error> {
        let micros = t.subsec_nanosecond() / 1000;
        let frac = if micros == 0 {
            String::new()
        } else {
            format!(".{micros:06}")
        };
        s.serialize_str(&format!("{}{frac}+00:00", t.strftime("%Y-%m-%dT%H:%M:%S")))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Timestamp, D::Error> {
        String::deserialize(d)?.parse().map_err(D::Error::custom)
    }
}

pub type Res<T> = Result<T, String>;

fn zurich() -> TimeZone {
    TimeZone::get("Europe/Zurich").expect("bundled time zone database")
}

fn py_repr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

fn underscores_ok(t: &str) -> bool {
    let b = t.as_bytes();
    b.iter().enumerate().all(|(i, &c)| {
        c != b'_'
            || (i > 0 && i + 1 < b.len() && b[i - 1].is_ascii_digit() && b[i + 1].is_ascii_digit())
    })
}

pub fn parse_number(text: &str) -> Res<f64> {
    let cleaned = text.replace([',', '\''], "");
    let t = cleaned.trim();
    let bad = || format!("not a number: {}", py_repr(text));
    if !underscores_ok(t) {
        return Err(bad());
    }
    match t.replace('_', "").parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(bad()),
    }
}

pub fn commas(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub fn fmt0(v: f64) -> String {
    commas(v.round_ties_even() as i64)
}

fn trim_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

// Python's format(v, "g").
pub fn g(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v.is_nan() {
            "nan".into()
        } else if v.is_infinite() {
            if v > 0.0 { "inf".into() } else { "-inf".into() }
        } else {
            "0".into()
        };
    }
    let sci = format!("{v:.5e}");
    let (mant, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent");
    if (-4..6).contains(&exp) {
        trim_zeros(&format!("{:.*}", (5 - exp) as usize, v))
    } else {
        format!(
            "{}e{}{:02}",
            trim_zeros(mant),
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    }
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

pub fn estimate(s: &State, now: Timestamp) -> f64 {
    let hours = (now.duration_since(s.updated).as_secs_f64() / 3600.0).max(0.0);
    CAP.min(s.points + s.rate * hours)
}

pub fn crossing(s: &State, threshold: f64) -> Timestamp {
    let secs = (threshold - s.points) / s.rate * 3600.0;
    SignedDuration::try_from_secs_f64(secs)
        .ok()
        .and_then(|d| s.updated.checked_add(d).ok())
        .unwrap_or(if secs > 0.0 {
            Timestamp::MAX
        } else {
            Timestamp::MIN
        })
}

pub fn new_state(points: f64, rate: f64, now: Timestamp, epoch: u64) -> State {
    State {
        points,
        rate,
        updated: now,
        epoch,
        last_alert: None,
    }
}

pub fn require(s: Option<&State>) -> Res<&State> {
    s.ok_or_else(|| "no state yet: run due-dates mam set N --rate R".to_string())
}

fn balance(v: f64) -> Res<f64> {
    if (0.0..=CAP).contains(&v) {
        Ok(v)
    } else {
        Err(format!("balance must be between 0 and {}", fmt0(CAP)))
    }
}

fn rate(v: f64) -> Res<f64> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err("rate must be greater than 0".into())
    }
}

pub fn cmd_set(
    s: Option<&State>,
    points: f64,
    now: Timestamp,
    new_rate: Option<f64>,
) -> Res<State> {
    balance(points)?;
    let r = match new_rate {
        Some(r) => r,
        None => require(s)?.rate,
    };
    Ok(new_state(
        points,
        rate(r)?,
        now,
        s.map_or(0, |s| s.epoch) + 1,
    ))
}

pub fn cmd_reset(s: Option<&State>, now: Timestamp) -> Res<State> {
    cmd_set(s, 0.0, now, None)
}

pub fn cmd_spent(s: Option<&State>, amount: f64, now: Timestamp) -> Res<State> {
    let s = require(s)?;
    if amount <= 0.0 {
        return Err("amount must be greater than 0".into());
    }
    let est = estimate(s, now);
    if amount > est {
        return Err(format!(
            "cannot spend more than the estimate ({})",
            commas(est as i64)
        ));
    }
    Ok(new_state(est - amount, s.rate, now, s.epoch + 1))
}

pub fn cmd_rate(s: Option<&State>, new_rate: f64, now: Timestamp) -> Res<State> {
    let s = require(s)?;
    let mut n = new_state(estimate(s, now), rate(new_rate)?, now, s.epoch + 1);
    n.last_alert = s.last_alert.clone();
    Ok(n)
}

pub fn alert_day(now: Timestamp) -> String {
    now.to_zoned(zurich()).date().to_string()
}

pub fn due(s: &State, now: Timestamp) -> Option<Stage> {
    if s.last_alert.as_deref() == Some(alert_day(now).as_str()) {
        return None;
    }
    let est = estimate(s, now);
    if est >= CAP {
        Some(Stage::Red)
    } else if est >= YELLOW {
        Some(Stage::Yellow)
    } else {
        None
    }
}

pub fn fmt_when(t: Timestamp) -> String {
    let z = t.to_zoned(zurich());
    let wd = WEEKDAYS[z.weekday().to_monday_zero_offset() as usize];
    format!(
        "{wd}, {} {} {} {:02}:{:02}",
        z.day(),
        MONTHS[z.month() as usize - 1],
        z.year(),
        z.hour(),
        z.minute()
    )
}

pub fn fmt_days(hours: f64) -> String {
    let d = hours / 24.0;
    if d < 1.0 {
        return "less than a day".into();
    }
    let r = d.round_ties_even() as i64;
    format!("about {r} day{}", if r == 1 { "" } else { "s" })
}

pub fn render(stage: Stage, s: &State, now: Timestamp, preview: bool) -> String {
    let est = estimate(s, now);
    let est_i = commas(est as i64);
    let prefix = if preview { "🧪 Preview: " } else { "" };
    let cap = fmt0(CAP);
    let cap_line = format!("📅 cap reached ≈ {}", fmt_when(crossing(s, CAP)));
    let (title, bullets, crossed) = match stage {
        Stage::Yellow => (
            format!(
                "≈ {est_i} MAM points, {} until the cap of {cap}",
                fmt_days((CAP - est) / s.rate)
            ),
            [
                format!("• <b>≈ {est_i}</b> points, +{}/h", g(s.rate)),
                "• Spend some before the cap".to_string(),
            ],
            format!(
                "{} crossed ≈ {}",
                fmt0(YELLOW),
                fmt_when(crossing(s, YELLOW))
            ),
        ),
        Stage::Red => (
            format!("≈ {cap} MAM points, points are being wasted"),
            [
                format!("• <b>≈ {cap}</b> points, no more are earned"),
                "• Spend them now".to_string(),
            ],
            format!("cap of {cap} crossed ≈ {}", fmt_when(crossing(s, CAP))),
        ),
    };
    let details = format!(
        "Estimate only, no contact with MAM: {} points at {}/h as of {}. {crossed}.\n{HOWTO}",
        fmt0(s.points),
        g(s.rate),
        fmt_when(s.updated)
    );
    let mut lines = vec![
        format!("{prefix}{} <b>{}</b>", stage.emoji(), html_escape(&title)),
        String::new(),
        cap_line,
    ];
    lines.extend(bullets);
    lines.extend([
        String::new(),
        format!("<blockquote expandable>{details}</blockquote>"),
        PAGE_URL.to_string(),
        SET_CMD.to_string(),
    ]);
    lines.join("\n")
}

pub fn check(mut s: State, now: Timestamp, mut send: impl FnMut(&str) -> bool) -> State {
    if let Some(stage) = due(&s, now) {
        if send(&render(stage, &s, now, false)) {
            s.last_alert = Some(alert_day(now));
            println!("due-dates: mam sent {}", stage.name());
        } else {
            eprintln!("due-dates: mam send failed for {}", stage.name());
        }
    }
    s
}

pub fn rows(s: &State, now: Timestamp) -> Vec<(String, String)> {
    let est = estimate(s, now);
    let mut rows = vec![
        (
            "Estimate now".to_string(),
            format!("≈ {} points (cap {})", commas(est as i64), fmt0(CAP)),
        ),
        (
            "Last known".to_string(),
            format!("{} points at {}", fmt0(s.points), fmt_when(s.updated)),
        ),
        (
            "Rate".to_string(),
            format!("{} points/hour ({}/day)", g(s.rate), fmt0(s.rate * 24.0)),
        ),
    ];
    for (label, thr) in [(fmt0(YELLOW), YELLOW), (format!("cap {}", fmt0(CAP)), CAP)] {
        let when = fmt_when(crossing(s, thr));
        let value = if est >= thr {
            format!("reached ≈ {when}")
        } else {
            format!("≈ {when} ({})", fmt_days((thr - est) / s.rate))
        };
        rows.push((label, value));
    }
    rows
}

pub fn status_text(s: &State, now: Timestamp) -> String {
    rows(s, now)
        .iter()
        .map(|(l, v)| format!("{:<16}{v}", format!("{l}:")))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use jiff::SignedDuration;

    pub fn t0() -> Timestamp {
        "2026-10-26T14:15:00Z".parse().unwrap()
    }

    pub fn h(n: f64) -> Timestamp {
        t0() + SignedDuration::from_secs_f64(n * 3600.0)
    }

    pub fn st_full(points: f64, rate: f64, epoch: u64) -> State {
        State {
            points,
            rate,
            updated: t0(),
            epoch,
            last_alert: None,
        }
    }

    pub fn st() -> State {
        st_full(51655.0, 309.9, 1)
    }

    fn pts(points: f64) -> State {
        st_full(points, 309.9, 1)
    }

    #[test]
    fn estimate_math() {
        assert_eq!(estimate(&st(), t0()), 51655.0);
        assert!((estimate(&st(), h(10.0)) - (51655.0 + 3099.0)).abs() < 1e-6);
    }

    #[test]
    fn estimate_clamped_at_cap() {
        assert_eq!(estimate(&st(), h(100000.0)), CAP);
        assert_eq!(CAP, 99999.0);
    }

    #[test]
    fn estimate_never_before_timestamp() {
        assert_eq!(estimate(&st(), h(-5.0)), 51655.0);
    }

    #[test]
    fn crossing_time() {
        let t = crossing(&st(), 90000.0);
        let hours = t.duration_since(t0()).as_secs_f64() / 3600.0;
        assert!((hours - (90000.0 - 51655.0) / 309.9).abs() < 1e-6);
        assert!(crossing(&pts(95000.0), 90000.0) < t0());
    }

    #[test]
    fn set_new_epoch() {
        let s = cmd_set(Some(&st_full(51655.0, 309.9, 3)), 1000.0, h(1.0), None).unwrap();
        assert_eq!((s.points, s.epoch, s.last_alert.clone()), (1000.0, 4, None));
        assert_eq!(s.rate, 309.9);
        assert_eq!(s.updated, h(1.0));
    }

    #[test]
    fn set_needs_rate_when_no_state() {
        assert!(cmd_set(None, 10.0, t0(), None).is_err());
        let s = cmd_set(None, 10.0, t0(), Some(5.0)).unwrap();
        assert_eq!((s.rate, s.epoch), (5.0, 1));
    }

    #[test]
    fn reset_is_set_zero() {
        let s = cmd_reset(Some(&st()), h(1.0)).unwrap();
        assert_eq!((s.points, s.epoch), (0.0, 2));
    }

    #[test]
    fn spent_subtracts_estimate() {
        let s = cmd_spent(Some(&st()), 25000.0, h(10.0)).unwrap();
        assert!((s.points - (51655.0 + 3099.0 - 25000.0)).abs() < 1e-6);
        assert_eq!((s.updated, s.epoch, s.last_alert), (h(10.0), 2, None));
    }

    #[test]
    fn spent_from_capped_estimate() {
        assert_eq!(
            cmd_spent(Some(&st()), 10000.0, h(100000.0)).unwrap().points,
            89999.0
        );
    }

    #[test]
    fn rate_rebaselines() {
        let s = cmd_rate(Some(&st()), 100.0, h(10.0)).unwrap();
        assert!((s.points - (51655.0 + 3099.0)).abs() < 1e-6);
        assert_eq!((s.rate, s.epoch), (100.0, 2));
    }

    #[test]
    fn validation() {
        let s = st();
        assert!(cmd_set(Some(&s), -1.0, t0(), None).is_err());
        assert!(cmd_set(Some(&s), 100000.0, t0(), None).is_err());
        assert!(cmd_set(Some(&s), f64::NAN, t0(), None).is_err());
        assert!(cmd_spent(Some(&s), 0.0, t0()).is_err());
        assert!(cmd_spent(Some(&s), -5.0, t0()).is_err());
        assert!(cmd_spent(Some(&s), 60000.0, t0()).is_err());
        assert!(cmd_rate(Some(&s), 0.0, t0()).is_err());
        assert!(cmd_rate(Some(&s), -2.0, t0()).is_err());
        assert!(cmd_rate(Some(&s), f64::INFINITY, t0()).is_err());
        assert!(cmd_rate(None, 5.0, t0()).is_err());
        assert_eq!(parse_number("51,655"), Ok(51655.0));
        assert!(parse_number("abc").is_err());
    }

    #[test]
    fn due_every_day_until_new_epoch() {
        let mut s = pts(89000.0);
        assert_eq!(due(&s, t0()), None);
        assert_eq!(due(&s, h(4.0)), Some(Stage::Yellow));
        s.last_alert = Some(alert_day(h(4.0)));
        assert_eq!(due(&s, h(5.0)), None);
        assert_eq!(due(&s, h(28.0)), Some(Stage::Yellow));
        assert_eq!(due(&s, h(40.0)), Some(Stage::Red));
        s.last_alert = Some(alert_day(h(40.0)));
        assert_eq!(due(&s, h(41.0)), None);
        assert_eq!(due(&s, h(400.0)), Some(Stage::Red));
    }

    #[test]
    fn both_crossed_in_one_night_sends_only_red() {
        assert_eq!(due(&pts(89000.0), h(100.0)), Some(Stage::Red));
    }

    #[test]
    fn alert_day_is_zurich_date() {
        assert_eq!(
            alert_day("2026-11-23T23:30:00Z".parse().unwrap()),
            "2026-11-24"
        );
    }

    #[test]
    fn check_sends_daily() {
        let mut sent: Vec<String> = vec![];
        macro_rules! run {
            ($s:expr, $at:expr) => {
                check($s, $at, |m| {
                    sent.push(m.to_string());
                    true
                })
            };
        }
        let s2 = run!(pts(89000.0), h(4.0));
        assert_eq!(sent.len(), 1);
        assert_eq!(s2.last_alert, Some(alert_day(h(4.0))));
        let s3 = run!(s2, h(5.0));
        assert_eq!(sent.len(), 1);
        let s4 = run!(s3, h(28.0));
        assert_eq!(sent.len(), 2);
        assert!(sent[1].starts_with("🟡"));
        let s5 = run!(s4, h(52.0));
        let s6 = run!(s5, h(76.0));
        assert_eq!(sent.len(), 4);
        assert!(sent[1].starts_with("🟡"));
        assert!(sent[2].starts_with("🔴") && sent[3].starts_with("🔴"));
        assert_eq!(s6.last_alert, Some(alert_day(h(76.0))));
    }

    #[test]
    fn old_state_without_last_alert() {
        let json = r#"{"points": 89000, "rate": 309.9, "updated": "2026-10-26T14:15:00+00:00", "epoch": 1, "alerted": ["yellow"]}"#;
        let s: State = serde_json::from_str(json).unwrap();
        assert_eq!(due(&s, h(4.0)), Some(Stage::Yellow));
    }

    #[test]
    fn failed_send_retried() {
        let s2 = check(pts(89000.0), h(4.0), |_| false);
        assert_eq!(s2.last_alert, None);
        assert_eq!(due(&s2, h(5.0)), Some(Stage::Yellow));
    }

    #[test]
    fn new_epoch_stops_alerts_and_realerts() {
        let mut n = 0;
        let s = check(pts(89000.0), h(4.0), |_| {
            n += 1;
            true
        });
        let s = cmd_set(Some(&s), 49.0, h(5.0), None).unwrap();
        assert_eq!(s.last_alert, None);
        check(s.clone(), h(29.0), |_| {
            n += 1;
            true
        });
        assert_eq!(n, 1);
        let s = cmd_set(Some(&s), 89000.0, h(30.0), None).unwrap();
        check(s, h(34.0), |_| {
            n += 1;
            true
        });
        assert_eq!(n, 2);
    }

    #[test]
    fn rate_keeps_daily_alerts_without_double_send() {
        let s = check(pts(95000.0), h(1.0), |_| true);
        let s = cmd_rate(Some(&s), 100.0, h(2.0)).unwrap();
        assert_eq!(due(&s, h(3.0)), None);
        assert_eq!(due(&s, h(26.0)), Some(Stage::Yellow));
    }

    #[test]
    fn messages_end_with_set_command() {
        for (stage, p, at) in [
            (Stage::Yellow, 89000.0, h(4.0)),
            (Stage::Red, 95000.0, h(40.0)),
        ] {
            let m = render(stage, &pts(p), at, false);
            assert!(m.ends_with(
                "<code>due-dates mam set &lt;balance&gt; --rate &lt;points/hour&gt;</code>"
            ));
        }
    }

    #[test]
    fn yellow_message_layout() {
        let m = render(Stage::Yellow, &pts(89000.0), h(4.0), true);
        let lines: Vec<&str> = m.split('\n').collect();
        assert!(lines[0].starts_with("🧪 Preview: 🟡 <b>") && lines[0].ends_with("</b>"));
        assert!(lines[1].is_empty() && lines[2].starts_with("📅"));
        assert!(lines.iter().any(|l| l.starts_with("• ")));
        assert!(m.contains("99,999") && m.contains("day") && m.contains("<blockquote expandable>"));
        assert!(
            m.contains("309.9")
                && m.contains("due-dates mam set")
                && m.contains("due-dates mam spent")
        );
    }

    #[test]
    fn red_message() {
        let m = render(Stage::Red, &pts(95000.0), h(40.0), false);
        assert!(m.starts_with("🔴 <b>") && m.contains("wasted") && !m.contains("Preview"));
    }

    #[test]
    fn zurich_dates_dst_safe() {
        assert!(fmt_when("2026-10-25T00:30:00Z".parse().unwrap()).ends_with("02:30"));
        assert!(fmt_when("2026-10-25T02:30:00Z".parse().unwrap()).ends_with("03:30"));
        assert!(fmt_when("2026-07-01T22:30:00Z".parse().unwrap()).starts_with("Thu, 2 Jul 2026"));
    }

    #[test]
    fn status_text_lines() {
        let t = status_text(&st(), t0());
        assert!(
            t.contains("51,655")
                && t.contains("309.9")
                && t.contains("90,000")
                && t.contains("99,999")
        );
    }

    #[test]
    fn alert_links_the_page_above_the_set_command() {
        for (stage, p, at) in [
            (Stage::Yellow, 89000.0, h(4.0)),
            (Stage::Red, 95000.0, h(40.0)),
        ] {
            let m = render(stage, &pts(p), at, false);
            let lines: Vec<&str> = m.split('\n').collect();
            assert_eq!(lines[lines.len() - 2], "https://due-dates.holy-grail.ch");
        }
    }
}
