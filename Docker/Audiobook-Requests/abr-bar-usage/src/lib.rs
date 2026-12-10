//! Requests bar above ABR: Prowlarr counts per indexer window, subscriptions, unsatisfied MAM torrents and disk fill into usage.json (schema: abr-bar/indexer-bar-schema.md).

pub mod client;
pub mod config;
pub mod indexers;
pub mod mam;
pub mod run;
pub mod storage;
pub mod subs;
#[cfg(test)]
mod testutil;
pub mod time;

use serde_json::Value;

pub type Res<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError(pub String);

pub type Api<'a> = &'a mut dyn FnMut(&str) -> Result<Value, ApiError>;

/// Python-style `str.format` with named fields only; substituted values are not formatted again.
pub fn format_named(template: &str, fields: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        match tail
            .find('}')
            .and_then(|j| fields.iter().find(|f| f.0 == &tail[..j]).map(|f| (j, f.1)))
        {
            Some((j, v)) => {
                out.push_str(v);
                rest = &tail[j + 1..];
            }
            None => {
                out.push('{');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Python truthiness of a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
