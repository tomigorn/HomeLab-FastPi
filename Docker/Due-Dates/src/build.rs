use crate::file::{Entry, Fetched, Source};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub category: String,
    pub date: Option<String>,
    pub lifetime: bool,
    pub source: String,
    pub lead: Vec<i64>,
    pub alert: String,
    pub show: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub howto: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registrar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub version: u32,
    pub generated: String,
    pub items: Vec<Item>,
}

const DDNS_DAYS: i64 = 30;

type DateAndSource = (String, String);
type Sample = (String, Vec<(String, String)>, f64);

fn zurich() -> TimeZone {
    TimeZone::get("Europe/Zurich").expect("bundled time zone database")
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

// Python: re.findall(r'(\w+)="((?:[^"\\]|\\.)*)"', labels), later keys win.
fn labels(text: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(String, String)> = vec![];
    let mut i = 0;
    while i < chars.len() {
        if !word(chars[i]) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && word(chars[j]) {
            j += 1;
        }
        if chars.get(j) == Some(&'=') && chars.get(j + 1) == Some(&'"') {
            let mut k = j + 2;
            let mut value = String::new();
            let mut closed = false;
            while k < chars.len() {
                match chars[k] {
                    '"' => {
                        closed = true;
                        break;
                    }
                    '\\' if k + 1 < chars.len() => {
                        value.push('\\');
                        value.push(chars[k + 1]);
                        k += 2;
                    }
                    c => {
                        value.push(c);
                        k += 1;
                    }
                }
            }
            if closed {
                let key: String = chars[i..j].iter().collect();
                match out.iter_mut().find(|(k2, _)| *k2 == key) {
                    Some(slot) => slot.1 = value,
                    None => out.push((key, value)),
                }
                i = k + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

// Python: LINE = r"^([a-zA-Z_:][a-zA-Z0-9_:]*)(?:\{(.*)\})?\s+(\S+)", value through float().
fn prom(text: &str) -> Vec<Sample> {
    let mut out = vec![];
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let name_len = line
            .char_indices()
            .take_while(|(i, c)| {
                c.is_ascii_alphabetic() || *c == '_' || *c == ':' || (*i > 0 && c.is_ascii_digit())
            })
            .count();
        if name_len == 0 {
            continue;
        }
        let (name, mut rest) = line.split_at(name_len);
        let mut labs = "";
        if rest.starts_with('{')
            && let Some(close) = rest.rfind('}')
        {
            labs = &rest[1..close];
            rest = &rest[close + 1..];
        }
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(value) = rest.split_whitespace().next() else {
            continue;
        };
        let Some(v) = py_float(value) else { continue };
        out.push((name.to_string(), labels(labs), v));
    }
    out
}

fn py_float(s: &str) -> Option<f64> {
    let t = s.to_ascii_lowercase();
    let t = t.strip_prefix('+').unwrap_or(&t);
    if t.ends_with('.') && t.len() > 1 {
        return format!("{t}0").parse().ok();
    }
    t.parse().ok()
}

fn day(ts: f64) -> String {
    let t = Timestamp::from_second(ts.floor() as i64).unwrap_or(Timestamp::MAX);
    t.to_zoned(zurich()).date().to_string()
}

fn upsert<T>(list: &mut Vec<(String, T)>, key: &str, v: T) {
    match list.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = v,
        None => list.push((key.to_string(), v)),
    }
}

fn lab<'a>(l: &'a [(String, String)], k: &str) -> Option<&'a str> {
    l.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

pub fn fetch_textfiles(dir: &Path) -> Fetched {
    let mut f = Fetched::default();
    for (name, l, v) in prom(&read(&dir.join("status_certs.prom"))) {
        if name == "tls_cert_not_after_timestamp_seconds"
            && let Some(host) = lab(&l, "host")
        {
            upsert(&mut f.tls, host, day(v));
        }
    }
    let mut rdap: Vec<(String, DateAndSource)> = vec![];
    for (name, l, v) in prom(&read(&dir.join("status_domains.prom"))) {
        if name == "domain_expiry_timestamp_seconds"
            && let Some(domain) = lab(&l, "domain")
        {
            upsert(
                &mut rdap,
                domain,
                (day(v), lab(&l, "source").unwrap_or("rdap").to_string()),
            );
        }
    }
    f.rdap = rdap.into_iter().map(|(k, (d, s))| (k, d, s)).collect();
    for (name, l, v) in prom(&read(&dir.join("authentik_tokens.prom"))) {
        if name == "authentik_token_expires_timestamp_seconds"
            && v > 0.0
            && let Some(id) = lab(&l, "identifier")
        {
            upsert(&mut f.authentik, id, day(v));
        }
    }
    f
}

fn category(e: &Entry) -> String {
    let extra = |k: &str| {
        e.extra
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    };
    match e.kind.as_str() {
        "domain" => {
            let mut c = "domain".to_string();
            if let Some(r) = extra("registrar") {
                c += &format!(", {r}");
            }
            if let Some(d) = extra("dns") {
                c += &format!(" (DNS {d})");
            }
            c
        }
        "ddns" => "No-IP hostname".into(),
        _ => e.category.clone().unwrap_or_default(),
    }
}

fn item(e: &Entry, f: &Fetched) -> Item {
    let mut source = e.source.clone();
    let date = if let Some(d) = e.date {
        source = "manual".into();
        Some(d.to_string())
    } else if let (true, Some(c)) = (e.kind == "ddns", e.confirmed) {
        Some((c + jiff::Span::new().days(DDNS_DAYS)).to_string())
    } else if let Some((_, d, s)) = f
        .rdap
        .iter()
        .find(|(k, _, _)| e.source == "rdap" && *k == e.title)
    {
        source = s.clone();
        Some(d.clone())
    } else {
        None
    };
    let lead = e.lead.clone().unwrap_or_else(|| {
        if e.kind == "ddns" {
            vec![5, 3, 1, 0]
        } else {
            vec![30, 7, 0]
        }
    });
    let alert = e.alert.clone().unwrap_or_else(|| {
        if e.kind == "info" {
            "none".into()
        } else {
            "telegram".into()
        }
    });
    let extra = |k: &str| {
        e.extra
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
    };
    Item {
        id: e.id.clone(),
        title: e.title.clone(),
        kind: e.kind.clone(),
        category: category(e),
        date,
        lifetime: e.lifetime,
        source,
        lead,
        alert,
        show: e.show.clone(),
        confirmed: if e.kind == "ddns" {
            e.confirmed.map(|c| c.to_string())
        } else {
            None
        },
        url: extra("url"),
        notes: extra("notes"),
        howto: extra("howto"),
        registrar: extra("registrar"),
        renew: extra("renew"),
        dns: extra("dns"),
    }
}

fn fetched_item(
    id: String,
    title: String,
    kind: &str,
    category: &str,
    date: &str,
    source: &str,
    lead: Vec<i64>,
) -> Item {
    Item {
        id,
        title,
        kind: kind.into(),
        category: category.into(),
        date: Some(date.into()),
        lifetime: false,
        source: source.into(),
        lead,
        alert: "prometheus".into(),
        show: vec![],
        confirmed: None,
        url: None,
        notes: None,
        howto: None,
        registrar: None,
        renew: None,
        dns: None,
    }
}

pub fn generated(now: Timestamp) -> String {
    now.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn merge(due: &[Entry], f: &Fetched, now: Timestamp) -> View {
    let mut items: Vec<Item> = due.iter().map(|e| item(e, f)).collect();
    for (h, d) in &f.tls {
        items.push(fetched_item(
            format!("tls:{h}"),
            format!("TLS certificate {h}"),
            "certificate",
            "Let's Encrypt via Traefik",
            d,
            "tls",
            vec![21, 7],
        ));
    }
    for (t, d) in &f.authentik {
        items.push(fetched_item(
            format!("authentik:{t}"),
            format!("Authentik token {t}"),
            "token",
            "rotated weekly",
            d,
            "authentik",
            vec![30],
        ));
    }
    items.sort_by(|a, b| {
        (
            a.date.is_none(),
            a.date.as_deref().unwrap_or(""),
            a.title.to_lowercase(),
        )
            .cmp(&(
                b.date.is_none(),
                b.date.as_deref().unwrap_or(""),
                b.title.to_lowercase(),
            ))
    });
    View {
        version: 1,
        generated: generated(now),
        items,
    }
}

pub fn view_json(src: &Source, now: Timestamp) -> String {
    to_json(&merge(&src.due, &src.fetched, now))
}

// Python's json.dump(indent=1, ensure_ascii=False) + "\n".
pub fn to_json<T: Serialize>(v: &T) -> String {
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(
        &mut buf,
        serde_json::ser::PrettyFormatter::with_indent(b" "),
    );
    v.serialize(&mut ser).expect("view serializes");
    String::from_utf8(buf).expect("utf-8") + "\n"
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn days_between(from: Date, to: &str) -> i64 {
    let to: Date = to.parse().expect("ISO date");
    (to - from).get_days() as i64
}

pub fn markdown(v: &View, today: Date) -> String {
    let mut rows: Vec<String> = vec![];
    let mut certs: Vec<&Item> = vec![];
    for i in &v.items {
        if i.kind == "certificate" {
            certs.push(i);
            continue;
        }
        let mut what = cell(&i.title);
        if !i.category.is_empty() {
            what += &format!(" · {}", cell(&i.category));
        }
        let note = cell(i.notes.as_deref().unwrap_or(""));
        if i.lifetime {
            rows.push(format!("| lifetime | | {what} | {note} |"));
        } else if let Some(d) = i.date.as_deref().filter(|d| !d.is_empty()) {
            let left = days_between(today, d);
            let when = if left == 0 {
                "today".to_string()
            } else if left > 0 {
                format!("{left} day{}", if left.abs() == 1 { "" } else { "s" })
            } else {
                format!("{} day{} ago", -left, if left == -1 { "" } else { "s" })
            };
            rows.push(format!("| {d} | {when} | {what} | {note} |"));
        } else {
            rows.push(format!("| unknown | | {what} | {note} |"));
        }
    }
    if let Some(first) = certs.first() {
        let d = first.date.as_deref().unwrap_or("");
        let earliest = first
            .title
            .strip_prefix("TLS certificate ")
            .unwrap_or(&first.title);
        rows.push(format!(
            "| {d} | {} days | TLS certificates ({}, Prometheus alerts) | earliest: {}; Traefik renews 30 days ahead |",
            days_between(today, d),
            certs.len(),
            cell(earliest)
        ));
        rows.sort_by(|a, b| (!a.starts_with("| 20"), a).cmp(&(!b.starts_with("| 20"), b)));
    }
    let head = [
        "# Due dates".to_string(),
        String::new(),
        format!(
            "Every date that needs you, soonest first. Generated from the private due dates file on fastpi plus fetched dates; change a date on the [due dates page](https://due-dates.holy-grail.ch/) or with `due-dates set`, not here. As of {}.",
            v.generated.get(..10).unwrap_or(&v.generated)
        ),
        String::new(),
        "| Date | In | What | Notes |".into(),
        "|---|---|---|---|".into(),
    ];
    head.into_iter().chain(rows).collect::<Vec<_>>().join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::parse;
    use crate::file::tests::{SOURCE, TempDir};
    use jiff::civil::date;

    const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    fn now() -> Timestamp {
        "2026-11-25T10:00:00Z".parse().unwrap()
    }

    fn build_with(source: &str, textfiles: &Path) -> View {
        merge(
            &parse(source).unwrap().due,
            &fetch_textfiles(textfiles),
            now(),
        )
    }

    fn build() -> View {
        build_with(SOURCE, Path::new(FIX))
    }

    fn by_id(v: &View, id: &str) -> Item {
        v.items
            .iter()
            .find(|i| i.id == id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id}"))
    }

    fn s(v: &str) -> String {
        v.to_string()
    }

    #[test]
    fn reads_the_recorded_textfiles() {
        let f = fetch_textfiles(Path::new(FIX));
        assert_eq!(f.tls, vec![(s("a.example.ch"), s("2027-01-15"))]);
        assert_eq!(
            f.rdap,
            vec![
                (s("holy-grail.ch"), s("2027-02-17"), s("anniversary")),
                (s("other.com"), s("2027-12-28"), s("rdap"))
            ]
        );
        assert_eq!(f.authentik, vec![(s("avatar-picker-api"), s("2027-10-31"))]);
    }

    #[test]
    fn missing_textfiles_give_empty_sections() {
        let d = TempDir::new("nofiles");
        assert_eq!(fetch_textfiles(&d.0), Fetched::default());
    }

    #[test]
    fn manual_entries_keep_their_date_and_defaults() {
        let v = build();
        let tm = by_id(&v, "tm");
        assert_eq!(
            tm,
            Item {
                id: s("tm"),
                title: s("Treasure Maps"),
                kind: s("subscription"),
                category: s("indexer"),
                date: Some(s("2031-11-17")),
                lifetime: false,
                source: s("manual"),
                lead: vec![30, 7, 0],
                alert: s("telegram"),
                show: vec![s("seerr")],
                confirmed: None,
                url: None,
                notes: None,
                howto: None,
                registrar: None,
                renew: None,
                dns: None,
            }
        );
        let geek = by_id(&v, "geek");
        assert!(geek.lifetime && geek.date.is_none());
    }

    #[test]
    fn domain_without_date_takes_the_rdap_date() {
        let dom = by_id(&build(), "dom");
        assert_eq!(
            (dom.date.as_deref(), dom.source.as_str()),
            (Some("2027-02-17"), "anniversary")
        );
        assert_eq!(dom.category, "domain, GoDaddy (DNS Cloudflare)");
        assert_eq!(
            (
                dom.registrar.as_deref(),
                dom.renew.as_deref(),
                dom.dns.as_deref()
            ),
            (
                Some("GoDaddy"),
                Some("yearly at godaddy.com"),
                Some("Cloudflare")
            )
        );
    }

    #[test]
    fn a_date_set_by_hand_wins_over_rdap() {
        let src = SOURCE.replace(
            "source = \"rdap\"\n",
            "source = \"rdap\"\ndate = 2028-02-17\n",
        );
        let dom = by_id(&build_with(&src, Path::new(FIX)), "dom");
        assert_eq!(
            (dom.date.as_deref(), dom.source.as_str()),
            (Some("2028-02-17"), "manual")
        );
    }

    #[test]
    fn domain_without_any_date_stays_in_the_list() {
        let d = TempDir::new("nodate");
        assert!(by_id(&build_with(SOURCE, &d.0), "dom").date.is_none());
    }

    #[test]
    fn ddns_is_confirmed_plus_30_days_with_short_leads() {
        let n = by_id(&build(), "noip");
        assert_eq!(
            (
                n.date.as_deref(),
                n.confirmed.as_deref(),
                n.lead.clone(),
                n.category.as_str()
            ),
            (
                Some("2026-12-10"),
                Some("2026-11-10"),
                vec![5, 3, 1, 0],
                "No-IP hostname"
            )
        );
    }

    #[test]
    fn reminder_lead_and_info_without_alert() {
        let v = build();
        assert_eq!(by_id(&v, "bak").lead, vec![7, 0]);
        assert_eq!(by_id(&v, "film").alert, "none");
    }

    #[test]
    fn fetched_certificates_and_tokens_are_listed_but_alerted_by_prometheus() {
        let v = build();
        assert_eq!(
            by_id(&v, "tls:a.example.ch"),
            Item {
                id: s("tls:a.example.ch"),
                title: s("TLS certificate a.example.ch"),
                kind: s("certificate"),
                category: s("Let's Encrypt via Traefik"),
                date: Some(s("2027-01-15")),
                lifetime: false,
                source: s("tls"),
                lead: vec![21, 7],
                alert: s("prometheus"),
                show: vec![],
                confirmed: None,
                url: None,
                notes: None,
                howto: None,
                registrar: None,
                renew: None,
                dns: None,
            }
        );
        let ak = by_id(&v, "authentik:avatar-picker-api");
        assert_eq!(
            (ak.date.as_deref(), ak.alert.as_str()),
            (Some("2027-10-31"), "prometheus")
        );
        assert!(!v.items.iter().any(|i| i.id == "rdap:other.com"));
    }

    #[test]
    fn items_sorted_by_date_lifetime_last() {
        let v = build();
        assert_eq!(v.items.first().unwrap().id, "film");
        assert_eq!(v.items.last().unwrap().id, "geek");
    }

    #[test]
    fn header() {
        let v = build();
        assert_eq!(
            (v.version, v.generated.as_str()),
            (1, "2026-11-25T10:00:00Z")
        );
    }

    #[test]
    fn json_layout_is_pythons_indent_1() {
        let j = to_json(&build());
        assert!(j.starts_with("{\n \"version\": 1,\n \"generated\": \"2026-11-25T10:00:00Z\",\n \"items\": [\n  {\n   \"id\": \"film\","), "{j}");
        assert!(j.contains("\"lead\": [\n    30,\n    7,\n    0\n   ],"));
        assert!(j.contains("\"show\": []"));
        assert!(j.ends_with("}\n"));
        let back: View = serde_json::from_str(&j).unwrap();
        assert_eq!(back, build());
    }

    #[test]
    fn page_lists_dated_items_soonest_first_and_folds_certificates() {
        let md = markdown(&build(), date(2026, 11, 25));
        let lines: Vec<&str> = md.lines().collect();
        assert!(lines[0].starts_with("# "));
        let rows: Vec<&&str> = lines
            .iter()
            .filter(|l| l.starts_with("| 20") || l.starts_with("| lifetime"))
            .collect();
        assert!(rows[0].starts_with("| 2026-11-29 | 4 days | Film leaves the bin"));
        assert!(md.contains("| 2026-12-10 | 15 days | x.ddns.net · No-IP hostname |"));
        assert!(md.contains("TLS certificates (1, Prometheus alerts)"));
        assert!(!md.contains("tls:a.example.ch"));
        assert!(md.contains("| lifetime | | NZBgeek · indexer |"));
        assert!(md.contains("https://due-dates.holy-grail.ch/") && md.contains("`due-dates set`"));
        assert!(!md.contains("Docker/Due-Dates/due-dates.toml"));
    }

    #[test]
    fn pipes_in_text_are_escaped() {
        let d = TempDir::new("pipes");
        let v = build_with(
            "[[due]]\nid = \"p\"\ntitle = \"A|B\"\nkind = \"info\"\ndate = 2027-01-01\n",
            &d.0,
        );
        assert!(markdown(&v, date(2026, 11, 25)).contains("A\\|B"));
    }
}
