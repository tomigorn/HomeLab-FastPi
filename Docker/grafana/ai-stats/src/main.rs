//! ai-stats: every 15 s, copies ai-server's llama.cpp metrics (per loaded model), GPU metrics (dcgm-exporter), the Web-VPN status and the plug's wall power (InfluxDB) into a node-exporter textfile.
//! Host-side pull, so Prometheus' container needs no firewall opening to ai-server. Never wakes ai-server: plain HTTP to its LAN IP, no Traefik route.
mod render;

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TIMEOUT: Duration = Duration::from_secs(3);

fn env(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Plain HTTP/1.1 request; body of a 200 answer (chunked or not).
fn http(method: &str, host: &str, port: u16, path: &str, headers: &str, body: &str) -> Option<String> {
    let addr = (host, port).to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\n{headers}User-Agent: ai-stats\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut buf = Vec::new();
    s.take(4 << 20).read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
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

fn collect() -> String {
    let host = env("AI_HOST", "192.168.1.196");
    let llama_port: u16 = env("LLAMA_PORT", "8080").parse().unwrap_or(8080);
    let gpu_port: u16 = env("GPU_PORT", "9400").parse().unwrap_or(9400);
    let key = read_secret(&env("LLAMA_KEY_FILE", "/home/pi/HomeLab-AI-Server/Docker/Llama-Cpp/secrets/api-keys"));
    let token = read_secret(&env("INFLUX_TOKEN_FILE", "/home/pi/Projects/Docker/grafana/secrets/ai_stats_influx_token"));
    let auth = format!("Authorization: Bearer {key}\r\n");

    let mut out = Vec::new();
    let models = http("GET", &host, llama_port, "/models", &auth, "").as_deref().and_then(render::models);
    out.push(format!("ai_stats_up{{scope=\"ai\"}} {}", models.is_some() as u8));
    for (id, loaded) in models.unwrap_or_default() {
        out.push(format!("ai_llama_model_loaded{{scope=\"ai\",model=\"{}\"}} {}", render::esc(&id), loaded as u8));
        if loaded {
            let path = format!("/metrics?model={}", id.replace(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c), ""));
            if let Some(text) = http("GET", &host, llama_port, &path, &auth, "") {
                out.extend(render::llama_lines(&text, &id));
            }
        }
    }
    if let Some(text) = http("GET", &host, gpu_port, "/metrics", "", "") {
        out.extend(render::dcgm_lines(&text));
    }
    let flux = r#"from(bucket:"homeassistant") |> range(start:-24h) |> filter(fn:(r) => r._measurement == "W" and r.entity_id == "ai_power" and r._field == "value") |> last() |> keep(columns:["_time","_value"])"#;
    let headers = format!("Authorization: Token {token}\r\nContent-Type: application/vnd.flux\r\nAccept: application/csv\r\n");
    if let Some(w) = http("POST", "127.0.0.1", 8086, "/api/v2/query?org=myorg", &headers, flux).as_deref().and_then(render::influx_last) {
        out.push(format!("ai_wall_power_watts{{scope=\"ai\"}} {w}"));
    }
    let wport: u16 = env("WEBVPN_PORT", "9401").parse().unwrap_or(9401);
    let paused = !std::path::Path::new(&env("WEBVPN_KEY_FILE", "/home/pi/HomeLab-AI-Server/Docker/Web-VPN/secrets/wireguard_private_key")).exists();
    let status = http("GET", &host, wport, "/status", "", "");
    let home = status.as_ref().and_then(|_| (env("HOME_IP_HOST", "lang-tool.ddns.net").as_str(), 0).to_socket_addrs().ok()?.next()).map(|a| a.ip().to_string());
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
    if std::env::args().any(|a| a == "--once") {
        print!("{}", collect());
        return;
    }
    loop {
        write_atomic(&dest, &collect());
        std::thread::sleep(interval);
    }
}
