//! Outside metadata sources (Wikidata, Wikimedia Commons, Wikipedia, Open Library, Audible search) used politely: one descriptive
//! User-Agent without personal data, at most one request per second per host (Audible: 3), JSON answers cached on disk.
use crate::clients::{HttpError, CONNECT_TIMEOUT};
use crate::fields::fingerprint;
use crate::util::{now, Result};
use bytes::Bytes;
use reqwest::header::{ACCEPT, RETRY_AFTER, USER_AGENT};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub const AGENT: &str = concat!("HomelabAudiobookImporter/", env!("CARGO_PKG_VERSION"), " (self-hosted Audiobookshelf metadata helper; low volume, cached) reqwest/0.12");
pub const DAY: f64 = 86400.0;
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_IMAGE: usize = 8 * 1024 * 1024;

pub fn host_of(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split(['/', '?']).next()).unwrap_or("").to_lowercase()
}

/// Minimum time between two requests to one host.
pub fn spacing(host: &str) -> Duration {
    if host.starts_with("api.audible.") {
        Duration::from_millis(350)
    } else {
        Duration::from_millis(1000)
    }
}

/// Throttled (429) or busy (503): wait as the server asks (Retry-After seconds, else 30 s, at most 120 s), two retries; anything else is final.
pub fn retry_wait(status: u16, retry_after: Option<&str>, attempt: u32) -> Option<Duration> {
    if !(status == 429 || status == 503) || attempt > 2 {
        return None;
    }
    let secs = retry_after.and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(30).clamp(1, 120);
    Some(Duration::from_secs(secs))
}

/// A MediaWiki API error inside a 200 answer ("cirrussearch-too-busy-error", "maxlag", …): a failed request, never an empty result.
pub fn api_error(body: &Value) -> Option<String> {
    let e = body.get("error")?;
    Some(e.get("code").and_then(Value::as_str).or_else(|| e.as_str()).unwrap_or("error").to_string())
}

fn cache_file(dir: &Path, url: &str) -> PathBuf {
    dir.join(format!("{}.json", fingerprint(&json!(url))))
}

/// The cached answer for exactly this URL when younger than ttl seconds.
pub fn cache_get(dir: &Path, url: &str, ttl: f64, at: f64) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(cache_file(dir, url)).ok()?).ok()?;
    let fresh = v.get("at").and_then(Value::as_f64).is_some_and(|t| at - t < ttl);
    (fresh && v.get("url").and_then(Value::as_str) == Some(url)).then(|| v.get("body").cloned()).flatten()
}

pub fn cache_put(dir: &Path, url: &str, body: &Value, at: f64) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    crate::util::write_atomic(&cache_file(dir, url), &json!({"url": url, "at": at, "body": body}).to_string())
}

/// A JSON source: the polite web client, or a fake in tests.
pub trait Fetch {
    fn json(&self, url: &str, ttl: f64) -> impl std::future::Future<Output = Result<Value>> + Send;
}

impl Fetch for Web {
    async fn json(&self, url: &str, ttl: f64) -> Result<Value> {
        Web::json(self, url, ttl).await
    }
}

pub struct Web {
    client: Client,
    cache: PathBuf,
    last: Mutex<HashMap<String, Instant>>,
}

impl Web {
    pub fn new(cache: PathBuf) -> Web {
        let client = Client::builder().connect_timeout(CONNECT_TIMEOUT).timeout(TIMEOUT).user_agent(AGENT).build().expect("http client");
        Web { client, cache, last: Mutex::new(HashMap::new()) }
    }

    /// Books the next free slot for the host and sleeps outside the lock, so one host's gap never holds up another host.
    async fn wait_turn(&self, url: &str) {
        let host = host_of(url);
        let wait = {
            let mut last = self.last.lock().await;
            let now = Instant::now();
            let slot = last.get(&host).map(|t| (*t + spacing(&host)).max(now)).unwrap_or(now);
            last.insert(host, slot);
            slot - now
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }

    async fn get(&self, url: &str, accept: &str) -> Result<Bytes> {
        let mut attempt = 1;
        let resp = loop {
            self.wait_turn(url).await;
            let resp = self.client.get(url).header(USER_AGENT, AGENT).header(ACCEPT, accept).send().await?;
            let status = resp.status().as_u16();
            if resp.status().is_success() {
                break resp;
            }
            let wait = retry_wait(status, resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()), attempt);
            match wait {
                Some(w) => {
                    log::info!("{} answered {status}, waiting {} s", host_of(url), w.as_secs());
                    tokio::time::sleep(w).await;
                    attempt += 1;
                }
                None => return Err(Box::new(HttpError { status })),
            }
        };
        if resp.content_length().is_some_and(|n| n as usize > MAX_IMAGE) {
            return Err("answer too large".into());
        }
        let bytes = resp.bytes().await?;
        if bytes.len() > MAX_IMAGE {
            return Err("answer too large".into());
        }
        Ok(bytes)
    }

    /// JSON of a 2xx answer, from the disk cache when younger than ttl seconds; errors are never cached.
    pub async fn json(&self, url: &str, ttl: f64) -> Result<Value> {
        if let Some(v) = cache_get(&self.cache, url, ttl, now()) {
            return Ok(v);
        }
        let body: Value = serde_json::from_slice(&self.get(url, "application/json").await?)?;
        if let Some(e) = api_error(&body) {
            return Err(format!("{}: {e}", host_of(url)).into());
        }
        if let Err(e) = cache_put(&self.cache, url, &body, now()) {
            log::warn!("web cache: {e}");
        }
        Ok(body)
    }

    /// An image (never cached, at most 8 MB).
    pub async fn image(&self, url: &str) -> Result<Bytes> {
        self.get(url, "image/*").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_names_the_tool_and_no_person() {
        assert!(AGENT.starts_with("HomelabAudiobookImporter/"));
        assert!(!AGENT.contains('@'));
        assert!(!AGENT.to_lowercase().contains("http"));
    }

    #[test]
    fn hosts_and_spacing() {
        assert_eq!(host_of("https://www.wikidata.org/w/api.php?x=1"), "www.wikidata.org");
        assert_eq!(host_of("https://API.audible.co.uk?x"), "api.audible.co.uk");
        assert_eq!(spacing("www.wikidata.org"), Duration::from_secs(1));
        assert_eq!(spacing("openlibrary.org"), Duration::from_secs(1));
        assert!(spacing("api.audible.com") < Duration::from_secs(1));
    }

    #[test]
    fn api_errors_in_200_answers_are_failures() {
        assert_eq!(api_error(&json!({"error": {"code": "cirrussearch-too-busy-error", "info": "Search is currently too busy."}})).as_deref(), Some("cirrussearch-too-busy-error"));
        assert_eq!(api_error(&json!({"query": {"search": []}})), None);
        assert_eq!(api_error(&json!({"error": "x"})).as_deref(), Some("x"));
    }

    #[test]
    fn throttling_is_waited_out_twice_at_most() {
        assert_eq!(retry_wait(429, Some("5"), 1), Some(Duration::from_secs(5)));
        assert_eq!(retry_wait(503, None, 2), Some(Duration::from_secs(30)));
        assert_eq!(retry_wait(429, Some("3600"), 1), Some(Duration::from_secs(120)));
        assert_eq!(retry_wait(429, Some("Wed, 21 Oct 2026 07:28:00 GMT"), 1), Some(Duration::from_secs(30)));
        assert_eq!(retry_wait(429, Some("5"), 3), None);
        assert_eq!(retry_wait(404, None, 1), None);
        assert_eq!(retry_wait(500, None, 1), None);
    }

    #[test]
    fn cache_keeps_answers_for_their_ttl() {
        let dir = std::env::temp_dir().join(format!("importer-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let url = "https://www.wikidata.org/w/api.php?q=a";
        assert_eq!(cache_get(&dir, url, DAY, 100.0), None);
        cache_put(&dir, url, &json!({"a": 1}), 100.0).unwrap();
        assert_eq!(cache_get(&dir, url, DAY, 100.0 + DAY - 1.0), Some(json!({"a": 1})));
        assert_eq!(cache_get(&dir, url, DAY, 100.0 + DAY + 1.0), None);
        assert_eq!(cache_get(&dir, "https://www.wikidata.org/w/api.php?q=b", DAY, 100.0), None);
        std::fs::write(cache_file(&dir, "https://other"), json!({"url": "https://else", "at": 100.0, "body": 1}).to_string()).unwrap();
        assert_eq!(cache_get(&dir, "https://other", DAY, 100.0), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
