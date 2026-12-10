mod certs;
mod common;
mod domains;
mod local;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "Expiry and status figures -> Prometheus textfiles (README \"Expiry and disk health\").

  certs          TLS handshake with Traefik (127.0.0.1:443, SNI) for every hostname routed with a certResolver in Traefik/traefik/dynamic: the cert users really get, its end date and whether it verifies. A TLS handshake runs no middleware, so wake-gated routes never wake beefy/tower.
  domains        RDAP (no account, no paid API) for the domains (kind = \"domain\") in the due-dates file: registration end, status. .ch RDAP has no end date: a date set there wins, else the next registration anniversary (a .ch registration runs in whole years from it, so an active domain is paid at least until then).
                 Also resolves the DDNS hostnames (kind = \"ddns\") and compares them with the WAN address (Cloudflare's /cdn-cgi/trace).
  subscriptions  subscriptions, domains with a date set by hand and DDNS deadlines from Due-Dates' due-dates.json.
  indexers       the audiobook indexer bar's usage.json (Audiobook-Requests).
A failed source leaves its old file in place; each file carries its own timestamp for the staleness alerts.
Usage: status-exporter certs|domains|subscriptions|indexers [...]
Environment: TEXTFILE_DIR, TRAEFIK_DYNAMIC, TRAEFIK_ADDR, DUE_DATES_TOML, DUE_DATES_JSON, ABR_USAGE";

const MODES: [&str; 4] = ["certs", "domains", "subscriptions", "indexers"];

fn path(key: &str, default: &str) -> PathBuf {
    env::var_os(key).map_or_else(|| default.into(), PathBuf::from)
}

fn run(mode: &str) -> common::Res<i32> {
    let textfiles = path("TEXTFILE_DIR", "/var/lib/node-exporter/textfile");
    let now = jiff::Timestamp::now();
    match mode {
        "certs" => certs::run(
            &path(
                "TRAEFIK_DYNAMIC",
                "/home/pi/Projects/Docker/Traefik/traefik/dynamic",
            ),
            &env::var("TRAEFIK_ADDR").unwrap_or_else(|_| "127.0.0.1".into()),
            &textfiles,
            now.as_second(),
        ),
        "domains" => domains::run(
            &path("DUE_DATES_TOML", "/var/lib/due-dates/due-dates.toml"),
            &textfiles,
            now,
        ),
        "subscriptions" => local::run_subscriptions(
            &path("DUE_DATES_JSON", "/var/lib/due-dates/due-dates.json"),
            &textfiles,
        ),
        _ => local::run_indexers(
            &path("ABR_USAGE", "/var/lib/abr-bar/usage.json"),
            &textfiles,
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| !MODES.contains(&a.as_str())) {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let mut rc = 0;
    for a in &args {
        match run(a) {
            Ok(code) => rc |= code,
            Err(e) => {
                eprintln!("status-exporter: {a}: {e}");
                rc = 1;
            }
        }
    }
    ExitCode::from(rc as u8)
}
