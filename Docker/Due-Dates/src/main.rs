mod build;
mod cli;
mod file;
mod points;
mod web;

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use jiff::Timestamp;
use std::env;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

const MAX_BODY: usize = 8 * 1024;

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn source() -> PathBuf {
    env_or("DUE_DATES_FILE", "/var/lib/due-dates/due-dates.toml").into()
}

fn listen() -> String {
    env_or("DUE_DATES_LISTEN", "0.0.0.0:8080")
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["serve"] => serve(),
        ["health"] => health(),
        ["help" | "--help" | "-h"] => {
            println!("{}", cli::USAGE);
            ExitCode::SUCCESS
        }
        _ => {
            let cfg = cli::Config {
                source: source(),
                prom: env_or(
                    "MAM_POINTS_PROM",
                    "/var/lib/node-exporter/textfile/mam_points.prom",
                )
                .into(),
                textfiles: env_or("TEXTFILE_DIR", "/var/lib/node-exporter/textfile").into(),
            };
            let oob = env_or(
                "DUE_DATES_OOB",
                "/home/pi/Projects/Docker/_global/scripts/oob-alert.sh",
            );
            let mut send = |msg: &str| {
                Command::new(&oob)
                    .arg(msg)
                    .status()
                    .is_ok_and(|s| s.success())
            };
            let editor = env_or("VISUAL", &env_or("EDITOR", "nano"));
            let mut edit = |p: &Path| {
                Command::new("sh")
                    .arg("-c")
                    .arg(format!("{editor} \"$1\""))
                    .arg("sh")
                    .arg(p)
                    .status()
                    .is_ok_and(|s| s.success())
            };
            let code = cli::run(
                &args,
                &cfg,
                Timestamp::now(),
                &mut edit,
                &mut send,
                &mut std::io::stdout(),
                &mut std::io::stderr(),
            );
            ExitCode::from(code as u8)
        }
    }
}

fn health() -> ExitCode {
    let port = listen()
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080u16);
    let check = || -> std::io::Result<bool> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut buf = [0u8; 64];
        let n = s.read(&mut buf)?;
        Ok(buf[..n].starts_with(b"HTTP/1.1 200") || buf[..n].starts_with(b"HTTP/1.0 200"))
    };
    if check().unwrap_or(false) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

async fn answer(
    req: hyper::Request<Incoming>,
    cfg: Arc<web::WebConfig>,
    peer: IpAddr,
) -> Result<hyper::Response<Full<Bytes>>, hyper::http::Error> {
    let method = req.method().as_str().to_string();
    let target = req
        .uri()
        .path_and_query()
        .map_or("/".to_string(), |p| p.as_str().to_string());
    let headers = req
        .headers()
        .iter()
        .filter_map(|(n, v)| {
            v.to_str()
                .ok()
                .map(|v| (n.as_str().to_string(), v.to_string()))
        })
        .collect();
    let resp = match Limited::new(req.into_body(), MAX_BODY).collect().await {
        Err(_) => web::Response {
            status: 413,
            headers: vec![("Content-Type", "text/plain".into())],
            body: "Request body too large\n".into(),
        },
        Ok(body) => {
            let request = web::Request {
                method,
                target,
                headers,
                body: body.to_bytes().to_vec(),
                peer,
            };
            let log = format!(
                "{} {}",
                request.method,
                request.target.split('?').next().unwrap_or("")
            );
            let r =
                tokio::task::spawn_blocking(move || web::handle(&request, &cfg, Timestamp::now()))
                    .await
                    .unwrap_or_else(|_| web::Response {
                        status: 500,
                        headers: vec![],
                        body: "Internal error\n".into(),
                    });
            if log.starts_with("POST") || r.status >= 400 {
                eprintln!("due-dates: {log} -> {}", r.status);
            }
            r
        }
    };
    let mut b = hyper::Response::builder().status(resp.status);
    for (n, v) in &resp.headers {
        b = b.header(*n, v);
    }
    b.body(Full::new(Bytes::from(resp.body)))
}

#[tokio::main(flavor = "current_thread")]
async fn serve() -> ExitCode {
    let user = env_or("DUE_DATES_USER", "");
    if user.is_empty() {
        eprintln!("due-dates: DUE_DATES_USER is not set; refusing to serve");
        return ExitCode::from(2);
    }
    let allow: Vec<IpAddr> = match env_or("DUE_DATES_ALLOW", "172.24.255.3")
        .split(',')
        .map(|a| a.trim().parse())
        .collect()
    {
        Ok(a) => a,
        Err(e) => {
            eprintln!("due-dates: DUE_DATES_ALLOW: {e}");
            return ExitCode::from(2);
        }
    };
    let cfg = Arc::new(web::WebConfig {
        source: source(),
        user,
        origin: env_or("DUE_DATES_ORIGIN", points::PAGE_URL),
        allow,
    });
    let addr = listen();
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("due-dates: cannot listen on {addr}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
    eprintln!(
        "due-dates: serving {} on {addr} for {}",
        cfg.source.display(),
        cfg.user
    );
    loop {
        tokio::select! {
            _ = term.recv() => return ExitCode::SUCCESS,
            _ = tokio::signal::ctrl_c() => return ExitCode::SUCCESS,
            conn = listener.accept() => {
                let Ok((stream, peer)) = conn else { continue };
                let peer = peer.ip().to_canonical();
                let cfg = cfg.clone();
                tokio::spawn(async move {
                    let svc = service_fn(move |req| answer(req, cfg.clone(), peer));
                    let _ = http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(10))
                        .serve_connection(TokioIo::new(stream), svc).await;
                });
            }
        }
    }
}
