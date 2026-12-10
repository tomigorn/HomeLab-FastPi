use crate::points::{self, State, g, html_escape as esc};
use crate::store;
use jiff::Timestamp;
use std::net::IpAddr;
use std::path::PathBuf;

const CSS: &str = include_str!("style.css");
const CSP: &str = "default-src 'none'; style-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'";

pub struct WebConfig {
    pub state: PathBuf,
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

fn main_page(s: Option<&State>, now: Timestamp, notice: &str, balance: &str, rate: &str) -> String {
    let summary = match s {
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
            format!("<section class=\"card\"><dl>{rows}</dl><p class=\"note\">Estimate only, no contact with MAM.</p></section>")
        }
        None => "<section class=\"card\"><p>No balance yet: set the balance and the points per hour below.</p></section>".to_string(),
    };
    let keep = s.map_or(String::new(), |s| {
        format!(" <span>(empty keeps {})</span>", esc(&g(s.rate)))
    });
    page(
        "MAM points",
        &format!(
            "<h1>MAM points</h1>{notice}{summary}\
<section class=\"card\"><h2>Set balance</h2><form method=\"post\" action=\"/set\">\
<label for=\"balance\">Balance on MAM now</label>\
<input id=\"balance\" name=\"balance\" type=\"text\" inputmode=\"decimal\" autocomplete=\"off\" required value=\"{}\">\
<label for=\"rate\">Points per hour{keep}</label>\
<input id=\"rate\" name=\"rate\" type=\"text\" inputmode=\"decimal\" autocomplete=\"off\" value=\"{}\">\
<button type=\"submit\">Save</button></form></section>\
<section class=\"card\"><h2>Spent all</h2><form method=\"post\" action=\"/spent-all\">\
<button type=\"submit\" class=\"danger\">Spent all → 0</button></form></section>",
            esc(balance),
            esc(rate)
        ),
    )
}

fn confirm_page(s: Option<&State>) -> String {
    let rate = s.map_or(String::new(), |s| {
        format!(" The rate stays {}/h.", esc(&g(s.rate)))
    });
    page(
        "Spent all? - MAM points",
        &format!(
            "<h1>Spent all points?</h1><section class=\"card\"><p>Sets the balance to 0.{rate}</p>\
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
    html(
        400,
        main_page(
            store::load(&cfg.state).as_ref(),
            now,
            &notice,
            balance,
            rate,
        ),
    )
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
            html(
                200,
                main_page(store::load(&cfg.state).as_ref(), now, notice, "", ""),
            )
        }
        ("GET" | "HEAD", "/style.css") => respond(200, "text/css; charset=utf-8", CSS.to_string()),
        ("POST", "/set") => {
            let f = form(&req.body);
            let (balance, rate) = (field(&f, "balance"), field(&f, "rate"));
            let result = store::update(&cfg.state, None, now, |s| {
                let r = if rate.trim().is_empty() {
                    None
                } else {
                    Some(points::parse_number(rate)?)
                };
                points::cmd_set(s, points::parse_number(balance)?, now, r)
            });
            match result {
                Ok(_) => redirect_saved(),
                Err(e) => error_page(cfg, now, &e, balance, rate),
            }
        }
        ("POST", "/spent-all") => {
            if field(&form(&req.body), "confirm") != "yes" {
                return html(200, confirm_page(store::load(&cfg.state).as_ref()));
            }
            match store::update(&cfg.state, None, now, |s| points::cmd_reset(s, now)) {
                Ok(_) => redirect_saved(),
                Err(e) => error_page(cfg, now, &e, "", ""),
            }
        }
        (_, "/" | "/style.css" | "/set" | "/spent-all") => text(405, "Method Not Allowed"),
        _ => text(404, "Not Found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::points::tests::{st, t0};
    use crate::store::tests::TempDir;
    use crate::store::{load, save};

    const ORIGIN: &str = "https://mam-points.holy-grail.ch";
    const TRAEFIK: &str = "172.24.255.3";

    fn cfg(d: &TempDir) -> WebConfig {
        WebConfig {
            state: d.0.join("state.json"),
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

    fn setup(tag: &str) -> (TempDir, WebConfig) {
        let d = TempDir::new(tag);
        let c = cfg(&d);
        save(&c.state, &st()).unwrap();
        (d, c)
    }

    #[test]
    fn only_the_allowed_user_gets_in() {
        let (_d, c) = setup("web-user");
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
        let r = handle(
            &req("POST", "/set", Some("canary"), Some(ORIGIN), "balance=1"),
            &c,
            t0(),
        );
        assert_eq!(r.status, 403);
        assert_eq!(load(&c.state).unwrap(), st());
        assert_eq!(
            handle(&req("GET", "/healthz", None, None, ""), &c, t0()).status,
            200
        );
    }

    #[test]
    fn page_shows_estimate_rate_update_and_milestones() {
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
    fn page_without_state_still_offers_the_form() {
        let d = TempDir::new("web-empty");
        let r = get(&cfg(&d), "/");
        assert_eq!(r.status, 200);
        assert!(r.body.contains("No balance yet") && r.body.contains(r#"name="balance""#));
    }

    #[test]
    fn set_saves_and_redirects() {
        let (_d, c) = setup("web-set");
        let r = post(&c, "/set", "balance=60%2C000&rate=300");
        assert_eq!((r.status, header(&r, "location")), (303, Some("/?saved=1")));
        let s = load(&c.state).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (60000.0, 300.0, 2));
        assert!(get(&c, "/?saved=1").body.contains("Saved."));
        assert_eq!(post(&c, "/set", "balance=70000&rate=").status, 303);
        assert_eq!(load(&c.state).unwrap().rate, 300.0);
    }

    #[test]
    fn bad_input_shows_the_cli_error_and_saves_nothing() {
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
            assert_eq!(load(&c.state).unwrap(), st(), "{body}");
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
        for origin in [None, Some("https://evil.example"), Some("null")] {
            let r = handle(
                &req("POST", "/set", Some("tomigorn"), origin, "balance=1"),
                &c,
                t0(),
            );
            assert_eq!(r.status, 403, "{origin:?}");
            let r = handle(
                &req(
                    "POST",
                    "/spent-all",
                    Some("tomigorn"),
                    origin,
                    "confirm=yes",
                ),
                &c,
                t0(),
            );
            assert_eq!(r.status, 403, "{origin:?}");
        }
        assert_eq!(load(&c.state).unwrap(), st());
    }

    #[test]
    fn spent_all_asks_first_then_sets_zero() {
        let (_d, c) = setup("web-spent");
        let r = post(&c, "/spent-all", "");
        assert_eq!(r.status, 200);
        assert!(r.body.contains(r#"name="confirm" value="yes""#));
        assert_eq!(load(&c.state).unwrap(), st());
        let r = post(&c, "/spent-all", "confirm=yes");
        assert_eq!((r.status, header(&r, "location")), (303, Some("/?saved=1")));
        let s = load(&c.state).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (0.0, 309.9, 2));
    }

    #[test]
    fn unknown_paths_and_methods() {
        let (_d, c) = setup("web-404");
        assert_eq!(get(&c, "/nope").status, 404);
        assert_eq!(get(&c, "/set").status, 405);
        assert_eq!(post(&c, "/", "").status, 405);
    }

    #[test]
    fn only_traefik_may_send_the_user_header() {
        let (_d, c) = setup("web-peer");
        let mut r = req("GET", "/", Some("tomigorn"), None, "");
        r.peer = "172.24.0.9".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 403);
        let mut r = req("POST", "/set", Some("tomigorn"), Some(ORIGIN), "balance=1");
        r.peer = "172.24.0.9".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 403);
        assert_eq!(load(&c.state).unwrap(), st());
        let mut r = req("GET", "/healthz", None, None, "");
        r.peer = "127.0.0.1".parse().unwrap();
        assert_eq!(handle(&r, &c, t0()).status, 200);
    }
}
