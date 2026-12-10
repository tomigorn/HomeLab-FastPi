use crate::format_named;
use serde_json::{Map, Value, json};
use std::io;
use std::os::unix::fs::MetadataExt;

const YELLOW: f64 = 0.70;
const RED: f64 = 0.80;
const YELLOW_PCT: i64 = 70;
const RED_PCT: i64 = 80;

/// Bar texts per disk id: label, sub, hint, each (en, de).
type Texts = [(&'static str, &'static str, &'static str); 3];

fn texts(id: &str) -> Option<Texts> {
    match id {
        "library" => Some([
            ("label", "Library", "Bibliothek"),
            ("sub", "books in Audiobookshelf", "Bücher in Audiobookshelf"),
            (
                "hint",
                "Audiobookshelf library. From {yellow} % plan more space, from {red} % new books may soon not fit. Nothing is deleted automatically.",
                "Audiobookshelf-Bibliothek. Ab {yellow} % mehr Platz einplanen, ab {red} % passen neue Bücher bald nicht mehr. Es wird nichts automatisch gelöscht.",
            ),
        ]),
        "downloads" => Some([
            ("label", "Downloads", "Downloads"),
            (
                "sub",
                "torrents (seeding) + Usenet",
                "Torrents (seeden) + Usenet",
            ),
            (
                "hint",
                "Torrents keep seeding (MyAnonamouse rules), so this only grows. From {red} % make room by hand; nothing is removed automatically.",
                "Torrents seeden weiter (MyAnonamouse-Regeln), daher wächst das nur. Ab {red} % von Hand Platz schaffen; es wird nichts automatisch entfernt.",
            ),
        ]),
        _ => None,
    }
}

/// Python `round(x, 1)`: correctly rounded on the exact binary value, ties to even.
fn round1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disk {
    pub name: &'static str,
    pub id: &'static str,
    pub paths: &'static [&'static str],
}

pub const DISKS: [Disk; 2] = [
    Disk {
        name: "Library",
        id: "library",
        paths: &["/mnt/seagate-black/library/audiobooks"],
    },
    Disk {
        name: "Downloads",
        id: "downloads",
        paths: &[
            "/mnt/seagate-red/qbittorrent/downloads",
            "/mnt/seagate-red/sabnzbd/config/Downloads",
        ],
    },
];

/// The statvfs fields used here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub frsize: u64,
    pub blocks: u64,
    pub bfree: u64,
    pub bavail: u64,
}

pub type StatFn<'a> = Box<dyn Fn(&str) -> io::Result<Stat> + 'a>;
pub type DeviceFn<'a> = Box<dyn Fn(&str) -> io::Result<u64> + 'a>;

pub struct Fs<'a> {
    pub disks: &'a [Disk],
    pub statvfs: StatFn<'a>,
    pub device: DeviceFn<'a>,
}

impl Fs<'static> {
    pub fn real() -> Self {
        Fs {
            disks: &DISKS,
            statvfs: Box::new(|p| {
                let s = rustix::fs::statvfs(p)?;
                Ok(Stat {
                    frsize: s.f_frsize,
                    blocks: s.f_blocks,
                    bfree: s.f_bfree,
                    bavail: s.f_bavail,
                })
            }),
            device: Box::new(|p| Ok(std::fs::metadata(p)?.dev())),
        }
    }
}

pub fn storage(fs: &Fs) -> Vec<Value> {
    let mut groups: Vec<(u64, Vec<&Disk>, Stat)> = Vec::new();
    for d in fs.disks {
        for path in d.paths {
            let (Ok(dev), Ok(st)) = ((fs.device)(path), (fs.statvfs)(path)) else {
                continue;
            };
            let i = match groups.iter().position(|g| g.0 == dev) {
                Some(i) => i,
                None => {
                    groups.push((dev, vec![], st));
                    groups.len() - 1
                }
            };
            if !groups[i].1.contains(&d) {
                groups[i].1.push(d);
            }
        }
    }
    let mut out = Vec::new();
    for (_, disks, st) in groups {
        let (frsize, blocks, bfree, bavail) = (
            i128::from(st.frsize),
            i128::from(st.blocks),
            i128::from(st.bfree),
            i128::from(st.bavail),
        );
        let (total, free, used) = (blocks * frsize, bavail * frsize, (blocks - bfree) * frsize);
        let (ratio, pct) = if used + free != 0 {
            let r = used as f64 / (used + free) as f64;
            (r, json!(round1(100.0 * r)))
        } else {
            (0.0, json!(0))
        };
        let level = if ratio >= RED {
            "full"
        } else if ratio >= YELLOW {
            "yellow"
        } else {
            "ok"
        };
        let join = |sep: &str, f: &dyn Fn(&Disk) -> &str| {
            disks.iter().map(|d| f(d)).collect::<Vec<_>>().join(sep)
        };
        let mut row = json!({"name": join(" + ", &|d| d.name), "id": join("+", &|d| d.id),
                             "total": total as i64, "used": used as i64, "free": free as i64, "pct": pct,
                             "level": level, "yellow": YELLOW_PCT, "red": RED_PCT});
        let all: Option<Vec<Texts>> = disks.iter().map(|d| texts(d.id)).collect();
        if let (Some(all), Some(row)) = (all, row.as_object_mut()) {
            let (y, r) = (YELLOW_PCT.to_string(), RED_PCT.to_string());
            for (k, (key, sep)) in [("label", " + "), ("sub", " · "), ("hint", " ")]
                .into_iter()
                .enumerate()
            {
                let fill = |t: &str| format_named(t, &[("yellow", &y), ("red", &r)]);
                let en = all
                    .iter()
                    .map(|t| fill(t[k].1))
                    .collect::<Vec<_>>()
                    .join(sep);
                let de = all
                    .iter()
                    .map(|t| fill(t[k].2))
                    .collect::<Vec<_>>()
                    .join(sep);
                let mut m = Map::new();
                m.insert("en".into(), en.into());
                m.insert("de".into(), de.into());
                row.insert(key.into(), Value::Object(m));
            }
        }
        out.push(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use serde_json::json;

    fn three(lib: (u64, Stat), qbit: (u64, Stat), sab: (u64, Stat)) -> Fake {
        fake(&[("/lib", lib), ("/qbit", qbit), ("/sab", sab)])
    }

    #[test]
    fn test_each_filesystem_once_with_used_total_percent() {
        let f = three(
            (1, fake_stat(2 * TIB, TIB * 3 / 2)),
            (2, fake_stat(2 * TIB, TIB / 2)),
            (2, fake_stat(2 * TIB, TIB / 2)),
        );
        let out = storage(&f.fs(&TEST_DISKS));
        let [lib, dl] = &out[..] else {
            panic!("{out:?}")
        };
        assert_eq!(
            (
                &lib["name"],
                &lib["id"],
                &lib["total"],
                &lib["used"],
                &lib["free"],
                &lib["pct"],
                &lib["level"]
            ),
            (
                &json!("Library"),
                &json!("library"),
                &json!(2 * TIB),
                &json!(TIB / 2),
                &json!(TIB * 3 / 2),
                &json!(25.0),
                &json!("ok")
            )
        );
        assert_eq!(
            (
                &dl["name"],
                &dl["id"],
                &dl["pct"],
                &dl["level"],
                &dl["yellow"],
                &dl["red"]
            ),
            (
                &json!("Downloads"),
                &json!("downloads"),
                &json!(75.0),
                &json!("yellow"),
                &json!(70),
                &json!(80)
            )
        );
        assert!(lib.get("paths").is_none());
    }

    #[test]
    fn test_shared_filesystem_is_one_chip_naming_both() {
        let f = three(
            (1, fake_stat(2 * TIB, TIB)),
            (1, fake_stat(2 * TIB, TIB)),
            (1, fake_stat(2 * TIB, TIB)),
        );
        let out = storage(&f.fs(&TEST_DISKS));
        let got: Vec<(&Value, &Value)> = out.iter().map(|d| (&d["name"], &d["id"])).collect();
        assert_eq!(
            got,
            [(&json!("Library + Downloads"), &json!("library+downloads"))]
        );
    }

    #[test]
    fn test_levels_green_below_70_yellow_to_80_red_from_80() {
        for (ratio, level) in [
            (0.699, "ok"),
            (0.70, "yellow"),
            (0.799, "yellow"),
            (0.80, "full"),
            (0.97, "full"),
        ] {
            let total: u64 = 1000 * 4096;
            let free = (total as f64 * (1.0 - ratio) / 4096.0).round_ties_even() as u64 * 4096;
            let f = fake(&[("/lib", (1, fake_stat(total, free)))]);
            assert_eq!(
                storage(&f.fs(&TEST_DISKS[..1]))[0]["level"],
                level,
                "{ratio}"
            );
        }
    }

    #[test]
    fn test_like_df_reserved_blocks_are_neither_used_nor_free() {
        let f = fake(&[(
            "/lib",
            (1, fake_stat_reserved(2000 * GIB, 1400 * GIB, 100 * GIB)),
        )]);
        let lib = &storage(&f.fs(&TEST_DISKS[..1]))[0];
        assert_eq!(
            (&lib["total"], &lib["used"], &lib["free"], &lib["pct"]),
            (
                &json!(2000 * GIB),
                &json!(500 * GIB),
                &json!(1400 * GIB),
                &json!(26.3)
            )
        );
    }

    #[test]
    fn test_bar_texts_in_english_and_german() {
        let f = three(
            (1, fake_stat(2 * TIB, TIB)),
            (2, fake_stat(2 * TIB, TIB)),
            (2, fake_stat(2 * TIB, TIB)),
        );
        let out = storage(&f.fs(&TEST_DISKS));
        let [lib, dl] = &out[..] else {
            panic!("{out:?}")
        };
        assert_eq!(lib["label"], json!({"en": "Library", "de": "Bibliothek"}));
        assert_eq!(
            lib["sub"],
            json!({"en": "books in Audiobookshelf", "de": "Bücher in Audiobookshelf"})
        );
        assert_eq!(
            lib["hint"]["en"],
            "Audiobookshelf library. From 70 % plan more space, from 80 % new books may soon not fit. Nothing is deleted automatically."
        );
        assert_eq!(
            lib["hint"]["de"],
            "Audiobookshelf-Bibliothek. Ab 70 % mehr Platz einplanen, ab 80 % passen neue Bücher bald nicht mehr. Es wird nichts automatisch gelöscht."
        );
        assert_eq!(
            dl["hint"]["en"],
            "Torrents keep seeding (MyAnonamouse rules), so this only grows. From 80 % make room by hand; nothing is removed automatically."
        );
        assert!(
            dl["hint"]["de"]
                .as_str()
                .unwrap()
                .starts_with("Torrents seeden weiter (MyAnonamouse-Regeln)")
        );
    }

    #[test]
    fn test_shared_filesystem_joins_the_texts() {
        let f = three(
            (1, fake_stat(2 * TIB, TIB)),
            (1, fake_stat(2 * TIB, TIB)),
            (1, fake_stat(2 * TIB, TIB)),
        );
        let d = &storage(&f.fs(&TEST_DISKS))[0];
        assert_eq!(
            d["label"],
            json!({"en": "Library + Downloads", "de": "Bibliothek + Downloads"})
        );
        let en = d["hint"]["en"].as_str().unwrap();
        assert!(
            en.starts_with("Audiobookshelf library.") && en.contains(" Torrents keep seeding"),
            "{en}"
        );
    }

    #[test]
    fn test_unreadable_path_is_skipped() {
        let f = fake(&[("/lib", (1, fake_stat(2 * TIB, TIB)))]);
        let names: Vec<Value> = storage(&f.fs(&TEST_DISKS))
            .iter()
            .map(|d| d["name"].clone())
            .collect();
        assert_eq!(names, [json!("Library")]);
    }

    #[test]
    fn test_default_disks_are_library_and_downloads() {
        let got: Vec<(&str, &[&str])> = DISKS.iter().map(|d| (d.id, d.paths)).collect();
        assert_eq!(
            got,
            [
                ("library", &["/mnt/seagate-black/library/audiobooks"][..]),
                (
                    "downloads",
                    &[
                        "/mnt/seagate-red/qbittorrent/downloads",
                        "/mnt/seagate-red/sabnzbd/config/Downloads"
                    ][..]
                ),
            ]
        );
    }
}
