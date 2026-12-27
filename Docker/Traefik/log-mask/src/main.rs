use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "traefik-log-mask: masks API keys (every router) and ids and search text of the AI routers in Traefik's access log, in place (file size never changes)

Usage:
  traefik-log-mask run [--dir DIR] [--state FILE] [--min-age SECS]
      live access.log: lines that existed at the previous run, at least --min-age seconds ago; rotated plain files: all lines once older than --min-age
      defaults: --dir /home/pi/Projects/Docker/Traefik/traefik/logs --state /var/lib/traefik-log-mask/state --min-age 240
  traefik-log-mask filter      stdin -> stdout, every AI line masked (for .gz files: zcat | filter | gzip)
  traefik-log-mask -h|--help

Masked on every router: ApiKey= / api_key= / X-Emby-Token= / X-MediaBrowser-Token= values -> [key]. Routers ai@file and ai-*@file also: UUIDs -> [id], q= values -> [removed], id= of /api/v1/models/model/profile/image -> [model]"; // leak-check: ok

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("run") => {
            let mut dir = PathBuf::from("/home/pi/Projects/Docker/Traefik/traefik/logs");
            let mut state = PathBuf::from("/var/lib/traefik-log-mask/state");
            let mut min_age = 240u64;
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                let v = it.next();
                match (a.as_str(), v) {
                    ("--dir", Some(v)) => dir = v.into(),
                    ("--state", Some(v)) => state = v.into(),
                    ("--min-age", Some(v)) if v.parse::<u64>().is_ok() => min_age = v.parse().unwrap(),
                    _ => {
                        eprintln!("unknown or incomplete option: {a}\nnext: traefik-log-mask --help");
                        return ExitCode::from(2);
                    }
                }
            }
            match traefik_log_mask::run(&dir, &state, min_age) {
                Ok(n) => {
                    println!("masked {n} lines\nnext: journalctl -u traefik-log-mask -n 5");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}\nnext: systemctl status traefik-log-mask.service");
                    ExitCode::FAILURE
                }
            }
        }
        Some("filter") => match traefik_log_mask::filter(io::stdin().lock(), io::stdout().lock()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        Some("-h" | "--help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{HELP}");
            ExitCode::from(2)
        }
    }
}
