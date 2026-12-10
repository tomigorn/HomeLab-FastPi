use std::fmt;
use toml_edit::{Datetime, DocumentMut, Item, Offset, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Date(u16, u8, u8),
    DateTime(String),
    Time(String),
    Array(Vec<Val>),
    Table(Table),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table(pub Vec<(String, Val)>);

impl Table {
    pub fn get(&self, key: &str) -> Option<&Val> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn str(&self, key: &str) -> &str {
        match self.get(key) {
            Some(Val::Str(s)) => s,
            _ => "",
        }
    }
}

impl Val {
    // Python's isinstance(v, datetime.date): a datetime is a date too
    pub fn is_date(&self) -> bool {
        matches!(self, Val::Date(..) | Val::DateTime(_))
    }

    pub fn is_str(&self, s: &str) -> bool {
        matches!(self, Val::Str(v) if v == s)
    }

    pub fn repr(&self) -> String {
        match self {
            Val::Str(s) => repr_str(s),
            Val::Date(y, m, d) => format!("datetime.date({y}, {m}, {d})"),
            _ => self.to_string(),
        }
    }
}

// Python's str() of the value
impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Val::Str(s) => f.write_str(s),
            Val::Int(i) => write!(f, "{i}"),
            Val::Float(x) => f.write_str(&py_float(*x)),
            Val::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Val::Date(y, m, d) => write!(f, "{y:04}-{m:02}-{d:02}"),
            Val::DateTime(s) | Val::Time(s) => f.write_str(s),
            Val::Array(a) => {
                let parts: Vec<String> = a.iter().map(Val::repr).collect();
                write!(f, "[{}]", parts.join(", "))
            }
            Val::Table(t) => {
                let parts: Vec<String> =
                    t.0.iter()
                        .map(|(k, v)| format!("{}: {}", repr_str(k), v.repr()))
                        .collect();
                write!(f, "{{{}}}", parts.join(", "))
            }
        }
    }
}

pub fn repr_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..0xa1).contains(&(c as u32)) => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

pub fn py_float(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let s = format!("{x:?}");
    match s.split_once('e') {
        None => s,
        Some((m, e)) => {
            let (sign, digits) = e.strip_prefix('-').map_or(("+", e), |d| ("-", d));
            format!("{m}e{sign}{digits:0>2}")
        }
    }
}

fn time_text(h: u8, m: u8, s: u8, nanos: u32) -> String {
    let micros = nanos / 1000;
    if micros == 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}.{micros:06}")
    }
}

fn datetime(d: &Datetime) -> Val {
    let time = d.time.map(|t| {
        time_text(
            t.hour,
            t.minute,
            t.second.unwrap_or(0),
            t.nanosecond.unwrap_or(0),
        )
    });
    match (d.date, time) {
        (Some(date), None) => Val::Date(date.year, date.month, date.day),
        (Some(date), Some(time)) => {
            let offset = match d.offset {
                None => String::new(),
                Some(Offset::Z) => "+00:00".into(),
                Some(Offset::Custom { minutes }) => {
                    let sign = if minutes < 0 { '-' } else { '+' };
                    let m = minutes.unsigned_abs();
                    format!("{sign}{:02}:{:02}", m / 60, m % 60)
                }
            };
            Val::DateTime(format!(
                "{:04}-{:02}-{:02} {time}{offset}",
                date.year, date.month, date.day
            ))
        }
        (None, Some(time)) => Val::Time(time),
        (None, None) => Val::Str(d.to_string()),
    }
}

fn value(v: &Value) -> Val {
    match v {
        Value::String(s) => Val::Str(s.value().clone()),
        Value::Integer(i) => Val::Int(*i.value()),
        Value::Float(x) => Val::Float(*x.value()),
        Value::Boolean(b) => Val::Bool(*b.value()),
        Value::Datetime(d) => datetime(d.value()),
        Value::Array(a) => Val::Array(a.iter().map(value).collect()),
        Value::InlineTable(t) => Val::Table(Table(
            t.iter().map(|(k, v)| (k.to_string(), value(v))).collect(),
        )),
    }
}

fn item(i: &Item) -> Option<Val> {
    match i {
        Item::None => None,
        Item::Value(v) => Some(value(v)),
        Item::Table(t) => Some(Val::Table(table(t))),
        Item::ArrayOfTables(a) => {
            Some(Val::Array(a.iter().map(|t| Val::Table(table(t))).collect()))
        }
    }
}

fn table(t: &toml_edit::Table) -> Table {
    Table(
        t.iter()
            .filter_map(|(k, i)| item(i).map(|v| (k.to_string(), v)))
            .collect(),
    )
}

pub fn parse(text: &str) -> Result<Table, String> {
    match text.parse::<DocumentMut>() {
        Ok(doc) => Ok(table(doc.as_table())),
        Err(e) => {
            let msg = e.message().trim_end().replace('\n', " ");
            Err(match e.span() {
                Some(span) => {
                    let before = text.get(..span.start).unwrap_or(text);
                    let line = before.matches('\n').count() + 1;
                    let col = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
                    format!("{msg} (at line {line}, column {col})")
                }
                None => msg,
            })
        }
    }
}
