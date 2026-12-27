use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;
use std::time::{Duration, SystemTime};

const MODEL_IMAGE: &[u8] = b"/api/v1/models/model/profile/image";

fn is_ai_router(line: &[u8]) -> bool {
    let parts: Vec<&[u8]> = line.split(|&b| b == b'"').collect();
    if parts.len() < 5 {
        return false;
    }
    let r = parts[parts.len() - 4];
    r == b"ai@file" || (r.starts_with(b"ai-") && r.ends_with(b"@file"))
}

fn is_uuid(w: &[u8]) -> bool {
    w.len() == 36
        && w.iter().enumerate().all(|(i, &b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn mask_query(line: &[u8], q_repl: &[u8], model_repl: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if line[i] != b'?' {
            out.push(line[i]);
            i += 1;
            continue;
        }
        let start = line[..i].iter().rposition(|&b| b == b' ' || b == b'"').map_or(0, |p| p + 1);
        let model_path = line[start..i].ends_with(MODEL_IMAGE);
        out.push(b'?');
        i += 1;
        let end = line[i..].iter().position(|&b| b == b' ' || b == b'"' || b == b'#').map_or(line.len(), |p| i + p);
        for (n, param) in line[i..end].split(|&b| b == b'&').enumerate() {
            if n > 0 {
                out.push(b'&');
            }
            match param.iter().position(|&b| b == b'=') {
                Some(eq) if eq + 1 < param.len() && (&param[..eq] == b"q" || (model_path && &param[..eq] == b"id")) => {
                    out.extend_from_slice(&param[..=eq]);
                    out.extend_from_slice(if &param[..eq] == b"q" { q_repl } else { model_repl });
                }
                _ => out.extend_from_slice(param),
            }
        }
        i = end;
    }
    out
}

const KEY_PARAMS: [&[u8]; 4] = [b"apikey", b"api_key", b"x-emby-token", b"x-mediabrowser-token"];

fn is_key_param(name: &[u8]) -> bool {
    KEY_PARAMS.iter().any(|k| name.eq_ignore_ascii_case(k))
}

fn mask_keys(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        let b = line[i];
        out.push(b);
        i += 1;
        if b != b'?' && b != b'&' {
            continue;
        }
        let eq = match line[i..].iter().position(|&c| matches!(c, b'=' | b'&' | b' ' | b'"' | b'#')) {
            Some(p) if line[i + p] == b'=' => i + p,
            _ => continue,
        };
        if !is_key_param(&line[i..eq]) {
            continue;
        }
        let end = line[eq + 1..].iter().position(|&c| matches!(c, b'&' | b' ' | b'"' | b'#')).map_or(line.len(), |p| eq + 1 + p);
        out.extend_from_slice(&line[i..=eq]);
        if end > eq + 1 {
            out.extend_from_slice(b"[key]");
        }
        i = end;
    }
    out
}

fn mask_uuids(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if i + 36 <= line.len() && is_uuid(&line[i..i + 36]) {
            out.extend_from_slice(b"[id]");
            i += 36;
        } else {
            out.push(line[i]);
            i += 1;
        }
    }
    out
}

fn core(line: &[u8], q_repl: &[u8], model_repl: &[u8]) -> Vec<u8> {
    mask_keys(&mask_uuids(&mask_query(line, q_repl, model_repl)))
}

/// Masked line padded with spaces to the original length, or None when nothing changes.
pub fn mask_line(line: &[u8]) -> Option<Vec<u8>> {
    let ai = is_ai_router(line);
    let mut m = if ai { core(line, b"[removed]", b"[model]") } else { mask_keys(line) };
    if ai && m.len() > line.len() {
        m = core(line, b"", b"");
    }
    if m.len() > line.len() {
        return None;
    }
    m.resize(line.len(), b' ');
    (m != line).then_some(m)
}

pub fn mask_unpadded(line: &[u8]) -> Vec<u8> {
    if is_ai_router(line) { core(line, b"[removed]", b"[model]") } else { mask_keys(line) }
}

/// Masks complete lines in the first `limit` bytes in place; the file size never changes, so appends and tailing readers are unaffected.
pub fn mask_file(path: &Path, limit: u64) -> io::Result<usize> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    let len = limit.min(f.metadata()?.len());
    let mut buf = Vec::with_capacity(len as usize);
    (&f).take(len).read_to_end(&mut buf)?;
    let mut n = 0;
    let mut off = 0usize;
    while let Some(p) = buf[off..].iter().position(|&b| b == b'\n') {
        let line = &buf[off..off + p];
        if let Some(m) = mask_line(line) {
            f.write_all_at(&m, off as u64)?;
            n += 1;
        }
        off += p + 1;
    }
    Ok(n)
}

fn read_state(state: &Path) -> Option<(u64, u64)> {
    let s = fs::read_to_string(state).ok()?;
    let mut it = s.split_whitespace().map(|x| x.parse::<u64>().ok());
    Some((it.next()??, it.next()??))
}

/// Live `access.log`: lines that already existed at the previous run, at least `min_age_secs` ago. Rotated plain files (`access.log-*`, not `.gz`): all lines once older than `min_age_secs`.
pub fn run(dir: &Path, state: &Path, min_age_secs: u64) -> io::Result<usize> {
    let mut n = 0;
    let now = SystemTime::now();
    let min_age = Duration::from_secs(min_age_secs);
    let live = dir.join("access.log");
    let state_age = fs::metadata(state).and_then(|m| m.modified()).map(|t| now.duration_since(t).unwrap_or(Duration::ZERO));
    if let Ok(meta) = fs::metadata(&live)
        && !matches!(state_age, Ok(a) if a < min_age)
    {
        if let Some((ino, size)) = read_state(state)
            && ino == meta.ino()
            && size <= meta.len()
        {
            n += mask_file(&live, size)?;
        }
        let tmp = state.with_extension("tmp");
        fs::write(&tmp, format!("{} {}\n", meta.ino(), meta.len()))?;
        fs::rename(&tmp, state)?;
    }
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("access.log-") || name.ends_with(".gz") {
            continue;
        }
        let meta = e.metadata()?;
        let age = now.duration_since(meta.modified()?).unwrap_or(Duration::ZERO);
        if meta.is_file() && age >= min_age {
            n += mask_file(&e.path(), u64::MAX)?;
        }
    }
    Ok(n)
}

pub fn filter(input: impl io::BufRead, mut out: impl io::Write) -> io::Result<()> {
    for line in input.split(b'\n') {
        out.write_all(&mask_unpadded(&line?))?;
        out.write_all(b"\n")?;
    }
    out.flush()
}


#[cfg(test)]
mod tests {
    use super::*;

    const AI: &str = r#"192.0.2.7 - - [16/Dec/2026:20:01:02 +0000] "GET /api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view HTTP/2.0" 200 42 "-" "-" 1 "ai-direct@file" "https://192.168.1.196:3443" 3ms"#;

    fn s(b: &[u8]) -> String {
        String::from_utf8(b.to_vec()).unwrap()
    }

    #[test]
    fn uuid_in_path_becomes_id_and_length_is_kept() {
        let out = mask_line(AI.as_bytes()).expect("changed");
        assert_eq!(out.len(), AI.len());
        let t = s(&out);
        assert!(t.trim_end().ends_with("3ms"));
        assert!(t.contains("GET /api/v1/chats/[id]/view HTTP/2.0"));
        assert!(!t.contains("0b1c2d3e"));
    }

    #[test]
    fn other_routers_untouched() {
        let l = AI.replace("ai-direct@file", "jellyfin@file");
        assert_eq!(mask_line(l.as_bytes()), None);
        let l = AI.replace("ai-direct@file", "main@file");
        assert_eq!(mask_line(l.as_bytes()), None);
    }

    #[test]
    fn all_ai_routers_count() {
        for r in ["ai@file", "ai-status@file", "ai-direct-status@file", "ai-api@file", "ai-wake@file"] {
            let l = AI.replace("ai-direct@file", r);
            assert!(mask_line(l.as_bytes()).is_some(), "{r}");
        }
    }

    #[test]
    fn several_uuids_folder_file_user() {
        let l = AI.replace(
            "/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view",
            "/api/v1/users/AAAAAAAA-4f50-6172-8394-a5b6c7d8e9f0/profile/image?x=0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f1",
        );
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains("/api/v1/users/[id]/profile/image?x=[id] "));
    }

    #[test]
    fn q_value_removed_other_params_kept() {
        let l = AI.replace(
            "/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view",
            "/?models=qwen4-35b-a3b&q=how%20do%20I%20treat%20a%20rash&web-search=true",
        );
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains("GET /?models=qwen4-35b-a3b&q=[removed]&web-search=true HTTP/2.0"));
        assert_eq!(t.len(), l.len());
    }

    #[test]
    fn short_q_that_does_not_fit_is_emptied() {
        let l = AI.replace("/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view", "/?q=hi");
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains("GET /?q= HTTP/2.0"));
        assert_eq!(t.len(), l.len());
    }

    #[test]
    fn model_id_in_profile_image() {
        let l = AI.replace(
            "/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view",
            "/api/v1/models/model/profile/image?id=qwen4-35b-a3b-uncensored&lang=en-GB&v=1797428913",
        );
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains("/api/v1/models/model/profile/image?id=[model]&lang=en-GB&v=1797428913 HTTP"));
    }

    #[test]
    fn id_param_elsewhere_kept() {
        let l = AI.replace("/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view", "/api/v1/chats/?page=1&id=abc");
        assert_eq!(mask_line(l.as_bytes()), None);
    }

    #[test]
    fn idempotent() {
        let once = mask_line(AI.as_bytes()).unwrap();
        assert_eq!(mask_line(&once), None);
        let l = AI.replace("/api/v1/chats/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0/view", "/?q=hi");
        let once = mask_line(l.as_bytes()).unwrap();
        assert_eq!(mask_line(&once), None);
    }

    #[test]
    fn referer_is_masked_too() {
        let l = AI.replace(r#""-" "-" 1"#, r#""https://ai.example/c/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0?q=secret" "-" 1"#);
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains(r#""https://ai.example/c/[id]?q=[removed]""#));
    }

    #[test]
    fn unpadded_filter_mode() {
        let t = s(&mask_unpadded(AI.as_bytes()));
        assert!(t.ends_with("3ms"));
        assert!(t.len() < AI.len());
        let other = AI.replace("ai-direct@file", "wiki@file");
        assert_eq!(mask_line(other.as_bytes()), None);
        assert_eq!(mask_unpadded(other.as_bytes()), other.as_bytes());
    }

    const JF: &str = r#"192.0.2.8 - - [27/Dec/2026:06:56:41 +0000] "GET /Videos/11112222333344445555666677778888/stream?MediaSourceId=11112222333344445555666677778888&ApiKey=0000aaaa1111bbbb2222cccc3333dddd&Static=false HTTP/2.0" 403 0 "-" "-" 1 "jellyfin-converted-download-block@file" "-" 0ms"#; // leak-check: ok

    #[test]
    fn api_key_masked_on_any_router_length_kept() { // leak-check: ok
        let out = mask_line(JF.as_bytes()).expect("changed");
        assert_eq!(out.len(), JF.len());
        let t = s(&out);
        assert!(t.contains("&ApiKey=[key]&Static=false HTTP/2.0")); // leak-check: ok
        assert!(!t.contains("0000aaaa1111")); // leak-check: ok
        assert!(t.contains("/Videos/11112222333344445555666677778888/stream?MediaSourceId=11112222333344445555666677778888&"));
    }

    #[test]
    fn token_param_spellings() {
        for k in ["api_key", "apikey", "APIKEY", "X-Emby-Token", "X-MediaBrowser-Token"] { // leak-check: ok
            let l = JF.replace("ApiKey=", &format!("{k}=")); // leak-check: ok
            let t = s(&mask_line(l.as_bytes()).expect(k));
            assert!(t.contains(&format!("{k}=[key]&")), "{k}");
        }
    }

    #[test]
    fn api_key_in_referer_masked() { // leak-check: ok
        let l = JF.replace(r#""-" "-" 1"#, r#""https://jf.example/web/?api_key=deadbeefdeadbeefdeadbeefdeadbeef" "-" 1"#); // leak-check: ok
        let t = s(&mask_line(l.as_bytes()).unwrap());
        assert!(t.contains(r#""https://jf.example/web/?api_key=[key]""#)); // leak-check: ok
    }

    #[test]
    fn api_key_masking_idempotent_and_filter_mode() { // leak-check: ok
        let once = mask_line(JF.as_bytes()).unwrap();
        assert_eq!(mask_line(&once), None);
        let t = s(&mask_unpadded(JF.as_bytes()));
        assert!(t.contains("ApiKey=[key]&") && t.ends_with("0ms")); // leak-check: ok
    }

    #[test]
    fn non_ai_lines_keep_uuids_and_q() {
        let l = JF.replace("&ApiKey=0000aaaa1111bbbb2222cccc3333dddd", "&q=hello&id=0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0"); // leak-check: ok
        assert_eq!(mask_line(l.as_bytes()), None);
    }
}
