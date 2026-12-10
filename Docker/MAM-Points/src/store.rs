use crate::points::{Res, State, estimate, g};
use jiff::Timestamp;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

pub fn load(path: &Path) -> Option<State> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = dir.join(format!(".mam-{}-{nanos}", std::process::id()));
    let result = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644))?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

// Python's json.dumps(s, indent=1, sort_keys=True): the State fields are declared in key order.
pub fn to_json(s: &State) -> String {
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(
        &mut buf,
        serde_json::ser::PrettyFormatter::with_indent(b" "),
    );
    s.serialize(&mut ser).expect("state serializes");
    String::from_utf8(buf).expect("utf-8")
}

pub fn save(path: &Path, s: &State) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    atomic(path, &to_json(s))
}

fn lock_file(state: &Path) -> io::Result<fs::File> {
    let path = state.with_file_name(".lock");
    match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o664)
        .open(&path)
    {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => fs::File::open(&path),
        other => other,
    }
}

// Load, change and save under one flock, so the timer, the CLI and the page never overwrite each other.
pub fn update(
    path: &Path,
    prom: Option<&Path>,
    now: Timestamp,
    change: impl FnOnce(Option<&State>) -> Res<State>,
) -> Res<State> {
    let lock = lock_file(path).map_err(|e| format!("cannot open the lock file: {e}"))?;
    lock.lock().map_err(|e| format!("cannot lock: {e}"))?;
    let new = change(load(path).as_ref())?;
    save(path, &new).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
    if let Some(prom) = prom
        && let Err(e) = write_prom(prom, &new, now)
    {
        eprintln!("mam-points: cannot write {}: {e}", prom.display());
    }
    Ok(new)
}

pub fn write_prom(path: &Path, s: &State, now: Timestamp) -> io::Result<()> {
    if !path.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    let text = [
        "# TYPE mam_points_estimated gauge".to_string(),
        format!("mam_points_estimated {}", estimate(s, now) as i64),
        "# TYPE mam_points_rate_per_hour gauge".to_string(),
        format!("mam_points_rate_per_hour {}", g(s.rate)),
        "# TYPE mam_points_last_update_timestamp_seconds gauge".to_string(),
        format!(
            "mam_points_last_update_timestamp_seconds {}",
            s.updated.as_second()
        ),
        String::new(),
    ]
    .join("\n");
    atomic(path, &text)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::points::tests::{h, st};
    use std::path::PathBuf;

    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir().join(format!(
                "mam-points-test-{tag}-{}-{nanos}",
                std::process::id()
            ));
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn state_roundtrip_and_prom() {
        let d = TempDir::new("roundtrip");
        let p = d.0.join("state.json");
        assert!(load(&p).is_none());
        save(&p, &st()).unwrap();
        assert_eq!(load(&p).unwrap().points, 51655.0);
        let prom = d.0.join("mam_points.prom");
        write_prom(&prom, &st(), h(10.0)).unwrap();
        let txt = std::fs::read_to_string(&prom).unwrap();
        assert!(
            txt.contains("mam_points_estimated 54754")
                && txt.contains("mam_points_rate_per_hour 309.9")
        );
        assert!(txt.contains("mam_points_last_update_timestamp_seconds"));
    }

    const LIVE: &str = "{\n \"epoch\": 7,\n \"last_alert\": null,\n \"points\": 49.0,\n \"rate\": 286.0,\n \"updated\": \"2026-12-09T07:08:25.777928+00:00\"\n}";

    #[test]
    fn python_state_file_read_and_written_unchanged() {
        let s: State = serde_json::from_str(LIVE).unwrap();
        assert_eq!((s.epoch, s.points, s.rate), (7, 49.0, 286.0));
        assert_eq!(to_json(&s), LIVE);
        let whole = State {
            updated: h(1.0),
            ..s
        };
        assert!(to_json(&whole).contains("\"updated\": \"2026-10-26T15:15:00+00:00\""));
    }

    #[test]
    fn update_holds_the_lock_and_saves() {
        let d = TempDir::new("lock");
        let p = d.0.join("state.json");
        let prom = d.0.join("mam_points.prom");
        save(&p, &st()).unwrap();
        let out = update(&p, Some(&prom), h(1.0), |old| {
            let held = std::fs::File::open(d.0.join(".lock")).unwrap().try_lock();
            assert!(held.is_err(), "lock not held during the change");
            crate::points::cmd_set(old, 1000.0, h(1.0), None)
        });
        assert_eq!(out.unwrap().points, 1000.0);
        assert_eq!(load(&p).unwrap().points, 1000.0);
        assert!(
            std::fs::read_to_string(&prom)
                .unwrap()
                .contains("mam_points_estimated 1000")
        );
        std::fs::File::open(d.0.join(".lock"))
            .unwrap()
            .try_lock()
            .unwrap();
    }

    #[test]
    fn update_error_saves_nothing() {
        let d = TempDir::new("err");
        let p = d.0.join("state.json");
        save(&p, &st()).unwrap();
        let out = update(&p, None, h(1.0), |old| {
            crate::points::cmd_set(old, 100000.0, h(1.0), None)
        });
        assert_eq!(out.unwrap_err(), "balance must be between 0 and 99,999");
        assert_eq!(load(&p).unwrap(), st());
    }
}
