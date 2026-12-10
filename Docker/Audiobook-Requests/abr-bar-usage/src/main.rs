//! Requests bar above ABR: writes $STATE_DIRECTORY/usage.json (README "Requests bar"). Run by systemd/abr-bar-usage.timer.
//! Env: BAR_CONFIG, STATE_DIRECTORY, CREDENTIALS_DIRECTORY (prowlarr-config.xml, qbit-pass), BAR_PROWLARR_URL, BAR_QBIT_URL, BAR_QBIT_USER, BAR_DUE_DATES.

use abr_bar_usage::client::{prowlarr, qbit};
use abr_bar_usage::config::load_config;
use abr_bar_usage::run::{Sources, run};
use abr_bar_usage::storage::Fs;
use abr_bar_usage::subs::due_subscriptions;
use jiff::Timestamp;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const CONFIG: &str = "/home/pi/Projects/Docker/Audiobook-Requests/abr-bar/limits.toml";
const DUE_JSON: &str = "/var/lib/due-dates/due-dates.json";

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

fn main() -> ExitCode {
    if std::env::args()
        .nth(1)
        .is_some_and(|a| a == "-h" || a == "--help")
    {
        println!(
            "Usage: abr-bar-usage\nWrites usage.json for the requests bar above ABR into $STATE_DIRECTORY (default /var/lib/abr-bar); run by abr-bar-usage.timer."
        );
        return ExitCode::SUCCESS;
    }
    let result = (|| {
        let cfg = load_config(Path::new(&env("BAR_CONFIG", CONFIG)))?;
        let state = PathBuf::from(env("STATE_DIRECTORY", "/var/lib/abr-bar"));
        let creds = PathBuf::from(env("CREDENTIALS_DIRECTORY", ""));
        let mut api = prowlarr(
            creds.join("prowlarr-config.xml"),
            env("BAR_PROWLARR_URL", "http://10.24.32.2:9697"),
        );
        let mut qb = qbit(
            creds.join("qbit-pass"),
            env("BAR_QBIT_URL", "http://10.24.25.2:8080"),
            env("BAR_QBIT_USER", "admin"),
        );
        let now =
            Timestamp::from_second(Timestamp::now().as_second()).map_err(|e| e.to_string())?;
        let due = due_subscriptions(Path::new(&env("BAR_DUE_DATES", DUE_JSON)));
        run(
            &cfg,
            Sources {
                api: &mut api,
                qbit: Some(&mut qb),
                fs: Fs::real(),
                due,
            },
            &state.join("usage.json"),
            now,
        )
    })();
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("abr-bar-usage: {e}");
            ExitCode::FAILURE
        }
    }
}
