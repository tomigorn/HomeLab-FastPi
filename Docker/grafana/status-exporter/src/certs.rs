use crate::common::{Res, esc, provider, write_atomic};
use regex_lite::Regex;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use x509_cert::Certificate;
use x509_cert::der::Decode;
use yaml_rust2::{Yaml, YamlLoader};

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub not_after: i64,
    pub verified: bool,
}

pub fn routed_hosts(docs: &[Yaml]) -> Vec<String> {
    let host_re = Regex::new(r"Host\(([^)]*)\)").expect("valid regex");
    let quoted = Regex::new(r"`([^`]+)`").expect("valid regex");
    let mut hosts = BTreeSet::new();
    for doc in docs {
        let Some(routers) = doc["http"]["routers"].as_hash() else {
            continue;
        };
        for r in routers.values() {
            if r.as_hash().is_none() || !truthy(&r["tls"]["certResolver"]) {
                continue;
            }
            let rule = r["rule"].as_str().unwrap_or("");
            for args in host_re.captures_iter(rule) {
                for q in quoted.captures_iter(&args[1]) {
                    hosts.insert(q[1].to_string());
                }
            }
        }
    }
    hosts.into_iter().collect()
}

pub fn load_dynamic(dir: &Path) -> Res<Vec<Yaml>> {
    let read = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut files: Vec<_> = vec![];
    for entry in fs::read_dir(dir).map_err(read)? {
        let path = entry.map_err(read)?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with('.') && (name.ends_with(".yml") || name.ends_with(".yaml")) {
            files.push(path);
        }
    }
    files.sort();
    let mut docs = vec![];
    for f in files {
        let text = fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let mut parsed =
            YamlLoader::load_from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        if parsed.len() > 1 {
            return Err(format!("{}: expected a single document", f.display()));
        }
        docs.push(parsed.pop().unwrap_or(Yaml::Null));
    }
    Ok(docs)
}

pub fn probe(host: &str, addr: &str) -> Option<Probe> {
    match handshake(host, addr) {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("status-exporter: tls {host}: {e}");
            None
        }
    }
}

pub fn cert_lines(results: &BTreeMap<String, Option<Probe>>, now: i64) -> String {
    let mut out = vec![];
    for (host, r) in results {
        let lab = format!("host=\"{}\"", esc(host));
        out.push(format!(
            "tls_cert_probe_success{{{lab}}} {}",
            u8::from(r.is_some())
        ));
        if let Some(p) = r {
            out.push(format!(
                "tls_cert_not_after_timestamp_seconds{{{lab}}} {}",
                p.not_after
            ));
            out.push(format!(
                "tls_cert_verified{{{lab}}} {}",
                u8::from(p.verified)
            ));
        }
    }
    out.push(format!(
        "tls_cert_exporter_last_run_timestamp_seconds {now}"
    ));
    out.join("\n") + "\n"
}

pub fn run(dynamic: &Path, addr: &str, textfiles: &Path, now: i64) -> Res<i32> {
    let hosts = routed_hosts(&load_dynamic(dynamic)?);
    if hosts.is_empty() {
        eprintln!("status-exporter: no routed hostnames found");
        return Ok(1);
    }
    let results = hosts.into_iter().map(|h| {
        let r = probe(&h, addr);
        (h, r)
    });
    let text = cert_lines(&results.collect(), now);
    write_atomic(&textfiles.join("status_certs.prom"), &text).map_err(|e| e.to_string())?;
    Ok(0)
}

fn truthy(v: &Yaml) -> bool {
    match v {
        Yaml::Null | Yaml::BadValue => false,
        Yaml::Boolean(b) => *b,
        Yaml::Integer(i) => *i != 0,
        Yaml::Real(r) => r.parse::<f64>() != Ok(0.0),
        Yaml::String(s) => !s.is_empty(),
        Yaml::Array(a) => !a.is_empty(),
        Yaml::Hash(h) => !h.is_empty(),
        Yaml::Alias(_) => true,
    }
}

// Accepts every certificate so the handshake completes, and records whether the normal check passed.
#[derive(Debug)]
struct Recorder {
    inner: Arc<WebPkiServerVerifier>,
    verified: AtomicBool,
}

impl ServerCertVerifier for Recorder {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let ok = self
            .inner
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
            .is_ok();
        self.verified.store(ok, Ordering::SeqCst);
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn connect(addr: &str) -> std::io::Result<TcpStream> {
    let mut last = None;
    for a in (addr, 443).to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("getaddrinfo returns an empty list")))
}

fn handshake(host: &str, addr: &str) -> Res<Probe> {
    let provider = provider();
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let inner = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .map_err(|e| e.to_string())?;
    let recorder = Arc::new(Recorder {
        inner,
        verified: AtomicBool::new(false),
    });
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(recorder.clone())
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let mut conn = ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let mut sock = connect(addr).map_err(|e| e.to_string())?;
    sock.set_read_timeout(Some(TIMEOUT))
        .map_err(|e| e.to_string())?;
    sock.set_write_timeout(Some(TIMEOUT))
        .map_err(|e| e.to_string())?;
    while conn.is_handshaking() {
        conn.complete_io(&mut sock).map_err(|e| e.to_string())?;
    }
    let der = conn
        .peer_certificates()
        .and_then(|c| c.first())
        .ok_or("no peer certificate")?;
    let cert = Certificate::from_der(der).map_err(|e| e.to_string())?;
    let not_after = cert
        .tbs_certificate()
        .validity()
        .not_after
        .to_unix_duration();
    Ok(Probe {
        not_after: not_after.as_secs() as i64,
        verified: recorder.verified.load(Ordering::SeqCst),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_793_235_600;

    mod routed_hosts {
        use super::*;

        #[test]
        fn only_routers_with_a_cert_resolver() {
            let mut docs = YamlLoader::load_from_str(
                r#"
http:
  routers:
    a: {rule: "Host(`sso.holy-grail.ch`)", tls: {certResolver: cloudflare}}
    b: {rule: "Host(`x.holy-grail.ch`) && PathPrefix(`/api`)", tls: {certResolver: cloudflare}}
    c: {rule: "Host(`beefy-wol.fastpi.homelab`)", tls: {}}
    d: {rule: "Host(`plain.holy-grail.ch`)"}
    e: {rule: "Host(`lang-tool.ddns.net`) || Host(`y.holy-grail.ch`, `z.holy-grail.ch`)", tls: {certResolver: le}}
"#,
            )
            .unwrap();
            docs.push(Yaml::Null);
            docs.extend(YamlLoader::load_from_str("http: {middlewares: {}}").unwrap());
            assert_eq!(
                routed_hosts(&docs),
                [
                    "lang-tool.ddns.net",
                    "sso.holy-grail.ch",
                    "x.holy-grail.ch",
                    "y.holy-grail.ch",
                    "z.holy-grail.ch"
                ]
            );
        }
    }

    mod certs {
        use super::*;

        #[test]
        fn lines() {
            let results = BTreeMap::from([
                (
                    "a.holy-grail.ch".to_string(),
                    Some(Probe {
                        not_after: 1_800_000_000,
                        verified: true,
                    }),
                ),
                (
                    "b.holy-grail.ch".to_string(),
                    Some(Probe {
                        not_after: 1_790_000_000,
                        verified: false,
                    }),
                ),
                ("c.holy-grail.ch".to_string(), None),
            ]);
            let text = cert_lines(&results, NOW);
            assert!(text.contains(r#"tls_cert_probe_success{host="a.holy-grail.ch"} 1"#));
            assert!(text.contains(
                r#"tls_cert_not_after_timestamp_seconds{host="a.holy-grail.ch"} 1800000000"#
            ));
            assert!(text.contains(r#"tls_cert_verified{host="b.holy-grail.ch"} 0"#));
            assert!(text.contains(r#"tls_cert_probe_success{host="c.holy-grail.ch"} 0"#));
            assert!(
                !text.contains(r#"tls_cert_not_after_timestamp_seconds{host="c.holy-grail.ch"}"#)
            );
            assert!(text.contains(&format!(
                "tls_cert_exporter_last_run_timestamp_seconds {NOW}"
            )));
        }
    }
}
