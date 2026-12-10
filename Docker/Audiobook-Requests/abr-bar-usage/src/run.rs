use crate::config::Config;
use crate::indexers::{since, usage};
use crate::mam::{MamCfg, Trackers, label, mam};
use crate::storage::{Fs, storage};
use crate::subs::{Sub, subscriptions};
use crate::time::{iso, local_date};
use crate::{Api, ApiError, Res, truthy};
use jiff::Timestamp;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

const NOTE: (&str, &str) = (
    "Searches and downloads go through Prowlarr to MyAnonamouse. A request stays open until a release in the requested language exists; searches made by hand on the indexer website are not counted.",
    "Suchen und Downloads laufen über Prowlarr zu MyAnonamouse. Eine Anfrage bleibt offen, bis es eine Ausgabe in der gewünschten Sprache gibt; von Hand auf der Indexer-Website gemachte Suchen werden nicht gezählt.",
);

pub struct Sources<'a> {
    pub api: Api<'a>,
    pub qbit: Option<Api<'a>>,
    pub fs: Fs<'a>,
    pub due: Option<Vec<Sub>>,
}

/// Atomic write of compact JSON (Python `json.dump(ensure_ascii=False, separators=(",", ":"))`).
pub fn write(path: &Path, data: &Value, mode: u32) -> Res<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let text = serde_json::to_string(data).map_err(|e| e.to_string())?;
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    for n in 0u32.. {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let tmp = dir.join(format!(".usage-{}-{nanos:x}{n}", std::process::id()));
        let mut f = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => continue,
            Err(e) => return Err(err(e)),
        };
        let done = f
            .write_all(text.as_bytes())
            .and_then(|()| fs::set_permissions(&tmp, fs::Permissions::from_mode(mode)))
            .and_then(|()| fs::rename(&tmp, path));
        if let Err(e) = done {
            let _ = fs::remove_file(&tmp);
            return Err(err(e));
        }
        return Ok(());
    }
    unreachable!()
}

fn read_seen(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

fn mam_run(cfg: &MamCfg, qbit: Api, seen_path: &Path, now: Timestamp) -> Res<Value> {
    let fetched = (|| -> Result<(Value, Trackers), ApiError> {
        let torrents = qbit("/torrents/info")?;
        let mut trackers = Trackers::new();
        for t in torrents.as_array().map(Vec::as_slice).unwrap_or_default() {
            let Some(h) = t.get("hash").filter(|h| truthy(h)) else {
                continue;
            };
            if t.get("tracker").is_some_and(truthy) {
                continue;
            }
            let h = h
                .as_str()
                .ok_or_else(|| ApiError("torrent hash is not a string".into()))?;
            let list = qbit(&format!("/torrents/trackers?hash={h}"))?;
            let urls = list
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter();
            trackers.insert(
                h.into(),
                urls.map(|x| {
                    x.get("url")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string()
                })
                .collect(),
            );
        }
        Ok((torrents, trackers))
    })();
    let (torrents, trackers) = match fetched {
        Ok(f) => f,
        Err(e) => {
            eprintln!("abr-bar-usage: qBittorrent unavailable: {}", e.0);
            return Ok(json!({"ok": false, "label": label()}));
        }
    };
    let (out, seen) = mam(&torrents, &trackers, &read_seen(seen_path), cfg, now)?;
    write(seen_path, &Value::Object(seen), 0o600)?;
    Ok(out)
}

pub fn run(cfg: &Config, src: Sources, out: &Path, now: Timestamp) -> Res<Value> {
    let mut subs = cfg.subscriptions.clone();
    subs.extend(src.due.unwrap_or_default());
    let mut data = json!({"ok": true, "generated": iso(now), "indexers": [], "showUnlimited": true, "note": {"en": NOTE.0, "de": NOTE.1},
                          "subscriptions": subscriptions(&subs, local_date(now))?, "storage": storage(&src.fs)});
    let api = src.api;
    let fetched = api("/indexer").and_then(|ix| {
        Ok((
            ix,
            api(&format!(
                "/history/since?date={}",
                iso(since(&cfg.indexers, now))
            ))?,
        ))
    });
    match fetched {
        Ok((indexers, history)) => {
            data["indexers"] = usage(&indexers, &history, &cfg.indexers, now)?["indexers"].take()
        }
        Err(e) => {
            data["ok"] = false.into();
            eprintln!("abr-bar-usage: Prowlarr unavailable: {}", e.0);
        }
    }
    if let (Some(m), Some(qbit)) = (&cfg.mam, src.qbit) {
        data["mam"] = mam_run(
            m,
            qbit,
            &out.parent().unwrap_or(Path::new("")).join("mam-seen.json"),
            now,
        )?;
    }
    write(out, &data, 0o644)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ApiError;
    use crate::indexers::Limits;
    use crate::mam::MamCfg;
    use crate::testutil::*;
    use jiff::civil::date;
    use serde_json::json;
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;

    fn now() -> Timestamp {
        utc(2026, 10, 28, 12, 0)
    }

    fn cfg() -> Config {
        let indexers: Limits = limits();
        Config {
            indexers,
            subscriptions: vec![],
            mam: Some(MamCfg {
                class: "VIP".into(),
                unsatisfied_limit: 150,
            }),
        }
    }

    fn due() -> Vec<Sub> {
        vec![
            Sub {
                name: "ProtonVPN Plus".into(),
                kind: "VPN".into(),
                lifetime: false,
                expires: Some(date(2027, 6, 15)),
            },
            Sub {
                name: "MAM VIP".into(),
                kind: "MyAnonamouse class".into(),
                lifetime: false,
                expires: Some(date(2026, 11, 2)),
            },
        ]
    }

    fn disks() -> Fake {
        fake(&[
            ("/lib", (1, fake_stat(2 * TIB, TIB))),
            ("/qbit", (2, fake_stat(2 * TIB, TIB))),
            ("/sab", (2, fake_stat(2 * TIB, TIB))),
        ])
    }

    fn names(v: &Value) -> Vec<&str> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect()
    }

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    fn prowlarr_empty(p: &str) -> Result<Value, ApiError> {
        Ok(if p == "/indexer" {
            indexers()
        } else {
            json!([])
        })
    }

    #[test]
    fn test_writes_only_names_and_counts() {
        let h = json!([
            ev(1, now() - hours(1), "indexerQuery"),
            ev(1, now() - hours(1), "releaseGrabbed")
        ]);
        let calls = RefCell::new(Vec::<String>::new());
        let mut api = |p: &str| {
            calls.borrow_mut().push(p.into());
            Ok(if p == "/indexer" {
                indexers()
            } else {
                h.clone()
            })
        };
        let f = disks();
        let d = TempDir::new("names");
        let out = d.0.join("usage.json");
        run(
            &cfg(),
            Sources {
                api: &mut api,
                qbit: None,
                fs: f.fs(&TEST_DISKS),
                due: Some(due()),
            },
            &out,
            now(),
        )
        .unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let data: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(mode(&out), 0o644);
        assert_eq!(data["ok"], true);
        assert_eq!(data["generated"], "2026-10-28T12:00:00Z");
        assert_eq!(
            *calls.borrow(),
            ["/indexer", "/history/since?date=2026-10-27T12:00:00Z"]
        );
        assert_eq!(row(&data, "MyAnonamouse")["downloads"]["used"], 1);
        assert_eq!(data["subscriptions"][0]["name"], "ProtonVPN Plus");
        assert_eq!(names(&data["storage"]), ["Library", "Downloads"]);
        assert_eq!(data["showUnlimited"], true);
        assert!(
            data["note"]["en"]
                .as_str()
                .unwrap()
                .starts_with("Searches and downloads go through Prowlarr to MyAnonamouse.")
        );
        assert!(data["note"].get("de").is_some());
        for leak in [
            "apikey",
            "SECRETKEY",
            "10.24",
            "AudioBookRequest",
            "Some Book",
            "example.com",
            "/lib",
            "/qbit",
            "mam_",
        ] {
            assert!(!text.contains(leak), "{leak}");
        }
    }

    #[test]
    fn test_prowlarr_down_still_writes_storage_and_subscriptions() {
        let mut api = |_: &str| Err(ApiError("connection refused".into()));
        let f = disks();
        let d = TempDir::new("down");
        let out = d.0.join("usage.json");
        run(
            &cfg(),
            Sources {
                api: &mut api,
                qbit: None,
                fs: f.fs(&TEST_DISKS),
                due: Some(due()),
            },
            &out,
            now(),
        )
        .unwrap();
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(data["ok"], false);
        assert_eq!(data["indexers"], json!([]));
        assert_eq!(data["storage"].as_array().unwrap().len(), 2);
        assert_eq!(names(&data["subscriptions"]), ["ProtonVPN Plus", "MAM VIP"]);
        assert!(!data.to_string().contains("connection refused"));
    }

    #[test]
    fn test_mam_from_qbittorrent_and_seen_state_kept_private() {
        let calls = RefCell::new(Vec::<String>::new());
        let mut qbit = |p: &str| {
            calls.borrow_mut().push(p.into());
            Ok(if p == "/torrents/info" {
                json!([
                    tor_with("a", 1, 10.0, "stalledUP", MAMT, Some("Secret Title")),
                    tor_with("b", 1, 1.0, "stalledUP", "", None)
                ])
            } else {
                json!([{"url": "** [DHT] **"}, {"url": MAMT}])
            })
        };
        let mut api = prowlarr_empty;
        let f = disks();
        let d = TempDir::new("mam");
        let out = d.0.join("usage.json");
        run(
            &cfg(),
            Sources {
                api: &mut api,
                qbit: Some(&mut qbit),
                fs: f.fs(&TEST_DISKS),
                due: Some(due()),
            },
            &out,
            now(),
        )
        .unwrap();
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let seen = d.0.join("mam-seen.json");
        let seen_text = std::fs::read_to_string(&seen).unwrap();
        assert_eq!(
            *calls.borrow(),
            ["/torrents/info", "/torrents/trackers?hash=b"]
        );
        assert_eq!(data["mam"]["ok"], true);
        assert_eq!(data["mam"]["unsatisfied"], 2);
        assert!(!data.to_string().contains("Secret Title"));
        assert!(!(data.to_string() + &seen_text).contains("PASSKEY"));
        assert_eq!(mode(&seen), 0o600);
        assert!(names(&data["subscriptions"]).contains(&"MAM VIP"));
    }

    #[test]
    fn test_qbittorrent_down_marks_only_mam_unavailable() {
        let mut qbit = |_: &str| Err(ApiError("refused".into()));
        let mut api = prowlarr_empty;
        let f = disks();
        let d = TempDir::new("qdown");
        let out = d.0.join("usage.json");
        run(
            &cfg(),
            Sources {
                api: &mut api,
                qbit: Some(&mut qbit),
                fs: f.fs(&TEST_DISKS),
                due: Some(due()),
            },
            &out,
            now(),
        )
        .unwrap();
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert!(!d.0.join("mam-seen.json").exists());
        assert_eq!(data["ok"], true);
        assert_eq!(
            data["mam"],
            json!({"ok": false, "label": {"en": "MAM unsatisfied", "de": "MAM unerfüllt"}})
        );
    }
}
