use crate::file::{self, Source};
use crate::points::{self, Res, Stage, State, YELLOW};
use jiff::{SignedDuration, Timestamp};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "Due dates and MyAnonamouse points in one private file (Docker/Due-Dates/README.md).
Usage: due-dates [build] | md [JSON] | set ID DATE | confirm ID | edit
       due-dates mam status | set N [--rate R] | spent N | reset | rate R | check [--preview]  (preview sends a sample yellow alert with made-up points)
       due-dates serve | health  (the web page and its container healthcheck)";

pub struct Config {
    pub source: PathBuf,
    pub prom: PathBuf,
    pub textfiles: PathBuf,
}

type Change<'a> = Box<dyn FnOnce(Option<&State>) -> Res<State> + 'a>;

fn preview(s: &State, now: Timestamp) -> String {
    let since = SignedDuration::from_micros((100.0 / s.rate * 3.6e9).round() as i64);
    let demo = points::new_state(YELLOW + 100.0, s.rate, now - since, s.epoch);
    points::render(Stage::Yellow, &demo, now, true)
}

fn zurich_today(now: Timestamp) -> jiff::civil::Date {
    now.to_zoned(jiff::tz::TimeZone::get("Europe/Zurich").expect("bundled time zone database"))
        .date()
}

fn fail(err: &mut dyn Write, e: impl std::fmt::Display) -> i32 {
    let _ = writeln!(err, "due-dates: {e}");
    2
}

fn edit_file(cfg: &Config, now: Timestamp, editor: &mut dyn FnMut(&Path) -> bool) -> Res<bool> {
    let before = std::fs::read_to_string(&cfg.source)
        .map_err(|e| format!("{}: {e}", cfg.source.display()))?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let copy = std::env::temp_dir().join(format!(
        "due-dates-edit-{}-{nanos}.toml",
        std::process::id()
    ));
    std::fs::write(&copy, &before).map_err(|e| format!("{}: {e}", copy.display()))?;
    let ok = editor(&copy);
    let edited = std::fs::read_to_string(&copy);
    let _ = std::fs::remove_file(&copy);
    if !ok {
        return Err("editor failed, nothing saved".into());
    }
    let edited = edited.map_err(|e| format!("edited copy: {e}"))?;
    if edited == before {
        return Ok(false);
    }
    let new = file::parse(&edited).map_err(|e| format!("not saved: {e}"))?;
    file::update(&cfg.source, now, |src| {
        if src.to_string() != before {
            return Err(
                "not saved: the file changed while you edited it (page or timer); run edit again"
                    .into(),
            );
        }
        *src = new;
        Ok(())
    })?;
    Ok(true)
}

// Every command but serve and health. edit runs the editor on a copy; send delivers a Telegram message.
pub fn run(
    args: &[&str],
    cfg: &Config,
    now: Timestamp,
    editor: &mut dyn FnMut(&Path) -> bool,
    send: &mut dyn FnMut(&str) -> bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match args {
        [] | ["build"] => {
            let fetched = crate::build::fetch_textfiles(&cfg.textfiles);
            match file::update(&cfg.source, now, |s| {
                s.set_fetched(fetched);
                Ok(())
            }) {
                Ok(_) => 0,
                Err(e) => {
                    let _ = writeln!(err, "due-dates: {e}; old list kept");
                    1
                }
            }
        }
        ["md"] | ["md", _] => {
            let json = args
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| file::view_path(&cfg.source));
            let view = std::fs::read_to_string(&json)
                .map_err(|e| e.to_string())
                .and_then(|t| {
                    serde_json::from_str::<crate::build::View>(&t).map_err(|e| e.to_string())
                });
            match view {
                Ok(v) => {
                    let _ = write!(out, "{}", crate::build::markdown(&v, zurich_today(now)));
                    0
                }
                Err(e) => fail(err, format!("{}: {e}", json.display())),
            }
        }
        ["set", id, date] => {
            let mut said = String::new();
            match file::update(&cfg.source, now, |s| {
                s.set_from_text(id, date)?;
                let e = s.due.iter().find(|e| e.id == *id).expect("just set");
                let field = s.editable(id).expect("editable");
                let d = if field == "date" { e.date } else { e.confirmed };
                said = format!("{}: {field} = {}", e.title, d.expect("just set"));
                Ok(())
            }) {
                Ok(_) => {
                    let _ = writeln!(out, "{said}");
                    0
                }
                Err(e) => fail(err, e),
            }
        }
        ["confirm", id] => {
            let today = zurich_today(now);
            let mut title = String::new();
            match file::update(&cfg.source, now, |s| {
                s.confirm(id, today)?;
                title = s
                    .due
                    .iter()
                    .find(|e| e.id == *id)
                    .expect("just confirmed")
                    .title
                    .clone();
                Ok(())
            }) {
                Ok(_) => {
                    let _ = writeln!(
                        out,
                        "{title}: confirmed = {today}, ends {}",
                        today + jiff::Span::new().days(30)
                    );
                    0
                }
                Err(e) => fail(err, e),
            }
        }
        ["edit"] => match edit_file(cfg, now, editor) {
            Ok(true) => {
                let _ = writeln!(out, "saved");
                0
            }
            Ok(false) => {
                let _ = writeln!(out, "no change");
                0
            }
            Err(e) => fail(err, e),
        },
        ["mam", "import", old] => {
            let state = std::fs::read_to_string(old)
                .map_err(|e| format!("{old}: {e}"))
                .and_then(|t| serde_json::from_str::<State>(&t).map_err(|e| format!("{old}: {e}")));
            let state = match state {
                Ok(s) => s,
                Err(e) => return fail(err, e),
            };
            match file::update(&cfg.source, now, |s| {
                if s.mam.is_some() {
                    return Err("[mam] exists already, nothing imported".into());
                }
                s.set_mam(&state);
                Ok(())
            }) {
                Ok(_) => {
                    let _ = writeln!(out, "{}", points::status_text(&state, now));
                    0
                }
                Err(e) => fail(err, e),
            }
        }
        ["mam", rest @ ..] => mam(rest, cfg, now, send, out, err),
        _ => fail(err, format!("unknown command\n{USAGE}")),
    }
}

pub fn write_prom(path: &Path, s: &State, now: Timestamp) -> std::io::Result<()> {
    if !path.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    let text = [
        "# TYPE mam_points_estimated gauge".to_string(),
        format!("mam_points_estimated {}", points::estimate(s, now) as i64),
        "# TYPE mam_points_rate_per_hour gauge".to_string(),
        format!("mam_points_rate_per_hour {}", points::g(s.rate)),
        "# TYPE mam_points_last_update_timestamp_seconds gauge".to_string(),
        format!(
            "mam_points_last_update_timestamp_seconds {}",
            s.updated.as_second()
        ),
        String::new(),
    ]
    .join("\n");
    file::atomic(path, &text)
}

fn current(source: &Path) -> Res<State> {
    let src: Source = file::read(source)?;
    points::require(src.mam.as_ref()).cloned()
}

// The MAM points commands: state in [mam] of the source file, written under its lock.
pub fn mam(
    args: &[&str],
    cfg: &Config,
    now: Timestamp,
    send: &mut dyn FnMut(&str) -> bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let num = points::parse_number;
    let change: Change = match args {
        [] | ["status"] => {
            return match current(&cfg.source) {
                Ok(s) => {
                    let _ = writeln!(out, "{}", points::status_text(&s, now));
                    0
                }
                Err(e) => {
                    let _ = writeln!(err, "due-dates: {e}");
                    2
                }
            };
        }
        ["check", "--preview"] => {
            return match current(&cfg.source) {
                Ok(s) => i32::from(!send(&preview(&s, now))),
                Err(e) => {
                    let _ = writeln!(err, "due-dates: {e}");
                    2
                }
            };
        }
        ["check"] => Box::new(|s| Ok(points::check(points::require(s)?.clone(), now, &mut *send))),
        ["set", n] => {
            let n = n.to_string();
            Box::new(move |s| points::cmd_set(s, num(&n)?, now, None))
        }
        ["set", n, "--rate", r] => {
            let (n, r) = (n.to_string(), r.to_string());
            Box::new(move |s| points::cmd_set(s, num(&n)?, now, Some(num(&r)?)))
        }
        ["spent", n] => {
            let n = n.to_string();
            Box::new(move |s| points::cmd_spent(s, num(&n)?, now))
        }
        ["reset"] => Box::new(|s| points::cmd_reset(s, now)),
        ["rate", r] => {
            let r = r.to_string();
            Box::new(move |s| points::cmd_rate(s, num(&r)?, now))
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    let is_check = args == ["check"];
    let result = file::update(&cfg.source, now, |src| {
        let new = change(src.mam.as_ref())?;
        src.set_mam(&new);
        Ok(())
    });
    match result.map(|src| src.mam) {
        Ok(Some(s)) => {
            if let Err(e) = write_prom(&cfg.prom, &s, now) {
                let _ = writeln!(err, "due-dates: cannot write {}: {e}", cfg.prom.display());
            }
            if !is_check {
                let _ = writeln!(out, "{}", points::status_text(&s, now));
            }
            0
        }
        Ok(None) => 2,
        Err(e) => {
            let _ = writeln!(err, "due-dates: {e}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::tests::{SOURCE, TempDir};
    use crate::points::tests::{h, st_full, t0};

    struct Run {
        code: i32,
        out: String,
        err: String,
        sent: Vec<String>,
    }

    fn go(cfg: &Config, args: &[&str], now: Timestamp, send_ok: bool) -> Run {
        let (mut out, mut err, mut sent) = (vec![], vec![], vec![]);
        let code = mam(
            args,
            cfg,
            now,
            &mut |m| {
                sent.push(m.to_string());
                send_ok
            },
            &mut out,
            &mut err,
        );
        Run {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
            sent,
        }
    }

    fn cfg(d: &TempDir) -> Config {
        let source = d.0.join("due-dates.toml");
        if !source.exists() {
            std::fs::write(&source, SOURCE).unwrap();
        }
        Config {
            source,
            prom: d.0.join("mam_points.prom"),
            textfiles: d.0.join("textfiles"),
        }
    }

    fn load(c: &Config) -> Option<State> {
        file::read(&c.source).unwrap().mam
    }

    fn save(c: &Config, s: &State) {
        file::update(&c.source, t0(), |src| {
            src.set_mam(s);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn status_without_state_is_an_error() {
        let d = TempDir::new("cli-none");
        let r = go(&cfg(&d), &["status"], t0(), true);
        assert_eq!(
            (r.code, r.err.as_str()),
            (
                2,
                "due-dates: no state yet: run due-dates mam set N --rate R\n"
            )
        );
    }

    #[test]
    fn set_saves_prints_status_and_prom() {
        let d = TempDir::new("cli-set");
        let c = cfg(&d);
        let r = go(&c, &["set", "51,655", "--rate", "309.9"], t0(), true);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out
                .starts_with("Estimate now:   ≈ 51,655 points (cap 99,999)\n")
        );
        let s = load(&c).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (51655.0, 309.9, 1));
        assert!(
            std::fs::read_to_string(&c.prom)
                .unwrap()
                .contains("mam_points_estimated 51655")
        );
        assert_eq!(go(&c, &["status"], t0(), true).out, r.out);
        assert_eq!(
            file::read(&c.source).unwrap().due.len(),
            6,
            "the due list stays"
        );
        assert!(d.0.join("due-dates.json").exists());
    }

    #[test]
    fn bad_number_and_bad_usage() {
        let d = TempDir::new("cli-bad");
        let c = cfg(&d);
        let r = go(&c, &["set", "abc"], t0(), true);
        assert_eq!(
            (r.code, r.err.as_str()),
            (2, "due-dates: not a number: 'abc'\n")
        );
        assert!(load(&c).is_none());
        for args in [
            &["bogus"][..],
            &["set", "5", "--rate"],
            &["set", "5", "--rat", "3"],
            &["status", "x"],
            &["check", "--now"],
        ] {
            let r = go(&c, args, t0(), true);
            assert_eq!(r.code, 2, "{args:?}");
            assert!(r.err.contains("Usage: due-dates"), "{args:?}");
        }
    }

    #[test]
    fn spent_rate_reset() {
        let d = TempDir::new("cli-cmds");
        let c = cfg(&d);
        save(&c, &st_full(51655.0, 309.9, 1));
        assert_eq!(go(&c, &["spent", "25000"], h(10.0), true).code, 0);
        assert!((load(&c).unwrap().points - 29754.0).abs() < 1e-6);
        assert_eq!(go(&c, &["rate", "100"], h(10.0), true).code, 0);
        assert_eq!(load(&c).unwrap().rate, 100.0);
        assert_eq!(go(&c, &["reset"], h(10.0), true).code, 0);
        let s = load(&c).unwrap();
        assert_eq!((s.points, s.epoch), (0.0, 4));
    }

    #[test]
    fn check_sends_once_and_remembers_the_day() {
        let d = TempDir::new("cli-check");
        let c = cfg(&d);
        save(&c, &st_full(89000.0, 309.9, 1));
        let r = go(&c, &["check"], h(4.0), true);
        assert_eq!((r.code, r.sent.len()), (0, 1));
        assert!(r.sent[0].starts_with("🟡"));
        assert!(load(&c).unwrap().last_alert.is_some());
        assert!(c.prom.exists());
        assert_eq!(go(&c, &["check"], h(5.0), true).sent.len(), 0);
    }

    #[test]
    fn check_preview_sends_a_sample_and_keeps_the_state() {
        let d = TempDir::new("cli-preview");
        let c = cfg(&d);
        let before = st_full(49.0, 286.0, 7);
        save(&c, &before);
        let r = go(&c, &["check", "--preview"], h(1.0), true);
        assert_eq!((r.code, r.sent.len()), (0, 1));
        assert!(r.sent[0].starts_with("🧪 Preview: 🟡 <b>≈ 90,200 MAM points"));
        assert_eq!(load(&c).unwrap(), before);
        assert_eq!(go(&c, &["check", "--preview"], h(1.0), false).code, 1);
    }

    fn run_all(c: &Config, args: &[&str], edit: &mut dyn FnMut(&Path) -> bool) -> Run {
        let (mut out, mut err) = (vec![], vec![]);
        let code = run(args, c, t0(), edit, &mut |_| true, &mut out, &mut err);
        Run {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
            sent: vec![],
        }
    }

    fn no_editor(_: &Path) -> bool {
        panic!("editor not expected")
    }

    #[test]
    fn set_and_confirm_from_the_command_line() {
        let d = TempDir::new("cli-dates");
        let c = cfg(&d);
        let r = run_all(&c, &["set", "tm", "2032-01-31"], &mut no_editor);
        assert_eq!(
            (r.code, r.out.as_str(), r.err.as_str()),
            (0, "Treasure Maps: date = 2032-01-31\n", "")
        );
        assert!(
            std::fs::read_to_string(d.0.join("due-dates.json"))
                .unwrap()
                .contains("2032-01-31")
        );
        let r = run_all(&c, &["confirm", "noip"], &mut no_editor);
        assert_eq!(
            (r.code, r.out.as_str()),
            (0, "x.ddns.net: confirmed = 2026-10-26, ends 2026-11-25\n")
        );
        let before = std::fs::read_to_string(&c.source).unwrap();
        let r = run_all(&c, &["set", "tm", "abc"], &mut no_editor);
        assert_eq!(
            (r.code, r.err.as_str()),
            (2, "due-dates: not a date: 'abc' (YYYY-MM-DD)\n")
        );
        assert_eq!(std::fs::read_to_string(&c.source).unwrap(), before);
        let r = run_all(&c, &["set", "tm"], &mut no_editor);
        assert!(r.code == 2 && r.err.contains("Usage: due-dates"));
    }

    const LIVE: &str = "{\n \"epoch\": 7,\n \"last_alert\": null,\n \"points\": 49.0,\n \"rate\": 286.0,\n \"updated\": \"2026-12-09T07:08:25.777928+00:00\"\n}";

    #[test]
    fn mam_import_moves_the_old_state_file_once() {
        let d = TempDir::new("cli-import");
        let c = cfg(&d);
        let old = d.0.join("state.json");
        std::fs::write(&old, LIVE).unwrap();
        let r = run_all(
            &c,
            &["mam", "import", old.to_str().unwrap()],
            &mut no_editor,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        let s = load(&c).unwrap();
        assert_eq!(
            (s.epoch, s.points, s.rate, s.last_alert.clone()),
            (7, 49.0, 286.0, None)
        );
        assert_eq!(s.updated, "2026-12-09T07:08:25.777928Z".parse().unwrap());
        let r = run_all(
            &c,
            &["mam", "import", old.to_str().unwrap()],
            &mut no_editor,
        );
        assert_eq!(
            (r.code, r.err.as_str()),
            (2, "due-dates: [mam] exists already, nothing imported\n")
        );
    }

    #[test]
    fn edit_saves_a_valid_file_and_refuses_a_broken_one() {
        let d = TempDir::new("cli-edit");
        let c = cfg(&d);
        let r = run_all(&c, &["edit"], &mut |p: &Path| {
            let t = std::fs::read_to_string(p).unwrap();
            std::fs::write(p, t + "\n[[due]]\nid = \"new\"\ntitle = \"New\"\nkind = \"reminder\"\ndate = 2027-05-05\n").unwrap();
            true
        });
        assert_eq!((r.code, r.out.as_str()), (0, "saved\n"), "{}", r.err);
        assert_eq!(file::read(&c.source).unwrap().due.len(), 7);
        assert!(
            std::fs::read_to_string(d.0.join("due-dates.json"))
                .unwrap()
                .contains("\"new\"")
        );
        let before = std::fs::read_to_string(&c.source).unwrap();
        let r = run_all(&c, &["edit"], &mut |p: &Path| {
            std::fs::write(p, "broken = [").unwrap();
            true
        });
        assert_eq!(r.code, 2);
        assert!(
            r.err.starts_with("due-dates: not saved: invalid TOML"),
            "{}",
            r.err
        );
        assert_eq!(std::fs::read_to_string(&c.source).unwrap(), before);
    }

    #[test]
    fn edit_refuses_when_the_file_changed_meanwhile() {
        let d = TempDir::new("cli-edit-race");
        let c = cfg(&d);
        let r = run_all(&c, &["edit"], &mut |p: &Path| {
            save(&c, &st_full(1.0, 1.0, 1));
            std::fs::write(p, format!("{SOURCE}\n[[due]]\nid = \"new\"\ntitle = \"New\"\nkind = \"reminder\"\ndate = 2027-05-05\n")).unwrap();
            true
        });
        assert_eq!(r.code, 2);
        assert!(r.err.contains("changed while you edited"), "{}", r.err);
        assert!(load(&c).is_some(), "the other write stays");
    }

    #[test]
    fn edit_with_a_failed_editor_saves_nothing() {
        let d = TempDir::new("cli-edit-fail");
        let c = cfg(&d);
        let r = run_all(&c, &["edit"], &mut |_| false);
        assert_eq!(
            (r.code, r.err.as_str()),
            (2, "due-dates: editor failed, nothing saved\n")
        );
    }
}
