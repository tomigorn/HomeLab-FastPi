use std::fs;
use std::io::Write;
use std::path::PathBuf;
use traefik_log_mask::{mask_file, run};

const AI: &str = r#"192.0.2.7 - - [16/Dec/2026:20:01:02 +0000] "GET /api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0 HTTP/2.0" 200 42 "-" "-" 1 "ai@file" "https://192.168.1.196:3443" 3ms"#;
const OTHER: &str = r#"192.0.2.8 - - [16/Dec/2026:20:01:03 +0000] "GET /0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0 HTTP/2.0" 200 42 "-" "-" 2 "wiki@file" "http://wiki" 1ms"#;

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tlm-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn file_keeps_size_and_only_touches_ai_lines_below_limit() {
    let d = tmpdir("file");
    let p = d.join("access.log");
    let body = format!("{AI}\n{OTHER}\n{AI}\n");
    fs::write(&p, &body).unwrap();
    let limit = (AI.len() + 1 + OTHER.len() + 1) as u64;
    assert_eq!(mask_file(&p, limit).unwrap(), 1);
    let after = fs::read_to_string(&p).unwrap();
    assert_eq!(after.len(), body.len());
    let lines: Vec<&str> = after.lines().collect();
    assert!(lines[0].contains("/api/v1/chats/[id] HTTP"));
    assert_eq!(lines[1], OTHER);
    assert_eq!(lines[2], AI);
}

#[test]
fn partial_last_line_is_never_touched() {
    let d = tmpdir("partial");
    let p = d.join("access.log");
    fs::write(&p, AI).unwrap();
    assert_eq!(mask_file(&p, AI.len() as u64).unwrap(), 0);
    assert_eq!(fs::read_to_string(&p).unwrap(), AI);
}

#[test]
fn appends_during_mask_survive() {
    let d = tmpdir("append");
    let p = d.join("access.log");
    fs::write(&p, format!("{AI}\n")).unwrap();
    let mut w = fs::OpenOptions::new().append(true).open(&p).unwrap();
    let n = mask_file(&p, (AI.len() + 1) as u64).unwrap();
    writeln!(w, "{OTHER}").unwrap();
    assert_eq!(n, 1);
    let after = fs::read_to_string(&p).unwrap();
    assert!(after.ends_with(&format!("{OTHER}\n")));
}

#[test]
fn run_masks_live_file_only_up_to_previous_run_and_rotated_files() {
    let d = tmpdir("run");
    let logs = d.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let live = logs.join("access.log");
    let rot = logs.join("access.log-20261216");
    let gz = logs.join("access.log-20261215.gz");
    let state = d.join("state");
    fs::write(&live, format!("{AI}\n")).unwrap();
    fs::write(&rot, format!("{AI}\n")).unwrap();
    fs::write(&gz, b"\x1f\x8bnot-text").unwrap();

    // first run: no state yet, live file untouched; rotated file older than 0 s is done
    assert_eq!(run(&logs, &state, 0).unwrap(), 1);
    assert_eq!(fs::read_to_string(&live).unwrap(), format!("{AI}\n"));
    assert!(fs::read_to_string(&rot).unwrap().contains("[id]"));
    assert_eq!(fs::read(&gz).unwrap(), b"\x1f\x8bnot-text");

    // a line appended after the first run waits for the next one
    let mut w = fs::OpenOptions::new().append(true).open(&live).unwrap();
    writeln!(w, "{AI}").unwrap();
    assert_eq!(run(&logs, &state, 0).unwrap(), 1);
    let l: Vec<String> = fs::read_to_string(&live).unwrap().lines().map(String::from).collect();
    assert!(l[0].contains("[id]"));
    assert_eq!(l[1], AI);
    assert_eq!(run(&logs, &state, 0).unwrap(), 1);
    assert!(fs::read_to_string(&live).unwrap().lines().all(|x| x.contains("[id]")));
}

#[test]
fn run_skips_young_rotated_files_and_resets_on_new_inode() {
    let d = tmpdir("young");
    let logs = d.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let live = logs.join("access.log");
    let rot = logs.join("access.log-20261216");
    let state = d.join("state");
    fs::write(&live, format!("{AI}\n")).unwrap();
    fs::write(&rot, format!("{AI}\n")).unwrap();
    assert_eq!(run(&logs, &state, 3600).unwrap(), 0);
    assert_eq!(fs::read_to_string(&rot).unwrap(), format!("{AI}\n"));
    // rotation: a new file under the same name starts over, nothing of it is masked yet
    let new = logs.join("access.log.new");
    fs::write(&new, format!("{AI}\n{AI}\n")).unwrap();
    fs::rename(&live, logs.join("access.log-20261217")).unwrap();
    fs::rename(&new, &live).unwrap();
    age(&state, 3601);
    assert_eq!(run(&logs, &state, 3600).unwrap(), 0);
    age(&state, 3601);
    assert_eq!(run(&logs, &state, 3600).unwrap(), 2);
}

fn age(p: &std::path::Path, secs: u64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(secs);
    fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
}

#[test]
fn live_lines_wait_for_min_age_since_previous_run() {
    let d = tmpdir("minage");
    let logs = d.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let live = logs.join("access.log");
    let state = d.join("state");
    fs::write(&live, format!("{AI}\n")).unwrap();
    assert_eq!(run(&logs, &state, 300).unwrap(), 0);
    assert_eq!(run(&logs, &state, 300).unwrap(), 0);
    assert_eq!(fs::read_to_string(&live).unwrap(), format!("{AI}\n"));
    age(&state, 301);
    assert_eq!(run(&logs, &state, 300).unwrap(), 1);
}
