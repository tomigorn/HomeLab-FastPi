//! ai-stats: every 15 s, copies ai-server's llama.cpp metrics (per loaded model), GPU metrics (dcgm-exporter), the Web-VPN status and the plug's wall power (InfluxDB) into a node-exporter textfile.
//! Host-side pull, so Prometheus' container needs no firewall opening to ai-server. Never wakes ai-server: its LAN IP, no Traefik route.
//! ai-server is reached only through its TLS proxy (TLS 1.3, our CA, client certificate CN=ai-stats); InfluxDB on 127.0.0.1 stays plain HTTP.
mod render;

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TIMEOUT: Duration = Duration::from_secs(3);

fn env(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

struct Tls {
    cfg: Arc<rustls::ClientConfig>,
    name: rustls::pki_types::ServerName<'static>,
}

fn load_tls(ca: &str, cert: &str, key: &str, name: &str) -> Result<Tls, String> {
    use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName};
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_file_iter(ca).map_err(|e| format!("{ca}: {e}"))? {
        roots.add(c.map_err(|e| format!("{ca}: {e}"))?).map_err(|e| format!("{ca}: {e}"))?;
    }
    if roots.is_empty() {
        return Err(format!("{ca}: no certificate"));
    }
    let chain = CertificateDer::pem_file_iter(cert).map_err(|e| format!("{cert}: {e}"))?.collect::<Result<Vec<_>, _>>().map_err(|e| format!("{cert}: {e}"))?;
    let key_der = PrivateKeyDer::from_pem_file(key).map_err(|e| format!("{key}: {e}"))?;
    // ring has no post-quantum key exchange (a LAN hop to our own proxy); aws-lc would need cmake
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_client_auth_cert(chain, key_der)
        .map_err(|e| format!("{cert}: {e}"))?;
    let name = ServerName::try_from(name.to_string()).map_err(|e| format!("server name {name}: {e}"))?;
    Ok(Tls { cfg: Arc::new(cfg), name })
}

/// HTTP/1.1 request, over TLS when `tls` is given; body of a 200 answer (chunked or not).
fn http(tls: Option<&Tls>, method: &str, host: &str, port: u16, path: &str, headers: &str, body: &str) -> Option<String> {
    let addr = (host, port).to_socket_addrs().ok()?.next()?;
    let s = TcpStream::connect_timeout(&addr, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\n{headers}User-Agent: ai-stats\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut buf = Vec::new();
    match tls {
        Some(t) => {
            let conn = rustls::ClientConnection::new(t.cfg.clone(), t.name.clone()).ok()?;
            let mut st = rustls::StreamOwned::new(conn, s);
            st.write_all(req.as_bytes()).ok()?;
            read_all(&mut st, &mut buf)?;
        }
        None => {
            let mut s = s;
            s.write_all(req.as_bytes()).ok()?;
            read_all(&mut s, &mut buf)?;
        }
    }
    parse_response(&buf)
}

/// Up to 4 MiB; a TLS peer closing without close_notify after the answer still counts.
fn read_all(r: &mut impl Read, buf: &mut Vec<u8>) -> Option<()> {
    match r.take(4 << 20).read_to_end(buf) {
        Ok(_) => Some(()),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => Some(()),
        Err(_) => None,
    }
}

fn parse_response(buf: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(buf);
    let (head, body) = text.split_once("\r\n\r\n")?;
    if head.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    if !head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return Some(body.to_string());
    }
    let mut out = String::new();
    let mut rest = body;
    while let Some((size, tail)) = rest.split_once("\r\n") {
        let n = usize::from_str_radix(size.trim(), 16).ok()?;
        if n == 0 || tail.len() < n {
            break;
        }
        out.push_str(&tail[..n]);
        rest = tail[n..].strip_prefix("\r\n").unwrap_or(&tail[n..]);
    }
    Some(out)
}

fn read_secret(path: &str) -> String {
    std::fs::read_to_string(path).map(|s| s.lines().next().unwrap_or("").trim().to_string()).unwrap_or_default()
}

fn collect(tls: &Tls) -> String {
    let tls = Some(tls);
    let host = env("AI_HOST", "192.168.1.196");
    let llama_port: u16 = env("LLAMA_PORT", "8443").parse().unwrap_or(8443);
    let gpu_port: u16 = env("GPU_PORT", "9443").parse().unwrap_or(9443);
    let key = read_secret(&env("LLAMA_KEY_FILE", "/home/pi/HomeLab-AI-Server/Docker/Llama-Cpp/secrets/api-keys"));
    let token = read_secret(&env("INFLUX_TOKEN_FILE", "/home/pi/Projects/Docker/grafana/secrets/ai_stats_influx_token"));
    let auth = format!("Authorization: Bearer {key}\r\n");

    let mut out = Vec::new();
    let models = http(tls, "GET", &host, llama_port, "/models", &auth, "").as_deref().and_then(render::models);
    out.push(format!("ai_stats_up{{scope=\"ai\"}} {}", models.is_some() as u8));
    for (id, loaded) in models.unwrap_or_default() {
        out.push(format!("ai_llama_model_loaded{{scope=\"ai\",model=\"{}\"}} {}", render::esc(&id), loaded as u8));
        if loaded {
            let path = format!("/metrics?model={}", id.replace(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c), ""));
            if let Some(text) = http(tls, "GET", &host, llama_port, &path, &auth, "") {
                out.extend(render::llama_lines(&text, &id));
            }
        }
    }
    if let Some(text) = http(tls, "GET", &host, gpu_port, "/metrics", "", "") {
        out.extend(render::dcgm_lines(&text));
    }
    let flux = r#"from(bucket:"homeassistant") |> range(start:-24h) |> filter(fn:(r) => r._measurement == "W" and r.entity_id == "ai_power" and r._field == "value") |> last() |> keep(columns:["_time","_value"])"#;
    let headers = format!("Authorization: Token {token}\r\nContent-Type: application/vnd.flux\r\nAccept: application/csv\r\n");
    if let Some(w) = http(None, "POST", "127.0.0.1", 8086, "/api/v2/query?org=myorg", &headers, flux).as_deref().and_then(render::influx_last) {
        out.push(format!("ai_wall_power_watts{{scope=\"ai\"}} {w}"));
    }
    let wport: u16 = env("WEBVPN_PORT", "9444").parse().unwrap_or(9444);
    let paused = !std::path::Path::new(&env("WEBVPN_KEY_FILE", "/home/pi/HomeLab-AI-Server/Docker/Web-VPN/secrets/wireguard_private_key")).exists();
    let status = http(tls, "GET", &host, wport, "/status", "", "");
    // The home DDNS name is not in this public repo: HOME_IP_HOST, else HOME_DDNS in Docker/DDNS/.env.
    let home_host = std::env::var("HOME_IP_HOST").ok().or_else(|| std::fs::read_to_string(env("HOME_DDNS_ENV", "/home/pi/Projects/Docker/DDNS/.env")).ok().and_then(|t| render::env_value(&t, "HOME_DDNS")));
    if status.is_some() && home_host.is_none() {
        eprintln!("HOME_DDNS not set (Docker/DDNS/.env or HOME_IP_HOST): ai_webvpn_exit_is_home left out");
    }
    let home = status.as_ref().and_then(|_| (home_host.as_deref()?, 0).to_socket_addrs().ok()?.next()).map(|a| a.ip().to_string());
    out.extend(render::webvpn_lines(status.as_deref(), home.as_deref(), paused));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    out.push(format!("ai_stats_updated_timestamp_seconds{{scope=\"ai\"}} {now}"));
    out.join("\n") + "\n"
}

fn write_atomic(path: &str, content: &str) {
    let tmp = format!("{path}.tmp");
    if std::fs::write(&tmp, content).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn main() {
    let dest = env("DEST", "/var/lib/node-exporter/textfile/ai_stats.prom");
    let interval = Duration::from_secs(env("INTERVAL", "15").parse().unwrap_or(15));
    let certs = "/home/pi/Projects/Docker/grafana/secrets/ai-tls";
    let tls = load_tls(
        &env("AI_TLS_CA", &format!("{certs}/ca.crt")),
        &env("AI_TLS_CERT", &format!("{certs}/ai-stats.crt")),
        &env("AI_TLS_KEY", &format!("{certs}/ai-stats.key")),
        &env("AI_TLS_NAME", "ai-server.lan"),
    )
    .unwrap_or_else(|e| {
        eprintln!("AI_TLS (client certificate for ai-server's TLS proxy): {e}");
        std::process::exit(1)
    });
    if std::env::args().any(|a| a == "--once") {
        print!("{}", collect(&tls));
        return;
    }
    loop {
        write_atomic(&dest, &collect(&tls));
        std::thread::sleep(interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use std::net::TcpListener;
    use std::sync::Arc;

    struct Ca {
        cert: rcgen::Certificate,
        key: KeyPair,
    }

    fn ca(name: &str) -> Ca {
        let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
        p.distinguished_name.push(DnType::CommonName, name);
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        let key = KeyPair::generate().unwrap();
        Ca { cert: p.self_signed(&key).unwrap(), key }
    }

    fn leaf(ca: &Ca, cn: &str, sans: &[&str], eku: ExtendedKeyUsagePurpose) -> (String, String) {
        let mut p = CertificateParams::new(sans.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
        p.distinguished_name.push(DnType::CommonName, cn);
        p.extended_key_usages = vec![eku];
        let key = KeyPair::generate().unwrap();
        (p.signed_by(&key, &ca.cert, &ca.key).unwrap().pem(), key.serialize_pem())
    }

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ai-stats-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// One TLS 1.3 connection that requires a client cert of `client_ca`; answers "ok" and reports whether a client cert came.
    fn server(server_ca: &Ca, client_ca: &Ca) -> (u16, std::thread::JoinHandle<bool>) {
        let (crt, key) = leaf(server_ca, "ai-server.lan", &["ai-server.lan"], ExtendedKeyUsagePurpose::ServerAuth);
        let chain = vec![<CertificateDer as rustls::pki_types::pem::PemObject>::from_pem_slice(crt.as_bytes()).unwrap()];
        let key = <PrivateKeyDer as rustls::pki_types::pem::PemObject>::from_pem_slice(key.as_bytes()).unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(client_ca.cert.der().clone()).unwrap();
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone()).build().unwrap();
        let cfg = Arc::new(
            rustls::ServerConfig::builder_with_provider(provider)
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_client_cert_verifier(verifier)
                .with_single_cert(chain, key)
                .unwrap(),
        );
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (tcp, _) = l.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut s = rustls::StreamOwned::new(rustls::ServerConnection::new(cfg).unwrap(), tcp);
            let mut buf = [0u8; 4096];
            if s.read(&mut buf).is_err() {
                return false;
            }
            let got_cert = s.conn.peer_certificates().is_some_and(|c| !c.is_empty());
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            s.conn.send_close_notify();
            let _ = s.flush();
            got_cert
        });
        (port, h)
    }

    fn client(tag: &str, trust: &Ca, issuer: &Ca) -> Tls {
        let d = dir(tag);
        let (crt, key) = leaf(issuer, "ai-stats", &[], ExtendedKeyUsagePurpose::ClientAuth);
        std::fs::write(d.join("ca.crt"), trust.cert.pem()).unwrap();
        std::fs::write(d.join("c.crt"), crt).unwrap();
        std::fs::write(d.join("c.key"), key).unwrap();
        let p = |f: &str| d.join(f).to_string_lossy().to_string();
        load_tls(&p("ca.crt"), &p("c.crt"), &p("c.key"), "ai-server.lan").unwrap()
    }

    #[test]
    fn tls_with_client_cert() {
        let ours = ca("ours");
        let (port, h) = server(&ours, &ours);
        let tls = client("ok", &ours, &ours);
        assert_eq!(http(Some(&tls), "GET", "127.0.0.1", port, "/metrics", "", "").as_deref(), Some("ok"));
        assert!(h.join().unwrap(), "client certificate sent");
    }

    #[test]
    fn tls_foreign_server_refused() {
        let (ours, foreign) = (ca("ours"), ca("foreign"));
        let (port, _h) = server(&foreign, &ours);
        let tls = client("foreign", &ours, &ours);
        assert_eq!(http(Some(&tls), "GET", "127.0.0.1", port, "/metrics", "", ""), None);
    }

    #[test]
    fn tls_load_error_names_file() {
        let e = load_tls("/nonexistent/ca.crt", "/x", "/y", "ai-server.lan").err().unwrap();
        assert!(e.contains("/nonexistent/ca.crt"), "{e}");
    }

    #[test]
    fn chunked_body() {
        assert_eq!(parse_response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n").as_deref(), Some("ok"));
        assert_eq!(parse_response(b"HTTP/1.1 401 No\r\n\r\nx"), None);
    }
}
