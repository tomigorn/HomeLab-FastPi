//! Tiny HTTP client: one connection per call, hard timeout, capped body. Plain HTTP for fastpi-local calls (Alertmanager, Home Assistant), TLS with a client certificate for ai-server.

use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper::Request;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use tokio_rustls::rustls::{self, ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

/// TLS 1.3 to ai-server's TLS proxy: only our CA is trusted, the server name is checked, our client certificate is sent.
#[derive(Clone)]
pub struct Tls {
    connector: TlsConnector,
    name: ServerName<'static>,
}

impl Tls {
    pub fn load(ca: &str, cert: &str, key: &str, name: &str) -> Result<Tls, String> {
        let mut roots = RootCertStore::empty();
        for c in CertificateDer::pem_file_iter(ca).map_err(|e| format!("{ca}: {e}"))? {
            roots.add(c.map_err(|e| format!("{ca}: {e}"))?).map_err(|e| format!("{ca}: {e}"))?;
        }
        if roots.is_empty() {
            return Err(format!("{ca}: no certificate"));
        }
        let chain = CertificateDer::pem_file_iter(cert)
            .map_err(|e| format!("{cert}: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{cert}: {e}"))?;
        let key_der = PrivateKeyDer::from_pem_file(key).map_err(|e| format!("{key}: {e}"))?;
        // ring has no post-quantum key exchange (a LAN hop to our own proxy); aws-lc would need cmake in the build image
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let cfg = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_client_auth_cert(chain, key_der)
            .map_err(|e| format!("{cert}: {e}"))?;
        let name = ServerName::try_from(name.to_string()).map_err(|e| format!("server name {name}: {e}"))?;
        Ok(Tls { connector: TlsConnector::from(Arc::new(cfg)), name })
    }
}

pub struct HttpResp {
    pub status: u16,
    pub body: Vec<u8>,
    /// true when the body was longer than the limit (body holds the first `limit` + 1 bytes)
    pub truncated: bool,
}

/// `http://host[:port][/base]` with trailing slashes removed (urllib-style base URL from env).
#[derive(Clone, Debug, PartialEq)]
pub struct BaseUrl {
    pub host: String,
    pub port: u16,
    pub base: String,
}

impl BaseUrl {
    pub fn parse(url: &str) -> Option<BaseUrl> {
        let rest = url.trim_end_matches('/');
        let rest = rest.strip_prefix("http://").or_else(|| rest.strip_prefix("HTTP://"))?;
        let (hostport, base) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (hostport, 80),
        };
        if host.is_empty() {
            return None;
        }
        Some(BaseUrl { host: host.to_string(), port, base: base.to_string() })
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn request(
    tls: Option<&Tls>,
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Vec<u8>>,
    limit: usize,
    timeout: Duration,
) -> Result<HttpResp, String> {
    match tokio::time::timeout(timeout, request_inner(tls, method, host, port, path, headers, body, limit)).await {
        Ok(r) => r,
        Err(_) => Err("timed out".into()),
    }
}

#[allow(clippy::too_many_arguments)]
async fn request_inner(
    tls: Option<&Tls>,
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Vec<u8>>,
    limit: usize,
) -> Result<HttpResp, String> {
    let tcp = TcpStream::connect((host, port)).await.map_err(|e| e.to_string())?;
    match tls {
        Some(t) => {
            let s = t.connector.connect(t.name.clone(), tcp).await.map_err(|e| format!("tls: {e}"))?;
            exchange(s, method, host, port, path, headers, body, limit).await
        }
        None => exchange(tcp, method, host, port, path, headers, body, limit).await,
    }
}

#[allow(clippy::too_many_arguments)]
async fn exchange<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    io: S,
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Vec<u8>>,
    limit: usize,
) -> Result<HttpResp, String> {
    let (mut sender, conn) = http1::handshake(TokioIo::new(io)).await.map_err(|e| e.to_string())?;
    tokio::spawn(async move {
        let _ = conn.await;
    });
    let host_header = if port == 80 { host.to_string() } else { format!("{host}:{port}") };
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host_header)
        .header("user-agent", "waker")
        .header("connection", "close");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let req = b.body(Full::new(Bytes::from(body.unwrap_or_default()))).map_err(|e| e.to_string())?;
    let resp = sender.send_request(req).await.map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let mut body = resp.into_body();
    let mut out = Vec::new();
    let mut truncated = false;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| e.to_string())?;
        if let Ok(data) = frame.into_data() {
            out.extend_from_slice(&data);
            if out.len() > limit {
                out.truncate(limit + 1);
                truncated = true;
                break;
            }
        }
    }
    Ok(HttpResp { status, body: out, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_urls() {
        assert_eq!(BaseUrl::parse("http://192.168.1.152"), Some(BaseUrl { host: "192.168.1.152".into(), port: 80, base: "".into() }));
        assert_eq!(BaseUrl::parse("http://127.0.0.1:9093/"), Some(BaseUrl { host: "127.0.0.1".into(), port: 9093, base: "".into() }));
        assert_eq!(BaseUrl::parse("http://h:1/am//"), Some(BaseUrl { host: "h".into(), port: 1, base: "/am".into() }));
        assert_eq!(BaseUrl::parse("https://h"), None);
        assert_eq!(BaseUrl::parse("http://h:x"), None);
    }

    #[test]
    fn tls_load_errors_name_the_file() {
        let e = Tls::load("/nonexistent/ca.crt", "/x.crt", "/x.key", "ai-server.lan").err().unwrap();
        assert!(e.contains("/nonexistent/ca.crt"), "{e}");
    }
}
