use crate::points::{self, Res, Stage, State, YELLOW};
use crate::store;
use jiff::{SignedDuration, Timestamp};
use std::io::Write;
use std::path::PathBuf;

pub const USAGE: &str = "MyAnonamouse bonus-points estimator. Makes no call to MyAnonamouse: last known balance + earning rate = estimate. See Docker/MAM-Points/README.md.
Usage: mam-points status | set N [--rate R] | spent N | reset | rate R | check [--preview]  (preview sends a sample yellow alert with made-up points)
       mam-points serve | health  (the web page and its container healthcheck)";

pub struct Config {
    pub state: PathBuf,
    pub prom: PathBuf,
}

type Change<'a> = Box<dyn FnOnce(Option<&State>) -> Res<State> + 'a>;

fn preview(s: &State, now: Timestamp) -> String {
    let since = SignedDuration::from_micros((100.0 / s.rate * 3.6e9).round() as i64);
    let demo = points::new_state(YELLOW + 100.0, s.rate, now - since, s.epoch);
    points::render(Stage::Yellow, &demo, now, true)
}

pub fn run(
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
            return match points::require(store::load(&cfg.state).as_ref()) {
                Ok(s) => {
                    let _ = writeln!(out, "{}", points::status_text(s, now));
                    0
                }
                Err(e) => {
                    let _ = writeln!(err, "mam-points: {e}");
                    2
                }
            };
        }
        ["check", "--preview"] => {
            return match points::require(store::load(&cfg.state).as_ref()) {
                Ok(s) => i32::from(!send(&preview(s, now))),
                Err(e) => {
                    let _ = writeln!(err, "mam-points: {e}");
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
    match store::update(&cfg.state, Some(&cfg.prom), now, change) {
        Ok(s) => {
            if !is_check {
                let _ = writeln!(out, "{}", points::status_text(&s, now));
            }
            0
        }
        Err(e) => {
            let _ = writeln!(err, "mam-points: {e}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::points::tests::{h, st_full, t0};
    use crate::store::tests::TempDir;
    use crate::store::{load, save};

    struct Run {
        code: i32,
        out: String,
        err: String,
        sent: Vec<String>,
    }

    fn go(cfg: &Config, args: &[&str], now: Timestamp, send_ok: bool) -> Run {
        let (mut out, mut err, mut sent) = (vec![], vec![], vec![]);
        let code = run(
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
        Config {
            state: d.0.join("state.json"),
            prom: d.0.join("mam_points.prom"),
        }
    }

    #[test]
    fn status_without_state_is_an_error() {
        let d = TempDir::new("cli-none");
        let r = go(&cfg(&d), &[], t0(), true);
        assert_eq!(r.code, 2);
        assert_eq!(
            r.err,
            "mam-points: no state yet: run mam-points set N --rate R\n"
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
        let s = load(&c.state).unwrap();
        assert_eq!((s.points, s.rate, s.epoch), (51655.0, 309.9, 1));
        assert!(
            std::fs::read_to_string(&c.prom)
                .unwrap()
                .contains("mam_points_estimated 51655")
        );
        assert_eq!(go(&c, &["status"], t0(), true).out, r.out);
    }

    #[test]
    fn bad_number_and_bad_usage() {
        let d = TempDir::new("cli-bad");
        let c = cfg(&d);
        let r = go(&c, &["set", "abc"], t0(), true);
        assert_eq!(
            (r.code, r.err.as_str()),
            (2, "mam-points: not a number: 'abc'\n")
        );
        assert!(load(&c.state).is_none());
        for args in [
            &["bogus"][..],
            &["set", "5", "--rate"],
            &["set", "5", "--rat", "3"],
            &["status", "x"],
            &["check", "--now"],
        ] {
            let r = go(&c, args, t0(), true);
            assert_eq!(r.code, 2, "{args:?}");
            assert!(r.err.contains("Usage: mam-points status"), "{args:?}");
        }
    }

    #[test]
    fn spent_rate_reset() {
        let d = TempDir::new("cli-cmds");
        let c = cfg(&d);
        save(&c.state, &st_full(51655.0, 309.9, 1)).unwrap();
        assert_eq!(go(&c, &["spent", "25000"], h(10.0), true).code, 0);
        assert!((load(&c.state).unwrap().points - 29754.0).abs() < 1e-6);
        assert_eq!(go(&c, &["rate", "100"], h(10.0), true).code, 0);
        assert_eq!(load(&c.state).unwrap().rate, 100.0);
        assert_eq!(go(&c, &["reset"], h(10.0), true).code, 0);
        let s = load(&c.state).unwrap();
        assert_eq!((s.points, s.epoch), (0.0, 4));
    }

    #[test]
    fn check_sends_once_and_remembers_the_day() {
        let d = TempDir::new("cli-check");
        let c = cfg(&d);
        save(&c.state, &st_full(89000.0, 309.9, 1)).unwrap();
        let r = go(&c, &["check"], h(4.0), true);
        assert_eq!((r.code, r.sent.len()), (0, 1));
        assert!(r.sent[0].starts_with("🟡"));
        assert!(load(&c.state).unwrap().last_alert.is_some());
        assert!(c.prom.exists());
        assert_eq!(go(&c, &["check"], h(5.0), true).sent.len(), 0);
    }

    #[test]
    fn check_preview_sends_a_sample_and_keeps_the_state() {
        let d = TempDir::new("cli-preview");
        let c = cfg(&d);
        let before = st_full(49.0, 286.0, 7);
        save(&c.state, &before).unwrap();
        let r = go(&c, &["check", "--preview"], h(1.0), true);
        assert_eq!((r.code, r.sent.len()), (0, 1));
        assert!(r.sent[0].starts_with("🧪 Preview: 🟡 <b>≈ 90,200 MAM points"));
        assert_eq!(load(&c.state).unwrap(), before);
        assert_eq!(go(&c, &["check", "--preview"], h(1.0), false).code, 1);
    }
}
