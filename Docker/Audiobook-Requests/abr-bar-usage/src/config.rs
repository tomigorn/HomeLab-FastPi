use crate::Res;
use crate::indexers::{Limit, Limits, Window};
use crate::mam::MamCfg;
use crate::subs::{Sub, subscriptions};
use crate::time::local_date;
use jiff::Timestamp;
use serde_json::Value as Json;
use std::path::Path;
use toml_edit::{DocumentMut, Item, TableLike, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub indexers: Limits,
    pub subscriptions: Vec<Sub>,
    pub mam: Option<MamCfg>,
}

fn truthy(item: &Item) -> bool {
    match item {
        Item::None => false,
        Item::Value(v) => match v {
            Value::String(s) => !s.value().is_empty(),
            Value::Integer(i) => *i.value() != 0,
            Value::Float(f) => *f.value() != 0.0,
            Value::Boolean(b) => *b.value(),
            Value::Datetime(_) => true,
            Value::Array(a) => !a.is_empty(),
            Value::InlineTable(t) => !t.is_empty(),
        },
        Item::Table(t) => !t.is_empty(),
        Item::ArrayOfTables(a) => !a.is_empty(),
    }
}

fn json(item: &Item) -> Res<Json> {
    Ok(match item {
        Item::None => Json::Null,
        Item::Value(v) => value_json(v)?,
        Item::Table(t) => table_json(t)?,
        Item::ArrayOfTables(a) => Json::Array(a.iter().map(|t| table_json(t)).collect::<Res<_>>()?),
    })
}

fn value_json(v: &Value) -> Res<Json> {
    Ok(match v {
        Value::String(s) => s.value().as_str().into(),
        Value::Integer(i) => (*i.value()).into(),
        Value::Float(f) => (*f.value()).into(),
        Value::Boolean(b) => (*b.value()).into(),
        Value::Datetime(d) => {
            return Err(format!(
                "{}: a date cannot be written to usage.json",
                d.value()
            ));
        }
        Value::Array(a) => Json::Array(a.iter().map(value_json).collect::<Res<_>>()?),
        Value::InlineTable(t) => table_json(t)?,
    })
}

fn table_json(t: &dyn TableLike) -> Res<Json> {
    let mut m = serde_json::Map::new();
    for (k, v) in t.iter() {
        m.insert(k.into(), json(v)?);
    }
    Ok(Json::Object(m))
}

fn whole(item: &Item) -> Option<i64> {
    item.as_integer().filter(|i| *i >= 0)
}

fn indexer(name: &str, c: &Item) -> Res<Limit> {
    let c = c
        .as_table_like()
        .ok_or_else(|| format!("indexer {name:?}: must be a table"))?;
    let window = match c.get("window") {
        None => Window::Rolling,
        Some(w) => match w.as_str() {
            Some("rolling") => Window::Rolling,
            Some("day") => Window::Day,
            _ => {
                return Err(format!(
                    "indexer {name:?}: window must be one of ['day', 'rolling']"
                ));
            }
        },
    };
    let mut limit = Limit {
        searches: None,
        downloads: None,
        window,
        set: !c.is_empty(),
    };
    for (k, slot) in [
        ("searches", &mut limit.searches),
        ("downloads", &mut limit.downloads),
    ] {
        if let Some(v) = c.get(k) {
            *slot = Some(
                whole(v).ok_or_else(|| format!("indexer {name:?}: {k} must be a whole number"))?,
            );
        }
    }
    Ok(limit)
}

fn sub(s: &dyn TableLike) -> Res<Sub> {
    let name = json(s.get("name").ok_or("subscription without a name")?)?;
    let kind = s.get("kind").map(json).transpose()?.unwrap_or(Json::Null);
    let lifetime = s.get("lifetime").is_some_and(truthy);
    let expires = match s.get("expires").and_then(Item::as_datetime) {
        Some(d) if !lifetime && d.time.is_some() => {
            return Err(format!("subscription {name}: expires must be a date"));
        }
        Some(d) => d
            .date
            .filter(|_| d.time.is_none())
            .and_then(|d| jiff::civil::Date::new(d.year as i16, d.month as i8, d.day as i8).ok()),
        None => None,
    };
    Ok(Sub {
        name,
        kind,
        lifetime,
        expires,
    })
}

fn mam(item: Option<&Item>) -> Res<Option<MamCfg>> {
    let Some(item) = item.filter(|i| truthy(i)) else {
        return Ok(None);
    };
    let bad = || "[mam]: needs class = \"...\" and unsatisfied_limit = a whole number".to_string();
    let c = item.as_table_like().ok_or_else(bad)?;
    let class = c.get("class").and_then(Item::as_str).ok_or_else(bad)?;
    let limit = c.get("unsatisfied_limit").and_then(whole).ok_or_else(bad)?;
    Ok(Some(MamCfg {
        class: class.into(),
        unsatisfied_limit: limit,
    }))
}

pub fn load_config(path: &Path) -> Res<Config> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: DocumentMut = text
        .parse()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut indexers = Limits::new();
    if let Some(item) = doc.get("indexers") {
        for (name, c) in item
            .as_table_like()
            .ok_or("indexers must be a table")?
            .iter()
        {
            indexers.push((name.to_string(), indexer(name, c)?));
        }
    }
    let mut subs = Vec::new();
    match doc.get("subscriptions") {
        None => {}
        Some(Item::ArrayOfTables(a)) => {
            for t in a.iter() {
                subs.push(sub(t)?);
            }
        }
        Some(Item::Value(Value::Array(a))) => {
            for v in a.iter() {
                subs.push(sub(v
                    .as_inline_table()
                    .ok_or("subscription must be a table")?)?);
            }
        }
        Some(_) => return Err("subscriptions must be a list of tables".into()),
    }
    subscriptions(&subs, local_date(Timestamp::now()))?;
    Ok(Config {
        indexers,
        subscriptions: subs,
        mam: mam(doc.get("mam"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn test_repo_config_loads() {
        let cfg =
            load_config(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../abr-bar/limits.toml"))
                .unwrap();
        assert_eq!(cfg.subscriptions, []);
        let m = cfg.mam.unwrap();
        assert_eq!((m.class.as_str(), m.unsatisfied_limit), ("VIP", 150));
    }

    #[test]
    fn test_bad_window_is_an_error() {
        let d = TempDir::new("window");
        let p = d.0.join("l.toml");
        std::fs::write(&p, "[indexers.\"X\"]\nsearches = 5\nwindow = \"week\"\n").unwrap();
        assert!(load_config(&p).is_err());
    }
}
