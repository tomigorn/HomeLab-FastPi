use crate::ApiError;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::Agent;
use ureq::http::Response;

/// `<ApiKey>…</ApiKey>` from Prowlarr's config.xml (the systemd credential).
pub fn api_key(config_xml: &Path) -> Result<String, ApiError> {
    let missing = || ApiError("no Prowlarr API key".into());
    let text = std::fs::read_to_string(config_xml).map_err(|_| missing())?;
    let mut rest = text.as_str();
    while let Some(i) = rest.find("<ApiKey>") {
        rest = &rest[i + "<ApiKey>".len()..];
        let n = rest.find('<').unwrap_or(rest.len());
        if n > 0 && rest[n..].starts_with("</ApiKey>") {
            return Ok(rest[..n].to_string());
        }
    }
    Err(missing())
}

fn agent() -> Agent {
    Agent::new_with_config(
        Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .build(),
    )
}

/// Error names like the urllib ones (`HTTPError 401`, `URLError`, `TimeoutError`).
fn fail(e: ureq::Error) -> ApiError {
    ApiError(match e {
        ureq::Error::StatusCode(c) => format!("HTTPError {c}"),
        ureq::Error::Timeout(_) => "TimeoutError".into(),
        _ => "URLError".into(),
    })
}

fn body(mut r: Response<ureq::Body>) -> Result<Vec<u8>, ApiError> {
    r.body_mut().with_config().read_to_vec().map_err(fail)
}

fn parse(bytes: &[u8]) -> Result<Value, ApiError> {
    serde_json::from_slice(bytes).map_err(|_| ApiError("JSONDecodeError".into()))
}

/// Prowlarr API v1 GET; the key is read from the credential on every call.
pub fn prowlarr(config_xml: PathBuf, base: String) -> impl FnMut(&str) -> Result<Value, ApiError> {
    let agent = agent();
    move |path: &str| {
        let key = api_key(&config_xml)?;
        let r = agent
            .get(format!("{base}/api/v1{path}"))
            .header("X-Api-Key", key)
            .call()
            .map_err(fail)?;
        parse(&body(r)?)
    }
}

/// Read-only qBittorrent Web API v2 GET (torrents/info, torrents/trackers); the session cookie stays in memory.
pub fn qbit(
    pass_file: PathBuf,
    base: String,
    user: String,
) -> impl FnMut(&str) -> Result<Value, ApiError> {
    let agent = agent();
    let mut cookies: Vec<(String, String)> = Vec::new();
    let mut logged_in = false;
    let keep = |r: &Response<ureq::Body>, cookies: &mut Vec<(String, String)>| {
        for h in r.headers().get_all("set-cookie") {
            let Some((name, value)) = h
                .to_str()
                .ok()
                .and_then(|c| c.split(';').next())
                .and_then(|c| c.split_once('='))
            else {
                continue;
            };
            let (name, value) = (name.trim().to_string(), value.trim().to_string());
            match cookies.iter_mut().find(|c| c.0 == name) {
                Some(c) => c.1 = value,
                None => cookies.push((name, value)),
            }
        }
    };
    move |path: &str| {
        let cookie = |c: &[(String, String)]| {
            c.iter()
                .map(|(n, v)| format!("{n}={v}"))
                .collect::<Vec<_>>()
                .join("; ")
        };
        if !logged_in {
            let pw = std::fs::read_to_string(&pass_file)
                .map_err(|_| ApiError("FileNotFoundError".into()))?;
            let mut req = agent
                .post(format!("{base}/api/v2/auth/login"))
                .header("Referer", &base);
            if !cookies.is_empty() {
                req = req.header("Cookie", cookie(&cookies));
            }
            let r = req
                .send_form([("username", user.as_str()), ("password", pw.trim())])
                .map_err(fail)?;
            keep(&r, &mut cookies);
            let text = body(r)?;
            if !matches!(text.trim_ascii(), b"Ok." | b"") {
                return Err(ApiError("login refused".into()));
            }
            logged_in = true;
        }
        let mut req = agent
            .get(format!("{base}/api/v2{path}"))
            .header("Referer", &base);
        if !cookies.is_empty() {
            req = req.header("Cookie", cookie(&cookies));
        }
        let r = req.call().map_err(fail)?;
        keep(&r, &mut cookies);
        parse(&body(r)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn test_api_key_from_the_credential_file() {
        let d = TempDir::new("key");
        let p = d.0.join("config.xml");
        std::fs::write(
            &p,
            "<Config><Port>9696</Port><ApiKey>0123abcd</ApiKey></Config>",
        )
        .unwrap();
        assert_eq!(api_key(&p), Ok("0123abcd".into()));
        std::fs::write(&p, "<Config></Config>").unwrap();
        assert!(api_key(&p).is_err());
    }
}
