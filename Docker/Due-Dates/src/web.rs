use crate::build::{self, Item};
use crate::file::{self, Source};
use crate::points::{self, State, g, html_escape as esc};
use jiff::Timestamp;
use jiff::civil::Date;
use std::net::IpAddr;
use std::path::PathBuf;

const CSS: &str = include_str!("style.css");
const CSP: &str = "default-src 'none'; style-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'";

pub struct WebConfig {
    pub source: PathBuf,
    pub user: String,
    pub origin: String,
    pub allow: Vec<IpAddr>,
}

pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub peer: IpAddr,
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn respond(status: u16, content_type: &str, body: String) -> Response {
    Response {
        status,
        headers: vec![
            ("Content-Type", content_type.to_string()),
            ("Cache-Control", "no-store".to_string()),
            ("X-Content-Type-Options", "nosniff".to_string()),
            ("Content-Security-Policy", CSP.to_string()),
        ],
        body,
    }
}

fn text(status: u16, body: &str) -> Response {
    respond(status, "text/plain; charset=utf-8", format!("{body}\n"))
}

fn redirect_saved() -> Response {
    let mut r = text(303, "Saved");
    r.headers.push(("Location", "/?saved=1".to_string()));
    r
}

fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form(body: &[u8]) -> Vec<(String, String)> {
    String::from_utf8_lossy(body)
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn field<'a>(f: &'a [(String, String)], name: &str) -> &'a str {
    f.iter()
        .find(|(k, _)| k == name)
        .map_or("", |(_, v)| v.as_str())
}

fn page(title: &str, content: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<title>{title}</title><link rel=\"stylesheet\" href=\"/style.css\"></head>\
<body><main>{content}</main></body></html>\n"
    )
}

fn zurich_today(now: Timestamp) -> Date {
    now.to_zoned(jiff::tz::TimeZone::get("Europe/Zurich").expect("bundled time zone database"))
        .date()
}

fn days_text(left: i64) -> String {
    match left {
        0 => "today".into(),
        1 => "1 day".into(),
        -1 => "1 day ago".into(),
        l if l > 0 => format!("{l} days"),
        l => format!("{} days ago", -l),
    }
}

fn left(today: Date, d: &str) -> Option<i64> {
    d.parse::<Date>()
        .ok()
        .map(|d| (d - today).get_days() as i64)
}

fn mam_card(m: Option<&State>, now: Timestamp, balance: &str, rate: &str) -> String {
    let summary = match m {
        Some(s) => {
            let rows: String = points::rows(s, now)
                .into_iter()
                .enumerate()
                .map(|(i, (label, value))| {
                    let label = match label.as_str() {
                        "Last known" => "Last update".to_string(),
                        "cap 99,999" => "Cap 99,999".to_string(),
                        _ => label,
                    };
                    let class = if i == 0 { " class=\"big\"" } else { "" };
                    format!("<dt>{}</dt><dd{class}>{}</dd>", esc(&label), esc(&value))
                })
                .collect();
            format!("<dl>{rows}</dl><p class=\"note\">Estimate only, no contact with MAM.</p>")
        }
        None => "<p>No balance yet: set the balance and the points per hour below.</p>".to_string(),
    };
    let keep = m.map_or(String::new(), |s| {
        format!(" <span>(empty keeps {})</span>", esc(&g(s.rate)))
    });
    format!(
        "<section class=\"card\"><h2>MAM points</h2>{summary}</section>\
<section class=\"card\"><h2>Set balance</h2><form method=\"post\" action=\"/set\">\
<label for=\"balance\">Balance on MAM now</label>\
<input id=\"balance\" name=\"balance\" type=\"text\" inputmode=\"decimal\" autocomplete=\"off\" required value=\"{}\">\
<label for=\"rate\">Points per hour{keep}</label>\
<input id=\"rate\" name=\"rate\" type=\"text\" inputmode=\"decimal\" autocomplete=\"off\" value=\"{}\">\
<button type=\"submit\">Save</button></form>\
<form method=\"post\" action=\"/spent-all\"><button type=\"submit\" class=\"danger\">Spent all → 0</button></form></section>",
        esc(balance),
        esc(rate)
    )
}

fn date_form(id: &str, title: &str, label: &str, value: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/date\" class=\"inline\"><input type=\"hidden\" name=\"id\" value=\"{}\">\
<label>{label} <input type=\"date\" name=\"date\" value=\"{}\" required aria-label=\"{label}: {}\"></label>\
<button type=\"submit\">Save</button></form>",
        esc(id),
        esc(value),
        esc(title)
    )
}

fn item_row(i: &Item, src: &Source, today: Date) -> String {
    let when = if i.lifetime {
        "lifetime".to_string()
    } else {
        match i
            .date
            .as_deref()
            .and_then(|d| left(today, d).map(|l| (d, l)))
        {
            Some((d, l)) => format!("{d} · {}", days_text(l)),
            None => "unknown".into(),
        }
    };
    let soon = !i.lifetime
        && i.date
            .as_deref()
            .and_then(|d| left(today, d))
            .is_some_and(|l| l < 7);
    let category = if i.category.is_empty() {
        String::new()
    } else {
        format!(" <span class=\"cat\">{}</span>", esc(&i.category))
    };
    let mut extra = String::new();
    if let Some(c) = &i.confirmed {
        extra += &format!("<div class=\"sub\">confirmed {}</div>", esc(c));
    }
    let mut controls = String::new();
    match src.editable(&i.id) {
        Some("confirmed") => {
            controls += &format!(
                "<form method=\"post\" action=\"/confirm\" class=\"inline\"><input type=\"hidden\" name=\"id\" value=\"{}\"><button type=\"submit\">Confirmed today</button></form>",
                esc(&i.id)
            );
            controls += &date_form(
                &i.id,
                &i.title,
                "Confirmed on",
                i.confirmed.as_deref().unwrap_or(""),
            );
        }
        Some(_) => {
            controls += &date_form(&i.id, &i.title, "New date", i.date.as_deref().unwrap_or(""))
        }
        None => {}
    }
    format!(
        "<li id=\"item-{}\" class=\"item{}\"><div class=\"what\"><b>{}</b>{category}</div><div class=\"when\">{}</div>{extra}{controls}</li>",
        esc(&i.id),
        if soon { " soon" } else { "" },
        esc(&i.title),
        esc(&when)
    )
}

fn items_card(src: &Source, now: Timestamp) -> String {
    let today = zurich_today(now);
    let view = build::merge(&src.due, &src.fetched, now);
    let certs: Vec<&Item> = view
        .items
        .iter()
        .filter(|i| i.kind == "certificate")
        .collect();
    let mut rows = String::new();
    let mut certs_done = false;
    for i in &view.items {
        if i.kind == "certificate" {
            if !certs_done {
                certs_done = true;
                let folded = Item {
                    id: "tls".into(),
                    title: format!("TLS certificates ({})", certs.len()),
                    category: format!(
                        "earliest {}; Traefik renews 30 days ahead, Prometheus alerts",
                        i.title.trim_start_matches("TLS certificate ")
                    ),
                    ..i.clone()
                };
                rows += &item_row(&folded, src, today);
            }
            continue;
        }
        rows += &item_row(i, src, today);
    }
    format!(
        "<section class=\"card\"><h2>Due dates</h2><ul class=\"items\">{rows}</ul><p class=\"note\">Red: less than 7 days left. New items: <code>due-dates edit</code> on fastpi.</p></section>"
    )
}

fn main_page(cfg: &WebConfig, now: Timestamp, notice: &str, balance: &str, rate: &str) -> String {
    let body = match file::read(&cfg.source) {
        Ok(src) => format!(
            "{}{}",
            items_card(&src, now),
            mam_card(src.mam.as_ref(), now, balance, rate)
        ),
        Err(e) => format!(
            "<p class=\"msg err\" role=\"alert\">Cannot read the due dates file: {}</p>",
            esc(&e)
        ),
    };
    page("Due dates", &format!("<h1>Due dates</h1>{notice}{body}"))
}

fn confirm_page(m: Option<&State>) -> String {
    let rate = m.map_or(String::new(), |s| {
        format!(" The rate stays {}/h.", esc(&g(s.rate)))
    });
    page(
        "Spent all? - Due dates",
        &format!(
            "<h1>Spent all MAM points?</h1><section class=\"card\"><p>Sets the balance to 0.{rate}</p>\
<form method=\"post\" action=\"/spent-all\"><input type=\"hidden\" name=\"confirm\" value=\"yes\">\
<button type=\"submit\" class=\"danger\">Yes, set 0</button></form>\
<a class=\"cancel\" href=\"/\">Cancel</a></section>"
        ),
    )
}

fn html(status: u16, body: String) -> Response {
    respond(status, "text/html; charset=utf-8", body)
}

fn error_page(cfg: &WebConfig, now: Timestamp, e: &str, balance: &str, rate: &str) -> Response {
    let notice = format!("<p class=\"msg err\" role=\"alert\">{}</p>", esc(e));
    html(400, main_page(cfg, now, &notice, balance, rate))
}

fn saved_or_error(
    cfg: &WebConfig,
    now: Timestamp,
    result: points::Res<Source>,
    balance: &str,
    rate: &str,
) -> Response {
    match result {
        Ok(_) => redirect_saved(),
        Err(e) => error_page(cfg, now, &e, balance, rate),
    }
}

fn change_mam(
    cfg: &WebConfig,
    now: Timestamp,
    f: impl FnOnce(Option<&State>) -> points::Res<State>,
) -> points::Res<Source> {
    file::update(&cfg.source, now, |s| {
        let new = f(s.mam.as_ref())?;
        s.set_mam(&new);
        Ok(())
    })
}

pub fn handle(req: &Request, cfg: &WebConfig, now: Timestamp) -> Response {
    let (path, query) = req.target.split_once('?').unwrap_or((&req.target, ""));
    if path == "/healthz" {
        return text(200, "ok");
    }
    // Traefik's forward auth sets the user header and drops a client's own copy; other containers on the network must not reach the page
    if !cfg.allow.contains(&req.peer) {
        return text(403, "Forbidden");
    }
    // beefy's Seerr bar reads the view without a login (Traefik: LAN/VPN only)
    if path == "/due-dates.json" {
        return match req.method.as_str() {
            "GET" | "HEAD" => match std::fs::read_to_string(file::view_path(&cfg.source)) {
                Ok(t) => {
                    let mut r = respond(200, "application/json", t);
                    r.headers.retain(|(n, _)| *n != "Cache-Control");
                    r
                }
                Err(_) => text(503, "No list yet"),
            },
            _ => text(405, "Method Not Allowed"),
        };
    }
    if cfg.user.is_empty() || req.header("X-authentik-username") != Some(cfg.user.as_str()) {
        return text(403, "Forbidden");
    }
    let post = req.method == "POST";
    if post && req.header("Origin") != Some(cfg.origin.as_str()) {
        return text(403, "Forbidden: cross-origin request");
    }
    match (req.method.as_str(), path) {
        ("GET" | "HEAD", "/") => {
            let notice = if query.split('&').any(|p| p == "saved=1") {
                "<p class=\"msg ok\">Saved.</p>"
            } else {
                ""
            };
            html(200, main_page(cfg, now, notice, "", ""))
        }
        ("GET" | "HEAD", "/style.css") => respond(200, "text/css; charset=utf-8", CSS.to_string()),
        ("POST", "/set") => {
            let f = form(&req.body);
            let (balance, rate) = (field(&f, "balance"), field(&f, "rate"));
            let result = change_mam(cfg, now, |s| {
                let r = if rate.trim().is_empty() {
                    None
                } else {
                    Some(points::parse_number(rate)?)
                };
                points::cmd_set(s, points::parse_number(balance)?, now, r)
            });
            saved_or_error(cfg, now, result, balance, rate)
        }
        ("POST", "/spent-all") => {
            if field(&form(&req.body), "confirm") != "yes" {
                let m = file::read(&cfg.source).ok().and_then(|s| s.mam);
                return html(200, confirm_page(m.as_ref()));
            }
            saved_or_error(
                cfg,
                now,
                change_mam(cfg, now, |s| points::cmd_reset(s, now)),
                "",
                "",
            )
        }
        ("POST", "/date") => {
            let f = form(&req.body);
            let result = file::update(&cfg.source, now, |s| {
                s.set_from_text(field(&f, "id"), field(&f, "date"))
            });
            saved_or_error(cfg, now, result, "", "")
        }
        ("POST", "/confirm") => {
            let f = form(&req.body);
            let result = file::update(&cfg.source, now, |s| {
                s.confirm(field(&f, "id"), zurich_today(now))
            });
            saved_or_error(cfg, now, result, "", "")
        }
        (_, "/" | "/style.css" | "/set" | "/spent-all" | "/date" | "/confirm") => {
            text(405, "Method Not Allowed")
        }
        _ => text(404, "Not Found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::tests::{SOURCE, TempDir};
    use crate::points::tests::{st, t0};

    const ORIGIN: &str = "https://due-dates.holy-grail.ch";
    const TRAEFIK: &str = "172.24.255.3";

    fn extra() -> String {
        format!(
            "{SOURCE}\n[[due]]\nid = \"tok\"\ntitle = \"Token\"\nkind = \"token\"\ndate = 2026-10-30\n\n[[due]]\nid = \"w\"\ntitle = \"Warranty\"\nkind = \"warranty\"\ndate = 2028-01-01\n\n[fetched.tls]\n\"a.example.ch\" = \"2027-01-15\"\n\"b.example.ch\" = \"2027-01-20\"\n"
        )
    }

    fn cfg(d: &TempDir) -> WebConfig {
        WebConfig {
            source: d.0.join("due-dates.toml"),
            user: "tomigorn".into(),
            origin: ORIGIN.into(),
            allow: vec![TRAEFIK.parse().unwrap()],
        }
    }

    fn req(
        method: &str,
        target: &str,
        user: Option<&str>,
        origin: Option<&str>,
        body: &str,
    ) -> Request {
        let mut headers = vec![];
        if let Some(u) = user {
            headers.push(("X-authentik-username".to_string(), u.to_string()));
        }
        if let Some(o) = origin {
            headers.push(("Origin".to_string(), o.to_string()));
        }
        Request {
            method: method.into(),
            target: target.into(),
            headers,
            body: body.as_bytes().to_vec(),
            peer: TRAEFIK.parse().unwrap(),
        }
    }

    fn get(c: &WebConfig, target: &str) -> Response {
        handle(&req("GET", target, Some("tomigorn"), None, ""), c, t0())
    }

    fn post(c: &WebConfig, target: &str, body: &str) -> Response {
        handle(
            &req("POST", target, Some("tomigorn"), Some(ORIGIN), body),
            c,
            t0(),
        )
    }

    fn header<'a>(r: &'a Response, name: &str) -> Option<&'a str> {
        r.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn setup_with(tag: &str, mam: bool) -> (TempDir, WebConfig) {
        let d = TempDir::new(tag);
        let c = cfg(&d);
        std::fs::write(&c.source, extra()).unwrap();
        if mam {
            file::update(&c.source, t0(), |s| {
                s.set_mam(&st());
                Ok(())
            })
            .unwrap();
        }
        (d, c)
    }

    fn setup(tag: &str) -> (TempDir, WebConfig) {
        setup_with(tag, true)
    }

    fn mam(c: &WebConfig) -> Option<State> {
        file::read(&c.source).unwrap().mam
    }

    fn row<'a>(body: &'a str, id: &str) -> &'a str {
        let start = body
            .find(&format!("id=\"item-{id}\""))
            .unwrap_or_else(|| panic!("no row {id}"));
        let end = body[start..].find("</li>").unwrap() + start;
        &body[start..end]
    }

    #[test]
    fn only_the_allowed_user_gets_in() {
        let (_d, c) = setup("web-user");
        let before = std::fs::read_to_string(&c.source).unwrap();
        assert_eq!(
            handle(&req("GET", "/", None, None, ""), &c, t0()).status,
            403
        );
        assert_eq!(
            handle(&req("GET", "/", Some("canary"), None, ""), &c, t0()).status,
            403
        );
        assert_eq!(
            handle(&req("GET", "/", Some("Tomigorn"), None, ""), &c, t0()).status,
            403
        );
        for (path, body) in [
            ("/set", "balance=1"),
            ("/date", "id=tm&date=2030-01-01"),
            ("/confirm", "id=noip"),
        ] {
            assert_eq!(
                handle(
                    &req("POST", path, Some("canary"), Some(ORIGIN), body),
                    &c,
                    t0()
                )
                .status,
                403
            );
        }
        assert_eq!(std::fs::read_to_string(&c.source).unwrap(), before);
        assert_eq!(
            handle(&req("GET", "/healthz", None, None, ""), &c, t0()).status,
            200
        );
    }

    #[test]
    fn mam_card_shows_estimate_rate_update_and_milestones() {
        let (_d, c) = setup("web-page");
        let r = get(&c, "/");
        assert_eq!(r.status, 200);
        assert_eq!(header(&r, "content-type"), Some("text/html; charset=utf-8"));
        assert_eq!(header(&r, "cache-control"), Some("no-store"));
        for want in [
            "≈ 51,655 points",
            "309.9 points/hour",
            "Mon, 26 Oct 2026 15:15",
            "90,000",
            "cap 99,999",
        ] {
            assert!(r.body.contains(want), "missing {want}");
        }
        assert!(
            r.body.contains(r#"action="/set""#)
                && r.body.contains(r#"name="balance""#)
                && r.body.contains(r#"name="rate""#)
        );
        assert!(r.body.contains(r#"action="/spent-all""#));
        assert!(!r.body.contains("<script"));
        assert_eq!(get(&c, "/style.css").status, 200);
    }

    #[test]
    fn page_without_mam_state_still_offers_the_form() {
        let (_d, c) = setup_with("web-empty", false);
        let r = get(&c, "/");
        assert_eq!(r.status, 200);
        assert!(r.body.contains("No balance yet") && r.body.contains(r#"name="balance""#));
    }

    #[test]
    fn every_item_with_days_left_soonest_first_red_under_7() {
        let (_d, c) = setup("web-items");
        let b = get(&c, "/").body;
        let order = [
            "tok", "film", "noip", "bak", "tls", "w", "tm", "dom", "geek",
        ];
        let pos: Vec<usize> = order
            .iter()
            .map(|id| {
                b.find(&format!("id=\"item-{id}\""))
                    .unwrap_or_else(|| panic!("no {id}"))
            })
            .collect();
        assert!(pos.windows(2).all(|w| w[0] < w[1]), "order {pos:?}");
        assert!(row(&b, "tok").contains("2026-10-30") && row(&b, "tok").contains("4 days"));
        assert!(row(&b, "tok").contains("class=\"item soon\""));
        assert!(!row(&b, "film").contains("soon") && row(&b, "film").contains("34 days"));
        assert!(
            row(&b, "noip").contains("2026-12-10")
                && row(&b, "noip").contains("confirmed 2026-11-10")
        );
        assert!(row(&b, "geek").contains("lifetime"));
        assert!(row(&b, "dom").contains("unknown"));
        assert!(row(&b, "tls").contains("TLS certificates (2)"));
        assert!(row(&b, "tm").contains("Treasure Maps") && row(&b, "tm").contains("indexer"));
    }

    #[test]
    fn controls_follow_the_kind() {
        let (_d, c) = setup("web-controls");
        let b = get(&c, "/").body;
        for id in ["tm", "bak", "tok"] {
            let r = row(&b, id);
            assert!(
                r.contains("action=\"/date\"")
                    && r.contains(&format!("name=\"id\" value=\"{id}\""))
                    && r.contains("name=\"date\""),
                "{id}: {r}"
            );
            assert!(!r.contains("/confirm"), "{id}");
        }
        let n = row(&b, "noip");
        assert!(
            n.contains("action=\"/confirm\"")
                && n.contains("Confirmed today")
                && n.contains("action=\"/date\"")
                && n.contains("value=\"2026-11-10\"")
        );
        for id in ["geek", "dom", "film", "w", "tls"] {
            assert!(!row(&b, id).contains("<form"), "{id} has a control");
        }
    }

    #[test]
    fn a_valid_date_saves_and_redirects() {
        let (d, c) = setup("web-date");
        let r = post(&c, "/date", "id=tm&date=2032-01-31");
        assert_eq!((r.status, header(&r, "location")), (303, Some("/?saved=1")));
        assert_eq!(
            file::read(&c.source).unwrap().due[0].date,
            Some(jiff::civil::date(2032, 1, 31))
        );
        assert!(
            std::fs::read_to_string(d.0.join("due-dates.json"))
                .unwrap()
                .contains("2032-01-31")
        );
        assert_eq!(post(&c, "/date", "id=noip&date=2026-10-20").status, 303);
        assert_eq!(
            file::read(&c.source).unwrap().due[3].confirmed,
            Some(jiff::civil::date(2026, 10, 20))
        );
        assert!(get(&c, "/?saved=1").body.contains("Saved."));
    }

    #[test]
    fn confirmed_today_sets_today_and_the_end_follows() {
        let (_d, c) = setup("web-confirm");
        let r = post(&c, "/confirm", "id=noip");
        assert_eq!(r.status, 303);
        assert_eq!(
            file::read(&c.source).unwrap().due[3].confirmed,
            Some(jiff::civil::date(2026, 10, 26))
        );
        assert!(row(&get(&c, "/").body, "noip").contains("2026-11-25"));
        assert_eq!(post(&c, "/confirm", "id=tm").status, 400);
    }

    #[test]
    fn bad_dates_and_read_only_kinds_show_an_error_and_save_nothing() {
        let (_d, c) = setup("web-bad-date");
        let before = std::fs::read_to_string(&c.source).unwrap();
        for (body, msg) in [
            ("id=tm&date=abc", "not a date: &#x27;abc&#x27; (YYYY-MM-DD)"),
            ("id=tm&date=2027-02-30", "no such day: 2027-02-30"),
            ("id=tm&date=", "not a date"),
            ("id=dom&date=2027-01-01", "domain dates are not set here"),
            ("id=w&date=2027-01-01", "warranty dates are not set here"),
            ("id=geek&date=2027-01-01", "lifetime, no date to set"),
            ("id=film&date=2027-01-01", "info dates are not set here"),
            ("id=nope&date=2027-01-01", "no item with id"),
            (
                "id=%3Cb%3E&date=2027-01-01",
                "no item with id &#x27;&lt;b&gt;&#x27;",
            ),
        ] {
            let r = post(&c, "/date", body);
            assert_eq!(r.status, 400, "{body}");
            assert!(r.body.contains(msg), "{body}: {}", r.body);
            assert!(r.body.contains("role=\"alert\""));
        }
        assert_eq!(std::fs::read_to_string(&c.source).unwrap(), before);
    }

    #[test]
    fn set_balance_saves_and_redirects() {
        let (_d, c) = setup("web-set");
        let r = post(&c, "/set", "balance=60%2C000&rate=300");
        assert_eq!((r.status, header(&r, "location")), (303, Some("/?saved=1")));
        let s = mam(&c).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (60000.0, 300.0, 2));
        assert_eq!(post(&c, "/set", "balance=70000&rate=").status, 303);
        assert_eq!(mam(&c).unwrap().rate, 300.0);
        assert_eq!(
            file::read(&c.source).unwrap().due.len(),
            8,
            "the due list stays"
        );
    }

    #[test]
    fn bad_balance_shows_the_cli_error_and_saves_nothing() {
        let (_d, c) = setup("web-bad");
        for (body, msg) in [
            ("balance=abc&rate=", "not a number: &#x27;abc&#x27;"),
            (
                "balance=100000&rate=",
                "balance must be between 0 and 99,999",
            ),
            ("balance=5000&rate=0", "rate must be greater than 0"),
            ("balance=5000&rate=-3", "rate must be greater than 0"),
        ] {
            let r = post(&c, "/set", body);
            assert_eq!(r.status, 400, "{body}");
            assert!(r.body.contains(msg), "{body}: {}", r.body);
            assert_eq!(mam(&c).unwrap(), st(), "{body}");
        }
        assert!(
            post(&c, "/set", "balance=%3Cb%3E")
                .body
                .contains(r#"value="&lt;b&gt;""#)
        );
    }

    #[test]
    fn posts_from_another_origin_are_refused() {
        let (_d, c) = setup("web-origin");
        let before = std::fs::read_to_string(&c.source).unwrap();
        for origin in [None, Some("https://evil.example"), Some("null")] {
            for (path, body) in [
                ("/set", "balance=1"),
                ("/spent-all", "confirm=yes"),
                ("/date", "id=tm&date=2030-01-01"),
                ("/confirm", "id=noip"),
            ] {
                let r = handle(&req("POST", path, Some("tomigorn"), origin, body), &c, t0());
                assert_eq!(r.status, 403, "{path} {origin:?}");
            }
        }
        assert_eq!(std::fs::read_to_string(&c.source).unwrap(), before);
    }

    #[test]
    fn spent_all_asks_first_then_sets_zero() {
        let (_d, c) = setup("web-spent");
        let r = post(&c, "/spent-all", "");
        assert_eq!(r.status, 200);
        assert!(r.body.contains(r#"name="confirm" value="yes""#));
        assert_eq!(mam(&c).unwrap(), st());
        let r = post(&c, "/spent-all", "confirm=yes");
        assert_eq!((r.status, header(&r, "location")), (303, Some("/?saved=1")));
        let s = mam(&c).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (0.0, 309.9, 2));
    }

    #[test]
    fn the_json_view_is_served_without_login_but_only_through_traefik() {
        let (d, c) = setup("web-json");
        let r = handle(&req("GET", "/due-dates.json", None, None, ""), &c, t0());
        assert_eq!(r.status, 200);
        assert_eq!(header(&r, "content-type"), Some("application/json"));
        assert_eq!(
            r.body,
            std::fs::read_to_string(d.0.join("due-dates.json")).unwrap()
        );
        let mut other = req("GET", "/due-dates.json", None, None, "");
        other.peer = "172.24.0.9".parse().unwrap();
        assert_eq!(handle(&other, &c, t0()).status, 403);
        assert_eq!(
            handle(
                &req("POST", "/due-dates.json", None, Some(ORIGIN), ""),
                &c,
                t0()
            )
            .status,
            405
        );
    }

    #[test]
    fn unknown_paths_and_methods() {
        let (_d, c) = setup("web-404");
        assert_eq!(get(&c, "/nope").status, 404);
        assert_eq!(get(&c, "/set").status, 405);
        assert_eq!(get(&c, "/date").status, 405);
        assert_eq!(post(&c, "/", "").status, 405);
    }

    #[test]
    fn only_traefik_may_send_the_user_header() {
        let (_d, c) = setup("web-peer");
        let mut r = req("GET", "/", Some("tomigorn"), None, "");
        r.peer = "172.24.0.9".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 403);
        let mut r = req(
            "POST",
            "/date",
            Some("tomigorn"),
            Some(ORIGIN),
            "id=tm&date=2030-01-01",
        );
        r.peer = "172.24.0.9".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 403);
        let mut r = req("GET", "/healthz", None, None, "");
        r.peer = "127.0.0.1".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 200);
    }
}
