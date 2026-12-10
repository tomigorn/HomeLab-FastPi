use crate::indexers::{Limit, Limits, Window};
use crate::storage::{Disk, Fs, Stat};
use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

pub const TIB: u64 = 1 << 40;
pub const GIB: u64 = 1 << 30;
pub const H: i64 = 3600;
pub const MAMT: &str = "https://t.myanonamouse.net/tracker.php/PASSKEY123/announce";

pub fn utc(y: i16, m: i8, d: i8, h: i8, mi: i8) -> Timestamp {
    date(y, m, d)
        .at(h, mi, 0, 0)
        .to_zoned(TimeZone::UTC)
        .unwrap()
        .timestamp()
}

pub fn hours(n: i64) -> jiff::SignedDuration {
    jiff::SignedDuration::from_hours(n)
}

pub fn indexers() -> Value {
    json!([
        {"id": 1, "name": "MyAnonamouse", "protocol": "torrent", "enable": true},
        {"id": 2, "name": "Other", "protocol": "torrent", "enable": true},
        {"id": 9, "name": "Old One", "protocol": "torrent", "enable": false},
    ])
}

pub fn limits() -> Limits {
    vec![(
        "Other".into(),
        Limit {
            searches: Some(10),
            downloads: Some(2),
            window: Window::Rolling,
            set: true,
        },
    )]
}

pub fn ev(indexer_id: i64, when: Timestamp, event: &str) -> Value {
    json!({"id": 1, "indexerId": indexer_id, "date": when.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(), "successful": true, "eventType": event,
           "data": {"url": "https://example.com/t.php?apikey=SECRETKEY123", "host": "10.24.25.5", "source": "AudioBookRequest", "query": "Some Book"}})
}

pub fn row<'a>(result: &'a Value, name: &str) -> &'a Value {
    result["indexers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap()
}

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "abr-bar-usage-test-{tag}-{}-{nanos}",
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

pub fn fake_stat(total: u64, free: u64) -> Stat {
    fake_stat_reserved(total, free, 0)
}

pub fn fake_stat_reserved(total: u64, free: u64, reserved: u64) -> Stat {
    let frsize = 4096;
    Stat {
        frsize,
        blocks: total / frsize,
        bavail: free / frsize,
        bfree: free / frsize + reserved / frsize,
    }
}

pub struct Fake(pub HashMap<&'static str, (u64, Stat)>);

pub fn fake(table: &[(&'static str, (u64, Stat))]) -> Fake {
    Fake(table.iter().copied().collect())
}

impl Fake {
    pub fn statvfs(&self, path: &str) -> io::Result<Stat> {
        self.0
            .get(path)
            .map(|e| e.1)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    pub fn device(&self, path: &str) -> io::Result<u64> {
        self.0
            .get(path)
            .map(|e| e.0)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    pub fn fs<'a>(&'a self, disks: &'a [Disk]) -> Fs<'a> {
        Fs {
            disks,
            statvfs: Box::new(|p| self.statvfs(p)),
            device: Box::new(|p| self.device(p)),
        }
    }
}

pub const TEST_DISKS: [Disk; 2] = [
    Disk {
        name: "Library",
        id: "library",
        paths: &["/lib"],
    },
    Disk {
        name: "Downloads",
        id: "downloads",
        paths: &["/qbit", "/sab"],
    },
];

pub fn tor_at(
    h: &str,
    added_days_ago: i64,
    seeded_h: f64,
    state: &str,
    tracker: &str,
    name: Option<&str>,
    now: Timestamp,
) -> Value {
    let added = (now - jiff::SignedDuration::from_hours(24 * added_days_ago)).as_second();
    json!({"hash": h, "name": name.map(String::from).unwrap_or(format!("Book {h}")), "tracker": tracker, "added_on": added, "completion_on": added + 600,
           "seeding_time": (seeded_h * H as f64) as i64, "state": state, "category": ""})
}

pub fn tor(h: &str, added_days_ago: i64, seeded_h: f64) -> Value {
    tor_at(
        h,
        added_days_ago,
        seeded_h,
        "stalledUP",
        MAMT,
        None,
        utc(2026, 10, 28, 12, 0),
    )
}

pub fn tor_with(
    h: &str,
    added_days_ago: i64,
    seeded_h: f64,
    state: &str,
    tracker: &str,
    name: Option<&str>,
) -> Value {
    tor_at(
        h,
        added_days_ago,
        seeded_h,
        state,
        tracker,
        name,
        utc(2026, 10, 28, 12, 0),
    )
}
