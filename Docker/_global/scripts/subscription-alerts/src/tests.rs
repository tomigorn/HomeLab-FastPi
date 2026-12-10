use super::*;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const GEN: &str = "2026-10-01T03:00:00Z";

fn d(y: i16, m: i8, day: i8) -> Date {
    jiff::civil::date(y, m, day)
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn secs(t: Timestamp) -> f64 {
    t.as_millisecond() as f64 / 1000.0
}

fn now_secs() -> f64 {
    secs(Timestamp::now())
}

fn item(id: &str, title: &str, kind: &str, date: Option<&str>, category: &str) -> Value {
    let lead = if kind == "ddns" {
        json!([5, 3, 1, 0])
    } else {
        json!([30, 7, 0])
    };
    json!({"id": id, "title": title, "kind": kind, "category": category, "date": date,
           "lifetime": date.is_none() && kind == "subscription", "source": "manual", "lead": lead,
           "alert": "telegram", "show": []})
}

fn with(mut v: Value, extra: Value) -> Value {
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

fn subs_items() -> Vec<Value> {
    vec![
        item(
            "tm",
            "Treasure Maps",
            "subscription",
            Some("2026-11-18"),
            "indexer, free User API",
        ),
        item(
            "ew",
            "Eweka",
            "subscription",
            Some("2026-11-18"),
            "Usenet provider",
        ),
        item("geek", "NZBgeek", "subscription", None, "indexer"),
    ]
}

fn domain() -> Value {
    with(
        item(
            "dom",
            "holy-grail.ch",
            "domain",
            Some("2027-02-17"),
            "domain, GoDaddy (DNS Cloudflare)",
        ),
        json!({"registrar": "GoDaddy", "renew": "yearly at godaddy.com", "dns": "Cloudflare"}),
    )
}

fn ddns_items() -> Vec<Value> {
    vec![
        with(
            item(
                "a",
                "a.ddns.net",
                "ddns",
                Some("2026-12-10"),
                "No-IP hostname",
            ),
            json!({"confirmed": "2026-11-10"}),
        ),
        with(
            item(
                "b",
                "b.ddns.net",
                "ddns",
                Some("2026-12-10"),
                "No-IP hostname",
            ),
            json!({"confirmed": "2026-11-10"}),
        ),
    ]
}

fn other() -> Vec<Value> {
    vec![
        with(
            item(
                "cert",
                "TLS certificate x",
                "certificate",
                Some("2026-11-20"),
                "",
            ),
            json!({"alert": "prometheus"}),
        ),
        with(
            item(
                "film",
                "Film leaves the bin",
                "info",
                Some("2026-11-18"),
                "",
            ),
            json!({"alert": "none"}),
        ),
    ]
}

fn due_json(items: &[Value], generated: &str) -> String {
    json!({"version": 1, "generated": generated, "items": items}).to_string()
}

fn sub(name: &str, kind: &str, expires: Option<Date>) -> Sub {
    Sub {
        name: name.into(),
        kind: kind.into(),
        expires,
        lifetime: expires.is_none(),
        ..Sub::default()
    }
}

fn subs(rows: &[(&str, Option<Date>)]) -> Vec<Sub> {
    rows.iter().map(|(n, e)| sub(n, "k", *e)).collect()
}

fn first_line(m: &str) -> &str {
    m.split('\n').next().unwrap()
}

fn stages(groups: &[Group]) -> Vec<Stage> {
    groups.iter().map(|g| g.stage).collect()
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "subalerts-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_due(dir: &Path, items: &[Value], generated: Option<&str>) -> PathBuf {
    let p = dir.join("due-dates.json");
    let gen_now = Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
    fs::write(&p, due_json(items, generated.unwrap_or(&gen_now))).unwrap();
    p
}

type Out<'a> = &'a mut dyn FnMut(&str) -> io::Result<bool>;

fn run_t(dir: &Path, items: &[Value], send: Out, today: Date, note: Out) -> i32 {
    run(
        &dir.join("state"),
        &write_due(dir, items, None),
        send,
        today,
        now_secs(),
        note,
    )
}

fn yes(_: &str) -> io::Result<bool> {
    Ok(true)
}

fn no(_: &str) -> io::Result<bool> {
    Ok(false)
}

#[test]
fn test_stage_boundaries() {
    let exp = d(2026, 12, 1);
    let want = [
        (31, None),
        (30, Some(Stage::Yellow)),
        (29, Some(Stage::Yellow)),
        (8, Some(Stage::Yellow)),
        (7, Some(Stage::Orange)),
        (1, Some(Stage::Orange)),
        (0, Some(Stage::Red)),
        (-1, Some(Stage::Expired)),
        (-2, None),
        (-9, None),
    ];
    for (left, st) in want {
        let today = exp.checked_sub(jiff::Span::new().days(left)).unwrap();
        assert_eq!(stage(left, false), st, "{left}");
        assert_eq!(
            stage(today.until(exp).unwrap().get_days() as i64, false),
            st
        );
    }
}

#[test]
fn test_today_is_the_zurich_date() {
    assert_eq!(zurich_today(ts("2026-10-26T23:30:00Z")), d(2026, 10, 27));
    assert_eq!(zurich_today(ts("2026-07-01T21:59:00Z")), d(2026, 7, 1));
    assert_eq!(zurich_today(ts("2026-07-01T22:00:00Z")), d(2026, 7, 2));
}

#[test]
fn test_lifetime_never_alerts() {
    assert!(pending(&subs(&[("L", None)]), d(2030, 1, 1), &State::new()).is_empty());
}

#[test]
fn test_far_future_none() {
    assert!(
        pending(
            &subs(&[("A", Some(d(2027, 6, 15)))]),
            d(2026, 10, 26),
            &State::new()
        )
        .is_empty()
    );
}

#[test]
fn test_first_run_with_23_days_sends_only_current_stage() {
    let out = pending(
        &subs(&[("A", Some(d(2026, 11, 18)))]),
        d(2026, 10, 26),
        &State::new(),
    );
    assert_eq!(
        out.iter().map(|g| (g.stage, g.days)).collect::<Vec<_>>(),
        [(Stage::Yellow, 23)]
    );
}

#[test]
fn test_catch_up_deep_in_orange_sends_only_orange() {
    let out = pending(
        &subs(&[("A", Some(d(2026, 11, 18)))]),
        d(2026, 11, 14),
        &State::new(),
    );
    assert_eq!(stages(&out), [Stage::Orange]);
}

#[test]
fn test_once_per_stage_via_state() {
    let s = subs(&[("A", Some(d(2026, 11, 18)))]);
    let mut state = State::new();
    for g in pending(&s, d(2026, 10, 26), &state) {
        mark(&mut state, &g);
    }
    assert!(pending(&s, d(2026, 10, 27), &state).is_empty());
    assert_eq!(
        stages(&pending(&s, d(2026, 11, 11), &state)),
        [Stage::Orange]
    );
}

#[test]
fn test_each_stage_fires_in_sequence() {
    let s = subs(&[("A", Some(d(2026, 11, 18)))]);
    let (mut state, mut seen) = (State::new(), vec![]);
    let mut day = d(2026, 10, 1);
    while day <= d(2026, 11, 25) {
        for g in pending(&s, day, &state) {
            seen.push((day.to_string(), g.stage));
            mark(&mut state, &g);
        }
        day = day.tomorrow().unwrap();
    }
    assert_eq!(
        seen,
        [
            ("2026-10-19".to_string(), Stage::Yellow),
            ("2026-11-11".to_string(), Stage::Orange),
            ("2026-11-18".to_string(), Stage::Red),
            ("2026-11-19".to_string(), Stage::Expired)
        ]
    );
}

#[test]
fn test_renewal_resets_and_old_date_is_silent() {
    let mut state = State::new();
    let old = subs(&[("A", Some(d(2026, 11, 18)))]);
    for g in pending(&old, d(2026, 10, 26), &state) {
        mark(&mut state, &g);
    }
    let new = subs(&[("A", Some(d(2027, 11, 18)))]);
    assert!(pending(&new, d(2026, 11, 11), &state).is_empty());
    assert!(pending(&new, d(2026, 11, 18), &state).is_empty());
    let out = pending(&new, d(2027, 10, 20), &state);
    assert_eq!(stages(&out), [Stage::Yellow]);
    prune(&mut state, &new);
    assert!(state.keys().all(|k| !k.contains("2026-11-18")));
}

#[test]
fn test_renewal_after_orange_sent_new_date_starts_fresh_yellow() {
    let mut state = State::new();
    let old = subs(&[("A", Some(d(2026, 11, 18)))]);
    for g in pending(&old, d(2026, 11, 12), &state) {
        mark(&mut state, &g);
    }
    let new = subs(&[("A", Some(d(2026, 12, 10)))]);
    assert_eq!(
        stages(&pending(&new, d(2026, 11, 12), &state)),
        [Stage::Yellow]
    );
}

#[test]
fn test_grouping_same_stage_same_date() {
    let s = subs(&[
        ("A", Some(d(2026, 11, 18))),
        ("B", Some(d(2026, 11, 18))),
        ("C", Some(d(2026, 11, 20))),
        ("D", Some(d(2027, 1, 1))),
    ]);
    let out = pending(&s, d(2026, 10, 26), &State::new());
    let got: Vec<_> = out
        .iter()
        .map(|g| {
            (
                g.stage,
                g.expires,
                g.items.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (Stage::Yellow, d(2026, 11, 18), vec!["A", "B"]),
            (Stage::Yellow, d(2026, 11, 20), vec!["C"])
        ]
    );
}

#[test]
fn test_message_layout_single() {
    let g = pending(
        &[sub(
            "Treasure Maps",
            "indexer, free User API",
            Some(d(2026, 11, 18)),
        )],
        d(2026, 10, 19),
        &State::new(),
    )
    .remove(0);
    let m = render(&g, 0.0);
    let lines: Vec<&str> = m.split('\n').collect();
    assert_eq!(lines[0], "🟡 <b>Treasure Maps ends in 30 days</b>");
    assert_eq!(lines[1], "");
    assert_eq!(lines[2], "📅 Wed, 18 Nov 2026");
    assert_eq!(lines[3], "• <b>Treasure Maps</b> · indexer, free User API");
    assert_eq!(lines[4], "");
    assert!(lines[5].starts_with("<blockquote expandable>") && m.ends_with("</blockquote>"));
    assert!(m.contains("<a href=\"https://due-dates.holy-grail.ch/\">due dates page</a>") && !m.contains("due-dates.toml") && !m.contains('`'));
}

#[test]
fn test_message_layout_group() {
    let g = pending(
        &[
            sub("Treasure Maps", "indexer", Some(d(2026, 11, 18))),
            sub("Eweka", "Usenet provider", Some(d(2026, 11, 18))),
        ],
        d(2026, 10, 26),
        &State::new(),
    )
    .remove(0);
    let m = render(&g, 0.0);
    let lines: Vec<&str> = m.split('\n').collect();
    assert_eq!(lines[0], "🟡 <b>2 subscriptions end in 23 days</b>");
    assert_eq!(lines[2], "📅 Wed, 18 Nov 2026");
    assert_eq!(
        lines[3..5],
        [
            "• <b>Treasure Maps</b> · indexer",
            "• <b>Eweka</b> · Usenet provider"
        ]
    );
}

#[test]
fn test_titles_per_stage_and_plural() {
    let mk = |today: Date, names: &[&str]| {
        let rows: Vec<(&str, Option<Date>)> =
            names.iter().map(|n| (*n, Some(d(2026, 11, 18)))).collect();
        pending(&subs(&rows), today, &State::new()).remove(0)
    };
    assert_eq!(
        first_line(&render(&mk(d(2026, 11, 11), &["A"]), 0.0)),
        "🟠 <b>A ends in 7 days</b>"
    );
    assert_eq!(
        first_line(&render(&mk(d(2026, 11, 17), &["A"]), 0.0)),
        "🟠 <b>A ends in 1 day</b>"
    );
    assert_eq!(
        first_line(&render(&mk(d(2026, 11, 18), &["A"]), 0.0)),
        "🔴 <b>A ends today</b>"
    );
    assert_eq!(
        first_line(&render(&mk(d(2026, 11, 19), &["A"]), 0.0)),
        "🔴 <b>A expired yesterday</b>"
    );
    assert_eq!(
        first_line(&render(&mk(d(2026, 10, 19), &["A", "B"]), 0.0)),
        "🟡 <b>2 subscriptions end in 30 days</b>"
    );
    assert_eq!(
        first_line(&render(&mk(d(2026, 11, 19), &["A", "B"]), 0.0)),
        "🔴 <b>2 subscriptions expired yesterday</b>"
    );
    assert!(render(&mk(d(2026, 11, 19), &["A"]), 0.0).contains("📅 ended Wed, 18 Nov 2026"));
}

#[test]
fn test_html_is_escaped() {
    let g = pending(
        &[sub("A<b>&Co", "x", Some(d(2026, 11, 18)))],
        d(2026, 11, 18),
        &State::new(),
    )
    .remove(0);
    let m = render(&g, 0.0);
    assert!(m.contains("A&lt;b&gt;&amp;Co") && !m.contains("A<b>&Co"));
}

#[test]
fn test_cache_age_only_when_old() {
    let g = pending(
        &subs(&[("A", Some(d(2026, 11, 18)))]),
        d(2026, 11, 18),
        &State::new(),
    )
    .remove(0);
    assert!(!render(&g, 0.0).to_lowercase().contains("list is"));
    assert!(render(&g, 3.0).contains("Due-date list is 3 days old"));
    assert!(render(&g, 9.0).contains("⚠️ Due-date list is 9 days old (due-dates build failing)"));
}

#[test]
fn test_stale_threshold() {
    assert!(!is_stale(7.0) && is_stale(8.0));
}

#[test]
fn test_parse_due_keeps_telegram_items_only() {
    let mut items = subs_items();
    items.push(domain());
    items.extend(ddns_items());
    items.extend(other());
    let subs = parse_due(&due_json(&items, GEN)).unwrap();
    assert_eq!(
        subs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        [
            "Treasure Maps",
            "Eweka",
            "NZBgeek",
            "holy-grail.ch",
            "a.ddns.net",
            "b.ddns.net"
        ]
    );
    assert_eq!(
        subs[0],
        Sub {
            name: "Treasure Maps".into(),
            kind: "indexer, free User API".into(),
            expires: Some(d(2026, 11, 18)),
            lead: Some(vec![30, 7, 0]),
            ..Sub::default()
        }
    );
    assert!(subs[2].lifetime && subs[2].expires.is_none());
    assert!(subs[4].ddns && subs[4].expires == Some(d(2026, 12, 10)));
}

#[test]
fn test_parse_due_rejects_garbage_and_empty_lists() {
    for bad in [
        "not json".to_string(),
        "[]".to_string(),
        json!({"items": []}).to_string(),
        json!({"items": [{"title": "x"}]}).to_string(),
    ] {
        assert!(parse_due(&bad).is_err(), "{bad}");
    }
}

#[test]
fn test_item_without_date_is_skipped() {
    let one = &subs_items()[..1];
    let mut with_domain = one.to_vec();
    with_domain.push(item("d", "d.ch", "domain", None, ""));
    assert_eq!(
        parse_due(&due_json(&with_domain, GEN)),
        parse_due(&due_json(one, GEN))
    );
}

#[test]
fn test_stage_for_lead_lists() {
    for left in -3..40 {
        assert_eq!(
            stage_for(left, &[30, 7, 0], false),
            stage(left, false),
            "{left}"
        );
        assert_eq!(
            stage_for(left, &[5, 3, 1, 0], true),
            stage(left, true),
            "{left}"
        );
    }
    let want = [
        (8, None),
        (7, Some(Stage::Yellow)),
        (1, Some(Stage::Yellow)),
        (0, Some(Stage::Red)),
        (-1, Some(Stage::Expired)),
        (-2, None),
    ];
    for (left, st) in want {
        assert_eq!(stage_for(left, &[7, 0], false), st, "{left}");
    }
}

#[test]
fn test_reminder_sequence_with_its_own_lead() {
    let s = [Sub {
        name: "Backup decision".into(),
        expires: Some(d(2026, 12, 22)),
        lead: Some(vec![7, 0]),
        reminder: true,
        howto: Some("Delete it.".into()),
        ..Sub::default()
    }];
    let (mut state, mut seen) = (State::new(), vec![]);
    let mut day = d(2026, 12, 1);
    while day <= d(2026, 12, 25) {
        for g in pending(&s, day, &state) {
            seen.push((day, g.stage, first_line(&render(&g, 0.0)).to_string()));
            mark(&mut state, &g);
        }
        day = day.tomorrow().unwrap();
    }
    assert_eq!(
        seen,
        [
            (
                d(2026, 12, 15),
                Stage::Yellow,
                "🟡 <b>Backup decision due in 7 days</b>".to_string()
            ),
            (
                d(2026, 12, 22),
                Stage::Red,
                "🔴 <b>Backup decision due today</b>".to_string()
            ),
            (
                d(2026, 12, 23),
                Stage::Expired,
                "🔴 <b>Backup decision was due yesterday</b>".to_string()
            )
        ]
    );
}

#[test]
fn test_token_howto_and_the_date_hint() {
    let it = with(
        item(
            "hub",
            "Docker Hub token",
            "token",
            Some("2027-11-15"),
            "WG Chores image builds",
        ),
        json!({"howto": "New token on hub.docker.com."}),
    );
    let s = parse_due(&due_json(&[it], GEN)).unwrap();
    let m = render(&pending(&s, d(2027, 10, 16), &State::new())[0], 0.0);
    assert!(m.contains("🟡 <b>Docker Hub token ends in 30 days</b>"));
    assert!(m.contains("New token on hub.docker.com. Then set the new date on the <a href=\"https://due-dates.holy-grail.ch/\">due dates page</a> (or <code>due-dates set &lt;id&gt; &lt;date&gt;</code> on fastpi)."));
}

fn json_age_days(generated: &str, now: f64) -> f64 {
    list_age_days(&due_json(&subs_items(), generated), now).unwrap()
}

#[test]
fn test_list_age_from_generated() {
    let now = secs(ts("2026-10-10T03:00:00Z"));
    assert!((json_age_days("2026-10-01T03:00:00Z", now) - 9.0).abs() < 0.01);
}

#[test]
fn test_yellow_goes_to_the_digest_not_telegram_and_does_not_repeat() {
    let (mut sent, mut noted) = (Vec::<String>::new(), Vec::<String>::new());
    let t = TempDir::new();
    let code = run_t(
        &t.0,
        &subs_items(),
        &mut |m| {
            sent.push(m.into());
            Ok(true)
        },
        d(2026, 10, 26),
        &mut |m| {
            noted.push(m.into());
            Ok(true)
        },
    );
    assert_eq!(code, 0);
    assert!(sent.is_empty());
    assert_eq!(
        noted,
        ["2 subscriptions end in 23 days (Wed, 18 Nov 2026): Treasure Maps, Eweka"]
    );
    run_t(
        &t.0,
        &subs_items(),
        &mut |m| {
            sent.push(m.into());
            Ok(true)
        },
        d(2026, 10, 27),
        &mut |m| {
            noted.push(m.into());
            Ok(true)
        },
    );
    assert!(noted.len() == 1 && sent.is_empty());
    let state: Value =
        serde_json::from_str(&fs::read_to_string(t.0.join("state").join("state.json")).unwrap())
            .unwrap();
    assert!(!state.as_object().unwrap().is_empty());
}

#[test]
fn test_orange_still_goes_to_telegram_once() {
    let (mut sent, mut noted) = (Vec::<String>::new(), Vec::<String>::new());
    let t = TempDir::new();
    let code = run_t(
        &t.0,
        &subs_items(),
        &mut |m| {
            sent.push(m.into());
            Ok(true)
        },
        d(2026, 11, 11),
        &mut |m| {
            noted.push(m.into());
            Ok(true)
        },
    );
    assert_eq!(code, 0);
    assert!(noted.is_empty() && sent.len() == 1 && sent[0].contains("end in 7 days"));
    run_t(
        &t.0,
        &subs_items(),
        &mut |m| {
            sent.push(m.into());
            Ok(true)
        },
        d(2026, 11, 12),
        &mut |m| {
            noted.push(m.into());
            Ok(true)
        },
    );
    assert_eq!(sent.len(), 1);
}

#[test]
fn test_digest_note_is_plain_text() {
    let mut noted = Vec::<String>::new();
    let t = TempDir::new();
    run_t(
        &t.0,
        &[item("x", "A & <B>", "subscription", Some("2026-11-18"), "")],
        &mut yes,
        d(2026, 10, 26),
        &mut |m| {
            noted.push(m.into());
            Ok(true)
        },
    );
    assert_eq!(noted, ["A & <B> ends in 23 days (Wed, 18 Nov 2026)"]);
}

#[test]
fn test_notify_digest_calls_the_shared_helper() {
    let t = TempDir::new();
    let script = t.0.join("notify.sh");
    fs::write(
        &script,
        "#!/bin/sh\nprintf '%s\\n' \"$0\" \"$@\" > \"$(dirname \"$0\")/args\"\n",
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&script)
        .status()
        .unwrap();
    assert!(notify_digest(&script, "x ends in 3 days").unwrap());
    let calls = fs::read_to_string(t.0.join("args")).unwrap();
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        [
            script.to_str().unwrap(),
            "digest",
            "subscription-alerts",
            "x ends in 3 days"
        ]
    );
}

#[test]
fn test_run_failed_send_is_retried_next_time() {
    let mut sent = Vec::<String>::new();
    let t = TempDir::new();
    assert_eq!(
        run_t(&t.0, &subs_items(), &mut no, d(2026, 11, 11), &mut yes),
        1
    );
    assert_eq!(
        run_t(
            &t.0,
            &subs_items(),
            &mut |m| {
                sent.push(m.into());
                Ok(true)
            },
            d(2026, 11, 11),
            &mut yes
        ),
        0
    );
    assert_eq!(sent.len(), 1);
}

#[test]
fn test_run_failed_note_is_retried_next_time() {
    let mut noted = Vec::<String>::new();
    let t = TempDir::new();
    assert_eq!(
        run_t(&t.0, &subs_items(), &mut yes, d(2026, 10, 26), &mut no),
        1
    );
    assert_eq!(
        run_t(&t.0, &subs_items(), &mut yes, d(2026, 10, 26), &mut |m| {
            noted.push(m.into());
            Ok(true)
        }),
        0
    );
    assert_eq!(noted.len(), 1);
}

#[test]
fn test_run_old_list_still_alerts_and_mentions_age() {
    let mut sent = Vec::<String>::new();
    let t = TempDir::new();
    let p = write_due(&t.0, &subs_items(), Some("2026-11-02T03:00:00Z"));
    let now = secs(ts("2026-11-11T04:00:00Z"));
    assert_eq!(
        run(
            &t.0.join("state"),
            &p,
            &mut |m| {
                sent.push(m.into());
                Ok(true)
            },
            d(2026, 11, 11),
            now,
            &mut yes
        ),
        0
    );
    assert!(
        sent.len() == 1
            && sent[0].contains("end in 7 days")
            && sent[0].contains("9 days old (due-dates build failing)")
    );
}

#[test]
fn test_run_without_the_list_is_an_error_not_a_crash() {
    let t = TempDir::new();
    assert_eq!(
        run(
            &t.0.join("state"),
            &t.0.join("missing.json"),
            &mut yes,
            d(2026, 10, 26),
            now_secs(),
            &mut yes
        ),
        1
    );
}

#[test]
fn test_domain_howto() {
    let s = parse_due(&due_json(&[domain()], GEN)).unwrap();
    assert_eq!(
        s[0].howto.as_deref(),
        Some(
            "Renew holy-grail.ch at GoDaddy (yearly at godaddy.com); Cloudflare only does the DNS. Then set the new date on the <a href=\"https://due-dates.holy-grail.ch/\">due dates page</a> (or <code>due-dates set &lt;id&gt; &lt;date&gt;</code> on fastpi)."
        )
    );
}

#[test]
fn test_run_warns_for_a_domain_with_its_own_howto() {
    let mut sent = Vec::<String>::new();
    let t = TempDir::new();
    let mut items = subs_items();
    items.push(domain());
    assert_eq!(
        run_t(
            &t.0,
            &items,
            &mut |m| {
                sent.push(m.into());
                Ok(true)
            },
            d(2027, 2, 10),
            &mut yes
        ),
        0
    );
    assert!(
        sent.len() == 1
            && sent[0].contains("holy-grail.ch ends in 7 days")
            && sent[0].contains("· domain, GoDaddy (DNS Cloudflare)")
    );
    assert!(sent[0].contains("Renew holy-grail.ch at GoDaddy (yearly at godaddy.com)"));
}

fn ddns_subs() -> Vec<Sub> {
    parse_due(&due_json(&ddns_items(), GEN)).unwrap()
}

#[test]
fn test_ddns_items_are_flagged() {
    let got = ddns_subs();
    assert_eq!(
        got.iter()
            .map(|s| (s.name.as_str(), s.expires, s.kind.as_str()))
            .collect::<Vec<_>>(),
        [
            ("a.ddns.net", Some(d(2026, 12, 10)), "No-IP hostname"),
            ("b.ddns.net", Some(d(2026, 12, 10)), "No-IP hostname")
        ]
    );
    assert!(got.iter().all(|s| s.ddns));
}

#[test]
fn test_ddns_stage_timing() {
    let want = [
        (8, None),
        (6, None),
        (5, Some(Stage::Yellow)),
        (4, Some(Stage::Yellow)),
        (3, Some(Stage::Orange)),
        (2, Some(Stage::Orange)),
        (1, Some(Stage::Red1)),
        (0, Some(Stage::Red)),
        (-1, Some(Stage::Expired)),
        (-2, None),
    ];
    for (left, st) in want {
        assert_eq!(stage(left, true), st, "{left}");
    }
}

#[test]
fn test_ddns_sequence_once_each_and_fresh_on_new_date() {
    let mut state = State::new();
    let mut seen = vec![];
    for day in 0..33 {
        let today = d(2026, 11, 10)
            .checked_add(jiff::Span::new().days(day))
            .unwrap();
        for g in pending(&ddns_subs(), today, &state) {
            seen.push((today, g.stage, g.items.len()));
            mark(&mut state, &g);
        }
    }
    assert_eq!(
        seen,
        [
            (d(2026, 12, 5), Stage::Yellow, 2),
            (d(2026, 12, 7), Stage::Orange, 2),
            (d(2026, 12, 9), Stage::Red1, 2),
            (d(2026, 12, 10), Stage::Red, 2),
            (d(2026, 12, 11), Stage::Expired, 2)
        ]
    );
    let new: Vec<Sub> = ddns_subs()
        .into_iter()
        .map(|s| Sub {
            expires: Some(d(2027, 1, 9)),
            ..s
        })
        .collect();
    assert_eq!(pending(&new, d(2027, 1, 4), &state)[0].stage, Stage::Yellow);
}

#[test]
fn test_ddns_message_layout() {
    let g = pending(&ddns_subs(), d(2026, 12, 5), &State::new()).remove(0);
    let m = render(&g, 0.0);
    let lines: Vec<&str> = m.split('\n').collect();
    assert_eq!(lines[0], "🟡 <b>No-IP confirm due in 5 days</b>");
    assert_eq!(lines[2], "📅 Thu, 10 Dec 2026");
    assert!(
        m.contains("• <b>a.ddns.net</b> · No-IP hostname")
            && m.contains("• <b>b.ddns.net</b> · No-IP hostname")
    );
    for want in [
        "noip.com",
        "Dynamic DNS",
        "No-IP confirmed",
        "Confirmed today",
        "due-dates confirm",
        "due dates page",
    ] {
        assert!(m.contains(want), "{want}");
    }
    let at = |day: Date, s: &[Sub]| render(&pending(s, day, &State::new())[0], 0.0);
    assert_eq!(
        first_line(&at(d(2026, 12, 10), &ddns_subs())),
        "🔴 <b>No-IP confirm last day</b>"
    );
    assert_eq!(
        first_line(&at(d(2026, 12, 11), &ddns_subs())),
        "🔴 <b>No-IP confirm deadline passed</b>"
    );
    assert_eq!(
        first_line(&at(d(2026, 12, 9), &ddns_subs()[..1])),
        "🔴 <b>No-IP confirm due in 1 day</b>"
    );
    assert!(at(d(2026, 12, 10), &ddns_subs()).contains("deletes the hostname today"));
    assert!(at(d(2026, 12, 11), &ddns_subs()).contains("re-create the hostname at No-IP"));
}

#[test]
fn test_run_sends_ddns_once() {
    let mut sent = Vec::<String>::new();
    let t = TempDir::new();
    let mut items = subs_items();
    items.extend(ddns_items());
    assert_eq!(
        run_t(
            &t.0,
            &items,
            &mut |m| {
                sent.push(m.into());
                Ok(true)
            },
            d(2026, 12, 7),
            &mut yes
        ),
        0
    );
    assert_eq!(sent.iter().filter(|m| m.contains("No-IP")).count(), 1);
    assert_eq!(
        run_t(
            &t.0,
            &items,
            &mut |m| {
                sent.push(m.into());
                Ok(true)
            },
            d(2026, 12, 8),
            &mut yes
        ),
        0
    );
    assert_eq!(sent.iter().filter(|m| m.contains("No-IP")).count(), 1);
}

#[test]
fn test_test_message() {
    assert!(first_line(&test_message()).starts_with("🧪 <b>Test: "));
}
