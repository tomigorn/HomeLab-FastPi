use jiff::Timestamp;
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use subscription_alerts::{notify_digest, run, send_oob, test_message, zurich_today};

const HERE: &str = "/home/pi/Projects/Docker/_global/scripts";

fn env_or(key: &str, default: &str) -> PathBuf {
    env::var(key).unwrap_or_else(|_| default.to_string()).into()
}

fn main() -> ExitCode {
    let oob = env_or("SUBSCRIPTION_ALERTS_OOB", &format!("{HERE}/oob-alert.sh"));
    let notify = env_or("SUBSCRIPTION_ALERTS_NOTIFY", &format!("{HERE}/notify.sh"));
    let args: Vec<String> = env::args().skip(1).collect();
    if args == ["--test"] {
        return match send_oob(&oob, &test_message()) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("subscription-alerts: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let state_dir = env_or("STATE_DIRECTORY", "/var/lib/subscription-alerts");
    let due_json = env_or("DUE_DATES_JSON", "/var/lib/due-dates/due-dates.json");
    let now = Timestamp::now();
    let secs = now.as_second() as f64 + f64::from(now.subsec_nanosecond()) / 1e9;
    let code = run(
        &state_dir,
        &due_json,
        &mut |m| send_oob(&oob, m),
        zurich_today(now),
        secs,
        &mut |t| notify_digest(&notify, t),
    );
    ExitCode::from(code as u8)
}
