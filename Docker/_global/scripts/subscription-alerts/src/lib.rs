use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

pub type State = BTreeMap<String, Vec<String>>;

const STALE_DAYS: f64 = 7.0;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const PAGE: &str = "<a href=\"https://due-dates.holy-grail.ch/\">due dates page</a>";
const DATE_HINT: &str = "set the new date on the <a href=\"https://due-dates.holy-grail.ch/\">due dates page</a> (or <code>due-dates set &lt;id&gt; &lt;date&gt;</code> on fastpi).";
const LEAD: [i64; 3] = [30, 7, 0];
const DDNS_LEAD: [i64; 4] = [5, 3, 1, 0];

fn ddns_howto_text() -> String {
    format!(
        "Confirm at noip.com: log in, Dynamic DNS, confirm the hostname (or click the link in No-IP's mail).\nThen press \"Confirmed today\" on the {PAGE}, run <code>due-dates confirm &lt;id&gt;</code> on fastpi, or tell Claude \"No-IP confirmed\"."
    )
}

fn howto_text() -> String {
    format!("After renewing: {DATE_HINT} The bars and these warnings follow within 10 minutes.")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sub {
    pub name: String,
    pub kind: String,
    pub expires: Option<Date>,
    pub lifetime: bool,
    pub lead: Option<Vec<i64>>,
    pub ddns: bool,
    pub howto: Option<String>,
    pub reminder: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Yellow,
    Orange,
    Red1,
    Red,
    Expired,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Yellow => "yellow",
            Stage::Orange => "orange",
            Stage::Red1 => "red1",
            Stage::Red => "red",
            Stage::Expired => "expired",
        }
    }

    fn emoji(self) -> &'static str {
        match self {
            Stage::Yellow => "🟡",
            Stage::Orange => "🟠",
            _ => "🔴",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub stage: Stage,
    pub expires: Date,
    pub days: i64,
    pub items: Vec<Sub>,
}

pub fn zurich_today(now: Timestamp) -> Date {
    let tz = TimeZone::get("Europe/Zurich").expect("bundled time zone");
    now.to_zoned(tz).date()
}

pub fn stage_for(left: i64, lead: &[i64], ddns: bool) -> Option<Stage> {
    if left == -1 {
        return Some(Stage::Expired);
    }
    let mut lead = lead.to_vec();
    lead.sort_by(|a, b| b.cmp(a));
    let names = if ddns {
        [Stage::Yellow, Stage::Orange, Stage::Red1]
    } else {
        [Stage::Yellow, Stage::Orange, Stage::Orange]
    };
    let mut hit = None;
    for (i, d) in lead.iter().enumerate() {
        if left <= *d {
            hit = Some(if *d == 0 {
                Stage::Red
            } else {
                names[i.min(names.len() - 1)]
            });
        }
    }
    if left >= 0 { hit } else { None }
}

pub fn stage(left: i64, ddns: bool) -> Option<Stage> {
    stage_for(left, if ddns { &DDNS_LEAD } else { &LEAD }, ddns)
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn py_str_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => py_str_repr(s),
        Value::Array(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, x)| format!("{}: {}", py_str_repr(k), py_repr(x)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => py_repr(v),
    }
}

fn py_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

fn parse_date(v: &Value) -> Result<Date, String> {
    let Value::String(s) = v else {
        return Err(format!(
            "fromisoformat: argument must be str, not {}",
            py_type(v)
        ));
    };
    let b = s.as_bytes();
    let shaped = b.len() == 10 && b[4] == b'-' && b[7] == b'-';
    match s.parse::<Date>() {
        Ok(d) if shaped => Ok(d),
        _ => Err(format!("Invalid isoformat string: {}", py_str_repr(s))),
    }
}

fn domain_howto(i: &serde_json::Map<String, Value>) -> String {
    let d = py_str(&i["title"]);
    let place = if truthy(i.get("registrar")) {
        let renew = if truthy(i.get("renew")) {
            format!(" ({})", py_str(&i["renew"]))
        } else {
            String::new()
        };
        format!("Renew {d} at {}{renew}", py_str(&i["registrar"]))
    } else {
        format!("Renew {d} at its registrar")
    };
    let dns = if truthy(i.get("dns")) {
        format!("; {} only does the DNS", py_str(&i["dns"]))
    } else {
        String::new()
    };
    format!("{place}{dns}. Then {DATE_HINT}")
}

fn lead_list(v: &Value) -> Result<Vec<i64>, String> {
    match v {
        Value::Array(a) => a
            .iter()
            .map(|x| {
                x.as_i64()
                    .ok_or_else(|| format!("lead {}: not a whole number", py_repr(x)))
            })
            .collect(),
        v => Err(format!("lead {}: not a list", py_repr(v))),
    }
}

pub fn parse_due(text: &str) -> Result<Vec<Sub>, String> {
    let bad = |e: String| format!("not a due-dates list: {e}");
    let v: Value = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
    let items = match &v {
        Value::Object(m) => m.get("items").ok_or_else(|| bad("'items'".into()))?,
        Value::Array(_) => {
            return Err(bad(
                "list indices must be integers or slices, not str".into()
            ));
        }
        Value::String(_) => return Err(bad("string indices must be integers, not 'str'".into())),
        v => return Err(bad(format!("'{}' object is not subscriptable", py_type(v)))),
    };
    let items = match items {
        Value::Array(a) if !a.is_empty() => a,
        _ => return Err("empty due-dates list".into()),
    };
    let mut subs = vec![];
    for raw in items {
        let i = match raw {
            Value::Object(i) if i.contains_key("title") && i.contains_key("alert") => i,
            _ => return Err(format!("item {}: needs title and alert", py_repr(raw))),
        };
        if i["alert"] != "telegram" || !(truthy(i.get("lifetime")) || truthy(i.get("date"))) {
            continue;
        }
        let mut s = Sub {
            name: py_str(&i["title"]),
            kind: if truthy(i.get("category")) {
                py_str(&i["category"])
            } else {
                String::new()
            },
            ..Sub::default()
        };
        if truthy(i.get("lifetime")) {
            s.lifetime = true;
            subs.push(s);
            continue;
        }
        s.expires = Some(parse_date(&i["date"])?);
        s.lead = Some(if truthy(i.get("lead")) {
            lead_list(&i["lead"])?
        } else {
            LEAD.to_vec()
        });
        let kind = i.get("kind");
        if kind.is_some_and(|k| k == "ddns") {
            s.ddns = true;
            s.howto = Some(ddns_howto_text());
        } else if kind.is_some_and(|k| k == "domain") {
            s.howto = Some(domain_howto(i));
        } else if truthy(i.get("howto")) {
            s.howto = Some(format!("{} Then {DATE_HINT}", py_str(&i["howto"])));
        }
        if kind.is_some_and(|k| k == "reminder") {
            s.reminder = true;
        }
        subs.push(s);
    }
    Ok(subs)
}

fn key(name: &str, expires: Date) -> String {
    format!("{name}|{expires}")
}

pub fn pending(subs: &[Sub], today: Date, state: &State) -> Vec<Group> {
    let mut groups: Vec<((Stage, Date, bool), Group)> = vec![];
    for s in subs {
        let Some(expires) = s.expires.filter(|_| !s.lifetime) else {
            continue;
        };
        let left = i64::from(today.until(expires).expect("date span").get_days());
        let lead = match &s.lead {
            Some(l) if !l.is_empty() => l.as_slice(),
            _ if s.ddns => &DDNS_LEAD,
            _ => &LEAD,
        };
        let Some(st) = stage_for(left, lead, s.ddns) else {
            continue;
        };
        if state
            .get(&key(&s.name, expires))
            .is_some_and(|done| done.iter().any(|x| x == st.as_str()))
        {
            continue;
        }
        let k = (st, expires, s.ddns);
        match groups.iter_mut().find(|(gk, _)| *gk == k) {
            Some((_, g)) => g.items.push(s.clone()),
            None => groups.push((
                k,
                Group {
                    stage: st,
                    expires,
                    days: left,
                    items: vec![s.clone()],
                },
            )),
        }
    }
    let mut out: Vec<Group> = groups.into_iter().map(|(_, g)| g).collect();
    out.sort_by(|a, b| (a.expires, a.stage.as_str()).cmp(&(b.expires, b.stage.as_str())));
    out
}

pub fn mark(state: &mut State, group: &Group) {
    for s in &group.items {
        state
            .entry(key(&s.name, group.expires))
            .or_default()
            .push(group.stage.as_str().into());
    }
}

pub fn prune(state: &mut State, subs: &[Sub]) {
    let live: HashSet<String> = subs
        .iter()
        .filter(|s| !s.lifetime)
        .filter_map(|s| s.expires.map(|e| key(&s.name, e)))
        .collect();
    state.retain(|k, _| live.contains(k));
}

pub fn is_stale(age_days: f64) -> bool {
    age_days > STALE_DAYS
}

fn ddns_howto(st: Stage) -> String {
    match st {
        Stage::Red => format!(
            "Last day: confirm now or No-IP deletes the hostname today.\n{}",
            ddns_howto_text()
        ),
        Stage::Expired => format!(
            "Deadline passed: re-create the hostname at No-IP (noip.com, Dynamic DNS), point it at the WAN address.\nThen press \"Confirmed today\" on the {PAGE}."
        ),
        _ => ddns_howto_text(),
    }
}

fn plural(d: i64) -> &'static str {
    if d == 1 { "" } else { "s" }
}

fn headline(group: &Group) -> (String, String) {
    let (items, st, d) = (&group.items, group.stage, group.days);
    let n = items.len();
    let mut subject = if n == 1 {
        items[0].name.clone()
    } else {
        format!("{n} subscriptions")
    };
    let when = if items.iter().all(|s| s.ddns) {
        subject = "No-IP confirm".into();
        match st {
            Stage::Expired => "deadline passed".into(),
            Stage::Red => "last day".into(),
            _ => format!("due in {d} day{}", plural(d)),
        }
    } else if items.iter().all(|s| s.reminder) {
        match st {
            Stage::Expired => "was due yesterday".into(),
            Stage::Red => "due today".into(),
            _ => format!("due in {d} day{}", plural(d)),
        }
    } else if st == Stage::Expired {
        "expired yesterday".into()
    } else if st == Stage::Red {
        if n == 1 { "ends today" } else { "end today" }.into()
    } else {
        format!(
            "{} in {d} day{}",
            if n == 1 { "ends" } else { "end" },
            plural(d)
        )
    };
    (subject, when)
}

fn day_text(e: Date) -> String {
    format!(
        "{}, {} {} {}",
        WEEKDAYS[e.weekday().to_monday_zero_offset() as usize],
        e.day(),
        MONTHS[e.month() as usize - 1],
        e.year()
    )
}

fn names(group: &Group) -> String {
    group
        .items
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn digest_text(group: &Group) -> String {
    let (subject, when) = headline(group);
    let names = if group.items.len() > 1 {
        format!(": {}", names(group))
    } else {
        String::new()
    };
    format!("{subject} {when} ({}){names}", day_text(group.expires))
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

pub fn render(group: &Group, cache_age_days: f64) -> String {
    let (items, st) = (&group.items, group.stage);
    let (subject, when) = headline(group);
    let prefix = match st {
        Stage::Expired if items.iter().all(|s| s.ddns) => "deadline was ",
        Stage::Expired => "ended ",
        _ => "",
    };
    let mut lines = vec![
        format!("{} <b>{} {when}</b>", st.emoji(), escape(&subject)),
        String::new(),
        format!("📅 {prefix}{}", day_text(group.expires)),
    ];
    for s in items {
        let kind = if s.kind.is_empty() {
            String::new()
        } else {
            format!(" · {}", escape(&s.kind))
        };
        lines.push(format!("• <b>{}</b>{kind}", escape(&s.name)));
    }
    let age = cache_age_days as i64;
    if is_stale(cache_age_days) {
        lines.push(format!(
            "⚠️ Due-date list is {age} days old (due-dates build failing)"
        ));
    }
    let mut howto: Vec<String> = vec![];
    if items.iter().any(|s| s.howto.is_none()) {
        howto.push(howto_text());
    }
    for s in items {
        if let Some(h) = &s.howto {
            howto.push(if s.ddns { ddns_howto(st) } else { h.clone() });
        }
    }
    let mut details = howto.join("\n");
    if 1 <= age && !is_stale(cache_age_days) {
        details.push_str(&format!("\nDue-date list is {age} day{} old.", plural(age)));
    }
    lines.push(String::new());
    lines.push(format!("<blockquote expandable>{details}</blockquote>"));
    lines.join("\n")
}

pub fn test_message() -> String {
    "🧪 <b>Test: Example Service ends in 30 days</b>\n\n📅 Wed, 18 Nov 2026\n• <b>Example Service</b> · indexer\n\n<blockquote expandable>Test of the subscription alert path (sent by hand, not a real deadline).</blockquote>".into()
}

fn epoch_secs(t: Timestamp) -> f64 {
    t.as_second() as f64 + f64::from(t.subsec_nanosecond()) / 1e9
}

pub fn list_age_days(text: &str, now: f64) -> Result<f64, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let generated = v.get("generated").ok_or("'generated'")?;
    let Value::String(raw) = generated else {
        return Err(format!(
            "'{}' object has no attribute 'replace'",
            py_type(generated)
        ));
    };
    let s = raw.replace('Z', "+00:00");
    let gen_at = match s.parse::<Timestamp>() {
        Ok(t) => t,
        Err(_) => s
            .parse::<DateTime>()
            .ok()
            .and_then(|dt| dt.to_zoned(TimeZone::system()).ok())
            .map(|z: Zoned| z.timestamp())
            .ok_or_else(|| format!("Invalid isoformat string: {}", py_str_repr(&s)))?,
    };
    Ok((now - epoch_secs(gen_at)) / 86400.0)
}

pub fn send_oob(oob: &Path, msg: &str) -> io::Result<bool> {
    Ok(Command::new(oob).arg(msg).status()?.success())
}

pub fn notify_digest(notify: &Path, text: &str) -> io::Result<bool> {
    Ok(Command::new(notify)
        .args(["digest", "subscription-alerts", text])
        .status()?
        .success())
}

fn os_error(e: &io::Error, path: &Path) -> String {
    let text = e.to_string();
    let strerror = text.split(" (os error").next().unwrap_or(&text);
    match e.raw_os_error() {
        Some(n) => format!(
            "[Errno {n}] {strerror}: {}",
            py_str_repr(&path.to_string_lossy())
        ),
        None => text,
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

pub fn state_json(state: &State) -> String {
    if state.is_empty() {
        return "{}".into();
    }
    let entries: Vec<String> = state
        .iter()
        .map(|(k, v)| {
            let list = if v.is_empty() {
                "[]".into()
            } else {
                format!(
                    "[\n{}\n ]",
                    v.iter()
                        .map(|s| format!("  {}", json_str(s)))
                        .collect::<Vec<_>>()
                        .join(",\n")
                )
            };
            format!(" {}: {list}", json_str(k))
        })
        .collect();
    format!("{{\n{}\n}}", entries.join(",\n"))
}

pub fn run(
    state_dir: &Path,
    due_json: &Path,
    send: &mut dyn FnMut(&str) -> io::Result<bool>,
    today: Date,
    now: f64,
    note: &mut dyn FnMut(&str) -> io::Result<bool>,
) -> i32 {
    let state_file = state_dir.join("state.json");
    if let Err(e) = fs::create_dir_all(state_dir) {
        eprintln!("subscription-alerts: {}", os_error(&e, state_dir));
        return 1;
    }
    let loaded = fs::read_to_string(due_json)
        .map_err(|e| os_error(&e, due_json))
        .and_then(|text| Ok((parse_due(&text)?, list_age_days(&text, now)?)));
    let (subs, age) = match loaded {
        Ok(x) => x,
        Err(e) => {
            eprintln!("subscription-alerts: {} unusable: {e}", due_json.display());
            return 1;
        }
    };
    if is_stale(age) {
        eprintln!(
            "subscription-alerts: due-date list is {} days old (due-dates build failing)",
            age as i64
        );
    }
    let mut state: State = fs::read_to_string(&state_file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut failed = 0;
    for g in pending(&subs, today, &state) {
        let digest = g.stage == Stage::Yellow;
        let done = if digest {
            note(&digest_text(&g))
        } else {
            send(&render(&g, age))
        };
        match done {
            Ok(true) => {
                mark(&mut state, &g);
                println!(
                    "subscription-alerts: {} {} for {} ({})",
                    if digest { "digest note" } else { "sent" },
                    g.stage.as_str(),
                    names(&g),
                    g.expires
                );
            }
            Ok(false) => {
                failed += 1;
                eprintln!(
                    "subscription-alerts: send failed for {} {}",
                    g.stage.as_str(),
                    g.expires
                );
            }
            Err(e) => {
                eprintln!("subscription-alerts: {e}");
                return 1;
            }
        }
    }
    prune(&mut state, &subs);
    if let Err(e) = fs::write(&state_file, state_json(&state)) {
        eprintln!("subscription-alerts: {}", os_error(&e, &state_file));
        return 1;
    }
    i32::from(failed > 0)
}

#[cfg(test)]
mod tests;
