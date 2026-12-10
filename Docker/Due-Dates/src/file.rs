use crate::points::{Res, State};
use jiff::Timestamp;
use jiff::civil::Date;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use toml_edit::{Datetime, DocumentMut, Item, Table, Value};

pub const KINDS: [&str; 7] = [
    "subscription",
    "domain",
    "ddns",
    "token",
    "warranty",
    "reminder",
    "info",
];
pub const OPTIONAL: [&str; 6] = ["url", "notes", "howto", "registrar", "renew", "dns"];

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub date: Option<Date>,
    pub confirmed: Option<Date>,
    pub lifetime: bool,
    pub source: String,
    pub category: Option<String>,
    pub lead: Option<Vec<i64>>,
    pub alert: Option<String>,
    pub show: Vec<String>,
    pub extra: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fetched {
    pub tls: Vec<(String, String)>,
    pub rdap: Vec<(String, String, String)>,
    pub authentik: Vec<(String, String)>,
}

pub struct Source {
    doc: DocumentMut,
    pub due: Vec<Entry>,
    pub mam: Option<State>,
    pub fetched: Fetched,
}

const SOURCES: [&str; 2] = ["manual", "rdap"];
const ALERTS: [&str; 2] = ["telegram", "none"];
const BARS: [&str; 2] = ["seerr", "books"];

fn text_of(t: &Table, k: &str, name: &str) -> Res<Option<String>> {
    match t.get(k) {
        None => Ok(None),
        Some(i) => i
            .as_str()
            .map(|s| Some(s.to_string()))
            .ok_or_else(|| format!("entry '{name}': {k} must be text")),
    }
}

fn date_of(t: &Table, k: &str, name: &str) -> Res<Option<Date>> {
    match t.get(k) {
        None => Ok(None),
        Some(i) => match i.as_datetime() {
            Some(Datetime {
                date: Some(d),
                time: None,
                offset: None,
            }) => Date::new(d.year as i16, d.month as i8, d.day as i8)
                .map(Some)
                .map_err(|e| format!("entry '{name}': {k}: {e}")),
            _ => Err(format!(
                "entry '{name}': {k} must be a TOML date (YYYY-MM-DD, no quotes)"
            )),
        },
    }
}

fn one_of(t: &Table, k: &str, name: &str, allowed: &[&str], default: &str) -> Res<String> {
    let v = text_of(t, k, name)?.unwrap_or_else(|| default.to_string());
    if allowed.contains(&v.as_str()) {
        Ok(v)
    } else {
        Err(format!(
            "entry '{name}': {k} must be one of {}",
            allowed.join(", ")
        ))
    }
}

fn entry(t: &Table, seen: &mut Vec<String>) -> Res<Entry> {
    let id = t.get("id").and_then(Item::as_str).filter(|s| !s.is_empty());
    let title = t.get("title").and_then(Item::as_str);
    let (Some(id), Some(title)) = (id, title) else {
        return Err(format!(
            "entry '{}': needs id and title",
            id.unwrap_or("None")
        ));
    };
    let name = id;
    if seen.iter().any(|s| s == id) {
        return Err(format!("entry '{name}': duplicate id"));
    }
    seen.push(id.to_string());
    let kind = text_of(t, "kind", name)
        .ok()
        .flatten()
        .filter(|k| KINDS.contains(&k.as_str()));
    let Some(kind) = kind else {
        return Err(format!(
            "entry '{name}': kind must be one of {}",
            KINDS.join(", ")
        ));
    };
    let source = one_of(t, "source", name, &SOURCES, "manual")?;
    let alert = text_of(t, "alert", name)?;
    if let Some(a) = &alert
        && !ALERTS.contains(&a.as_str())
    {
        return Err(format!(
            "entry '{name}': alert must be one of {}",
            ALERTS.join(", ")
        ));
    }
    let show = match t.get("show") {
        None => vec![],
        Some(i) => {
            let arr = i
                .as_array()
                .ok_or_else(|| format!("entry '{name}': show takes {}", BARS.join(", ")))?;
            arr.iter()
                .map(|v| v.as_str().filter(|b| BARS.contains(b)).map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| format!("entry '{name}': show takes {}", BARS.join(", ")))?
        }
    };
    let lead = match t.get("lead") {
        None => None,
        Some(i) => Some(
            i.as_array()
                .and_then(|a| {
                    a.iter()
                        .map(|v| v.as_integer().filter(|n| *n >= 0))
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or_else(|| format!("entry '{name}': lead must be a list of whole days"))?,
        ),
    };
    let date = date_of(t, "date", name)?;
    let confirmed = date_of(t, "confirmed", name)?;
    let lifetime = t.get("lifetime").and_then(Item::as_bool) == Some(true);
    let has_date =
        date.is_some() || (kind == "ddns" && confirmed.is_some()) || lifetime || source == "rdap";
    if !has_date {
        return Err(format!(
            "entry '{name}': needs date, lifetime = true, confirmed (ddns) or source = \"rdap\" (domain)"
        ));
    }
    let category = text_of(t, "category", name)?;
    let mut extra = vec![];
    for k in OPTIONAL {
        if let Some(v) = text_of(t, k, name)? {
            extra.push((k, v));
        }
    }
    Ok(Entry {
        id: id.into(),
        title: title.into(),
        kind,
        date,
        confirmed,
        lifetime,
        source,
        category,
        lead,
        alert,
        show,
        extra,
    })
}

fn mam_of(t: &Table) -> Res<State> {
    let bad = |k: &str| format!("[mam]: {k} missing or of the wrong type");
    let num = |k: &str| {
        t.get(k)
            .and_then(|i| i.as_float().or_else(|| i.as_integer().map(|n| n as f64)))
            .ok_or_else(|| bad(k))
    };
    let updated = t
        .get("updated")
        .and_then(Item::as_datetime)
        .and_then(|d| d.to_string().parse::<Timestamp>().ok())
        .ok_or_else(|| bad("updated"))?;
    let last_alert = match t.get("last_alert") {
        None => None,
        Some(i) => Some(i.as_str().ok_or_else(|| bad("last_alert"))?.to_string()),
    };
    Ok(State {
        epoch: t
            .get("epoch")
            .and_then(Item::as_integer)
            .filter(|n| *n >= 0)
            .ok_or_else(|| bad("epoch"))? as u64,
        last_alert,
        points: num("points")?,
        rate: num("rate")?,
        updated,
    })
}

fn strings(t: &Table, k: &str) -> Res<Vec<(String, String)>> {
    let Some(sub) = t.get(k) else {
        return Ok(vec![]);
    };
    let sub = sub
        .as_table_like()
        .ok_or_else(|| format!("[fetched.{k}] must be a table"))?;
    sub.iter()
        .map(|(key, v)| {
            v.as_str()
                .map(|s| (key.to_string(), s.to_string()))
                .ok_or_else(|| format!("[fetched.{k}] {key}: must be text"))
        })
        .collect()
}

fn fetched_of(t: &Table) -> Res<Fetched> {
    let mut rdap = vec![];
    if let Some(sub) = t.get("rdap") {
        let sub = sub
            .as_table_like()
            .ok_or("[fetched.rdap] must be a table")?;
        for (key, v) in sub.iter() {
            let v = v
                .as_table_like()
                .ok_or_else(|| format!("[fetched.rdap] {key}: must be a table"))?;
            let get = |f: &str| {
                v.get(f)
                    .and_then(Item::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| format!("[fetched.rdap] {key}: needs {f}"))
            };
            rdap.push((key.to_string(), get("date")?, get("source")?));
        }
    }
    Ok(Fetched {
        tls: strings(t, "tls")?,
        rdap,
        authentik: strings(t, "authentik")?,
    })
}

pub fn parse(text: &str) -> Res<Source> {
    let doc: DocumentMut = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
    let mut due = vec![];
    match doc.get("due") {
        None => {}
        Some(Item::ArrayOfTables(a)) => {
            let mut seen = vec![];
            for t in a.iter() {
                due.push(entry(t, &mut seen)?);
            }
        }
        Some(_) => return Err("[[due]] must be a list".into()),
    }
    let mam = match doc.get("mam") {
        None => None,
        Some(i) => Some(mam_of(i.as_table().ok_or("[mam] must be a table")?)?),
    };
    let fetched = match doc.get("fetched") {
        None => Fetched::default(),
        Some(i) => fetched_of(i.as_table().ok_or("[fetched] must be a table")?)?,
    };
    Ok(Source {
        doc,
        due,
        mam,
        fetched,
    })
}

fn toml_date(d: Date) -> Datetime {
    Datetime {
        date: Some(toml_edit::Date {
            year: d.year() as u16,
            month: d.month() as u8,
            day: d.day() as u8,
        }),
        time: None,
        offset: None,
    }
}

fn put(t: &mut Table, k: &str, v: Value) {
    match t.get_mut(k).and_then(Item::as_value_mut) {
        Some(old) => {
            let decor = old.decor().clone();
            *old = v;
            *old.decor_mut() = decor;
        }
        None => {
            t.insert(k, Item::Value(v));
        }
    }
}

fn section<'a>(doc: &'a mut DocumentMut, k: &str) -> &'a mut Table {
    if !doc.get(k).is_some_and(Item::is_table) {
        doc.insert(k, Item::Table(Table::new()));
    }
    doc[k].as_table_mut().expect("table")
}

impl Source {
    pub fn set_fetched(&mut self, f: Fetched) {
        if f == self.fetched && self.doc.contains_key("fetched") {
            return;
        }
        let t = section(&mut self.doc, "fetched");
        t.clear();
        t.set_implicit(true);
        let mut tls = Table::new();
        for (k, v) in &f.tls {
            tls.insert(k, toml_edit::value(v.as_str()));
        }
        let mut rdap = Table::new();
        for (k, d, s) in &f.rdap {
            let mut it = toml_edit::InlineTable::new();
            it.insert("date", d.as_str().into());
            it.insert("source", s.as_str().into());
            rdap.insert(k, toml_edit::value(it));
        }
        let mut ak = Table::new();
        for (k, v) in &f.authentik {
            ak.insert(k, toml_edit::value(v.as_str()));
        }
        t.insert("tls", Item::Table(tls));
        t.insert("rdap", Item::Table(rdap));
        t.insert("authentik", Item::Table(ak));
        self.fetched = f;
    }

    pub fn set_mam(&mut self, s: &State) {
        let t = section(&mut self.doc, "mam");
        put(t, "points", s.points.into());
        put(t, "rate", s.rate.into());
        put(t, "epoch", (s.epoch as i64).into());
        let when: Datetime = s
            .updated
            .to_string()
            .parse()
            .expect("timestamp is a TOML datetime");
        put(t, "updated", when.into());
        match &s.last_alert {
            Some(a) => put(t, "last_alert", a.as_str().into()),
            None => {
                t.remove("last_alert");
            }
        }
        self.mam = Some(s.clone());
    }

    pub fn set_date(&mut self, id: &str, field: &str, d: Date) -> Res<()> {
        let pos = self
            .due
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| format!("no item with id '{id}'"))?;
        let t = self.doc["due"]
            .as_array_of_tables_mut()
            .and_then(|a| a.get_mut(pos))
            .ok_or("item vanished")?;
        put(t, field, toml_date(d).into());
        match field {
            "date" => self.due[pos].date = Some(d),
            "confirmed" => self.due[pos].confirmed = Some(d),
            _ => return Err(format!("{field} is not a date field")),
        }
        Ok(())
    }

    pub fn editable(&self, id: &str) -> Option<&'static str> {
        let e = self.due.iter().find(|e| e.id == id)?;
        match e.kind.as_str() {
            _ if e.lifetime => None,
            "ddns" => Some("confirmed"),
            "subscription" | "token" | "reminder" => Some("date"),
            _ => None,
        }
    }

    fn entry(&self, id: &str) -> Res<&Entry> {
        self.due
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("no item with id '{id}'"))
    }

    pub fn set_from_text(&mut self, id: &str, text: &str) -> Res<()> {
        let e = self.entry(id)?;
        let Some(field) = self.editable(id) else {
            return Err(if e.lifetime {
                format!("{}: lifetime, no date to set", e.title)
            } else {
                format!("{}: {} dates are not set here", e.title, e.kind)
            });
        };
        let t = text.trim();
        let shape = t.len() == 10
            && t.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
        if !shape {
            return Err(format!("not a date: '{t}' (YYYY-MM-DD)"));
        }
        let d: Date = t.parse().map_err(|_| format!("no such day: {t}"))?;
        self.set_date(id, field, d)
    }

    pub fn confirm(&mut self, id: &str, today: Date) -> Res<()> {
        let e = self.entry(id)?;
        if e.kind != "ddns" {
            return Err(format!("{}: only No-IP hostnames are confirmed", e.title));
        }
        self.set_date(id, "confirmed", today)
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.doc)
    }
}

pub fn atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = dir.join(format!(
        ".tmp-{}-{nanos}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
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

fn lock_file(source: &Path) -> io::Result<fs::File> {
    let path = source.with_file_name(".lock");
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

pub fn view_path(source: &Path) -> std::path::PathBuf {
    source.with_file_name("due-dates.json")
}

// Read, change and write under one flock, so the page, the CLI and the timers never overwrite each other; the JSON view follows every write.
pub fn update(
    path: &Path,
    now: Timestamp,
    change: impl FnOnce(&mut Source) -> Res<()>,
) -> Res<Source> {
    let lock = lock_file(path).map_err(|e| format!("cannot open the lock file: {e}"))?;
    lock.lock().map_err(|e| format!("cannot lock: {e}"))?;
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut src = parse(&old).map_err(|e| format!("{}: {e}", path.display()))?;
    change(&mut src)?;
    let new = src.to_string();
    let src = parse(&new).map_err(|e| format!("change refused, it would break the file: {e}"))?;
    if new != old {
        atomic(path, &new).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
    }
    atomic(&view_path(path), &crate::build::view_json(&src, now))
        .map_err(|e| format!("cannot write the view: {e}"))?;
    Ok(src)
}

pub fn read(path: &Path) -> Res<Source> {
    parse(&std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::points::tests::{st, t0};
    use jiff::civil::date;
    use std::path::PathBuf;

    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir().join(format!(
                "due-dates-test-{tag}-{}-{nanos}",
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

    pub const SOURCE: &str = r#"
[[due]]
id = "tm"
title = "Treasure Maps"
kind = "subscription"
category = "indexer"
date = 2031-11-17
show = ["seerr"]

[[due]]
id = "geek"
title = "NZBgeek"
kind = "subscription"
category = "indexer"
lifetime = true
show = ["seerr"]

[[due]]
id = "dom"
title = "holy-grail.ch"
kind = "domain"
source = "rdap"
registrar = "GoDaddy"
renew = "yearly at godaddy.com"
dns = "Cloudflare"

[[due]]
id = "noip"
title = "x.ddns.net"
kind = "ddns"
confirmed = 2026-11-10

[[due]]
id = "bak"
title = "Backup decision"
kind = "reminder"
date = 2026-12-22
lead = [7, 0]

[[due]]
id = "film"
title = "Film leaves the bin"
kind = "info"
date = 2026-11-29
"#;

    #[test]
    fn the_example_file_is_valid() {
        let s = parse(include_str!("../due-dates.example.toml")).unwrap();
        let ids: Vec<&str> = s.due.iter().map(|e| e.id.as_str()).collect();
        for k in KINDS {
            assert!(s.due.iter().any(|e| e.kind == k), "example lacks kind {k}");
        }
        assert!(ids.len() >= 7);
        assert!(s.mam.is_some());
    }

    #[test]
    fn rejects_bad_entries() {
        let bad = [
            "x = [",
            "[[due]]\ntitle = \"no id\"\nkind = \"subscription\"\ndate = 2027-01-01\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"spaceship\"\ndate = 2027-01-01\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = \"2027-01-01\"\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\n[[due]]\nid = \"a\"\ntitle = \"B\"\nkind = \"subscription\"\ndate = 2027-01-01\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\nlead = [7, \"x\"]\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\nshow = [\"tv\"]\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\nsource = \"magic\"\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\nalert = \"mail\"\n",
            "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01\nlead = [-1]\n",
            "[mam]\npoints = \"x\"\n",
        ];
        for text in bad {
            assert!(parse(text).is_err(), "accepted: {text}");
        }
    }

    #[test]
    fn domain_with_rdap_source_may_go_without_a_date() {
        let s =
            parse("[[due]]\nid = \"d\"\ntitle = \"d.ch\"\nkind = \"domain\"\nsource = \"rdap\"\n")
                .unwrap();
        assert_eq!(s.due[0].id, "d");
        assert!(s.mam.is_none());
        assert_eq!(s.fetched, Fetched::default());
    }

    #[test]
    fn entry_fields() {
        let s = parse(SOURCE).unwrap();
        let noip = &s.due[3];
        assert_eq!(
            (noip.kind.as_str(), noip.confirmed, noip.date),
            ("ddns", Some(date(2026, 11, 10)), None)
        );
        assert!(s.due[1].lifetime);
        assert_eq!(s.due[4].lead, Some(vec![7, 0]));
        assert_eq!(
            s.due[2].extra,
            vec![
                ("registrar", "GoDaddy".into()),
                ("renew", "yearly at godaddy.com".into()),
                ("dns", "Cloudflare".into())
            ]
        );
        assert_eq!(s.due[0].category.as_deref(), Some("indexer"));
        assert_eq!(s.due[0].source, "manual");
    }

    fn fetched() -> Fetched {
        Fetched {
            tls: vec![("a.example.ch".into(), "2027-01-15".into())],
            rdap: vec![(
                "holy-grail.ch".into(),
                "2027-02-17".into(),
                "anniversary".into(),
            )],
            authentik: vec![("avatar-picker-api".into(), "2027-10-31".into())],
        }
    }

    #[test]
    fn mam_and_fetched_round_trip_and_comments_stay() {
        let text = format!("# head comment\n{SOURCE}# tail comment\n");
        let mut s = parse(&text).unwrap();
        s.set_mam(&st());
        s.set_fetched(fetched());
        let out = s.to_string();
        assert!(
            out.starts_with(&format!("# head comment\n{SOURCE}"))
                && out.contains("# tail comment\n"),
            "{out}"
        );
        let back = parse(&out).unwrap();
        assert_eq!(back.mam, Some(st()));
        assert_eq!(back.fetched, fetched());
        assert_eq!(back.due, s.due);
    }

    #[test]
    fn mam_keeps_microseconds_and_last_alert() {
        let mut m = st();
        m.updated = "2026-12-09T07:08:25.777928Z".parse().unwrap();
        m.last_alert = Some("2026-12-09".into());
        let mut s = parse("").unwrap();
        s.set_mam(&m);
        assert_eq!(parse(&s.to_string()).unwrap().mam, Some(m));
    }

    #[test]
    fn set_date_changes_only_that_value() {
        let text = "[[due]]\nid = \"a\"\ntitle = \"A\"\nkind = \"subscription\"\ndate = 2027-01-01 # renewed\nnotes = \"x\"\n";
        let mut s = parse(text).unwrap();
        s.set_date("a", "date", date(2028, 2, 3)).unwrap();
        assert_eq!(s.to_string(), text.replace("2027-01-01", "2028-02-03"));
        assert!(s.set_date("nope", "date", date(2028, 2, 3)).is_err());
        assert_eq!(s.due[0].date, Some(date(2028, 2, 3)));
    }

    fn write_source(d: &TempDir, text: &str) -> PathBuf {
        let p = d.0.join("due-dates.toml");
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn update_writes_the_file_and_the_view() {
        let d = TempDir::new("update");
        let p = write_source(&d, SOURCE);
        update(&p, t0(), |s| s.set_date("bak", "date", date(2027, 1, 2))).unwrap();
        assert!(
            std::fs::read_to_string(&p)
                .unwrap()
                .contains("date = 2027-01-02")
        );
        let view = std::fs::read_to_string(d.0.join("due-dates.json")).unwrap();
        assert!(view.contains("\"date\": \"2027-01-02\""));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(d.0.join("due-dates.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }

    #[test]
    fn update_holds_the_lock_and_an_error_saves_nothing() {
        let d = TempDir::new("lockerr");
        let p = write_source(&d, SOURCE);
        let out = update(&p, t0(), |_| {
            assert!(
                std::fs::File::open(d.0.join(".lock"))
                    .unwrap()
                    .try_lock()
                    .is_err(),
                "lock not held"
            );
            Err("nope".into())
        });
        assert_eq!(out.err().as_deref(), Some("nope"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), SOURCE);
        assert!(!d.0.join("due-dates.json").exists());
    }

    #[test]
    fn broken_source_is_not_overwritten() {
        let d = TempDir::new("broken");
        let p = write_source(&d, "broken = [");
        assert!(update(&p, t0(), |_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "broken = [");
    }

    #[test]
    fn hundred_parallel_writes_lose_nothing_and_readers_see_whole_files() {
        let d = TempDir::new("parallel");
        let p = write_source(&d, SOURCE);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (p, stop) = (p.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut reads = 0;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    read(&p).expect("reader saw a broken file");
                    reads += 1;
                }
                reads
            })
        };
        let writers: Vec<_> = (0..100)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || {
                    update(&p, t0(), |s| {
                        let mut f = s.fetched.clone();
                        f.authentik.push((format!("t{i}"), "2027-01-01".into()));
                        s.set_fetched(f);
                        Ok(())
                    })
                    .unwrap();
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
        let s = read(&p).unwrap();
        assert_eq!(s.fetched.authentik.len(), 100);
        assert_eq!(s.due.len(), 6);
    }

    fn kinds_source() -> String {
        format!(
            "{SOURCE}\n[[due]]\nid = \"tok\"\ntitle = \"Token\"\nkind = \"token\"\ndate = 2027-01-01\n\n[[due]]\nid = \"w\"\ntitle = \"Warranty\"\nkind = \"warranty\"\ndate = 2028-01-01\n"
        )
    }

    #[test]
    fn editable_field_follows_the_kind() {
        let s = parse(&kinds_source()).unwrap();
        let got: Vec<(&str, Option<&str>)> =
            ["tm", "geek", "dom", "noip", "bak", "film", "tok", "w"]
                .iter()
                .map(|id| (*id, s.editable(id)))
                .collect();
        assert_eq!(
            got,
            vec![
                ("tm", Some("date")),
                ("geek", None),
                ("dom", None),
                ("noip", Some("confirmed")),
                ("bak", Some("date")),
                ("film", None),
                ("tok", Some("date")),
                ("w", None)
            ]
        );
    }

    #[test]
    fn a_valid_date_saves() {
        let mut s = parse(&kinds_source()).unwrap();
        s.set_from_text("tm", " 2032-01-31 ").unwrap();
        s.set_from_text("noip", "2026-12-01").unwrap();
        s.set_from_text("tok", "2028-02-29").unwrap();
        let back = parse(&s.to_string()).unwrap();
        assert_eq!(back.due[0].date, Some(date(2032, 1, 31)));
        assert_eq!(back.due[3].confirmed, Some(date(2026, 12, 1)));
        assert_eq!(back.due[6].date, Some(date(2028, 2, 29)));
    }

    #[test]
    fn bad_dates_and_read_only_kinds_are_refused_and_change_nothing() {
        let text = kinds_source();
        let mut s = parse(&text).unwrap();
        let cases = [
            ("tm", "abc", "not a date: 'abc' (YYYY-MM-DD)"),
            ("tm", "", "not a date: '' (YYYY-MM-DD)"),
            ("tm", "2027-1-5", "not a date: '2027-1-5' (YYYY-MM-DD)"),
            ("tm", "2027-02-30", "no such day: 2027-02-30"),
            ("tm", "2027-13-01", "no such day: 2027-13-01"),
            (
                "dom",
                "2027-01-01",
                "holy-grail.ch: domain dates are not set here",
            ),
            (
                "w",
                "2027-01-01",
                "Warranty: warranty dates are not set here",
            ),
            (
                "film",
                "2027-01-01",
                "Film leaves the bin: info dates are not set here",
            ),
            ("geek", "2027-01-01", "NZBgeek: lifetime, no date to set"),
            ("nope", "2027-01-01", "no item with id 'nope'"),
        ];
        for (id, input, want) in cases {
            assert_eq!(
                s.set_from_text(id, input).unwrap_err(),
                want,
                "{id} {input}"
            );
        }
        assert_eq!(s.to_string(), text);
    }

    #[test]
    fn confirm_sets_today_on_ddns_only() {
        let mut s = parse(&kinds_source()).unwrap();
        s.confirm("noip", date(2026, 12, 10)).unwrap();
        assert_eq!(
            parse(&s.to_string()).unwrap().due[3].confirmed,
            Some(date(2026, 12, 10))
        );
        assert_eq!(
            s.confirm("tm", date(2026, 12, 10)).unwrap_err(),
            "Treasure Maps: only No-IP hostnames are confirmed"
        );
        assert_eq!(
            s.confirm("nope", date(2026, 12, 10)).unwrap_err(),
            "no item with id 'nope'"
        );
    }
}
