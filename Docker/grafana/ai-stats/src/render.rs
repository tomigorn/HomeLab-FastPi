//! Pure transforms from ai-server's answers to textfile lines. Every line carries scope="ai" (the label prom-label-proxy enforces for the AI org in Grafana).

/// Model ids from the router's /models with loaded = true/false.
pub fn models(json: &str) -> Option<Vec<(String, bool)>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let list = v.get("data")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|m| {
                let id = m.get("id")?.as_str()?.to_string();
                let loaded = m.pointer("/status/value").and_then(|s| s.as_str()) == Some("loaded");
                Some((id, loaded))
            })
            .collect(),
    )
}

pub fn esc(v: &str) -> String {
    v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// `name{a="b",…} value` split into name, labels and value; None for comments and anything malformed.
fn parse(line: &str) -> Option<(&str, Vec<(&str, &str)>, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (series, value) = line.rsplit_once(' ')?;
    value.parse::<f64>().ok().filter(|f| f.is_finite())?;
    let (name, labels) = match series.split_once('{') {
        Some((n, rest)) => (n, rest.strip_suffix('}')?),
        None => (series, ""),
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':') {
        return None;
    }
    let mut out = Vec::new();
    for pair in labels.split(',').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=')?;
        let v = v.strip_prefix('"')?.strip_suffix('"')?;
        if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || v.contains(['"', '\\']) {
            return None;
        }
        out.push((k, v));
    }
    Some((name, out, value))
}

fn line(name: &str, labels: &[(&str, &str)], value: &str) -> String {
    let mut l = String::from("scope=\"ai\"");
    for (k, v) in labels {
        l.push_str(&format!(",{k}=\"{}\"", esc(v)));
    }
    format!("{name}{{{l}}} {value}")
}

/// One model's llama-server metrics: `llamacpp:x` becomes `llamacpp_x{scope="ai",model=…}`.
pub fn llama_lines(text: &str, model: &str) -> Vec<String> {
    text.lines()
        .filter_map(parse)
        .filter_map(|(name, labels, value)| {
            let short = name.strip_prefix("llamacpp:")?;
            let mut all = vec![("model", model)];
            all.extend(labels);
            Some(line(&format!("llamacpp_{short}"), &all, value))
        })
        .collect()
}

/// dcgm-exporter lines, only DCGM_FI_DEV_* with the labels gpu and modelName (the rest is noise: uuid, container hostname).
pub fn dcgm_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(parse)
        .filter(|(name, _, _)| name.starts_with("DCGM_FI_DEV_"))
        .map(|(name, labels, value)| {
            let keep: Vec<_> = labels.into_iter().filter(|(k, _)| matches!(*k, "gpu" | "modelName")).collect();
            line(name, &keep, value)
        })
        .collect()
}

/// `_value` of the last data row of an InfluxDB annotated-less CSV answer.
pub fn influx_last(csv: &str) -> Option<f64> {
    let mut rows = csv.lines().map(str::trim).filter(|l| !l.is_empty());
    let header: Vec<&str> = rows.next()?.split(',').collect();
    let col = header.iter().position(|h| *h == "_value")?;
    rows.filter_map(|r| r.split(',').nth(col)?.parse::<f64>().ok()).last()
}

/// Web-VPN status (ai-server :9401/status, incl. the YaCy index) as metrics; no answer = status_up 0. Paused = no tunnel key on fastpi (waiting for the owner's key): a known state, not an outage.
/// Value of `key` in a dotenv text (`KEY=value` lines); None when missing or empty.
pub fn env_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

pub fn webvpn_lines(status: Option<&str>, home_ip: Option<&str>, paused: bool) -> Vec<String> {
    let m = |name: &str, v: bool| format!("ai_webvpn_{name}{{scope=\"ai\"}} {}", v as u8);
    let mut out = vec![m("paused", paused)];
    let Some(v) = status.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()).filter(|v| v.is_object()) else {
        out.push(m("status_up", false));
        return out;
    };
    let exit = v["exit_ip"].as_str().unwrap_or("");
    out.push(m("status_up", true));
    out.push(m("tunnel_up", v["tunnel"].as_bool().unwrap_or(false) && !exit.is_empty()));
    out.push(m("searxng_up", v["searxng"].as_bool().unwrap_or(false)));
    if let (false, Some(home)) = (exit.is_empty(), home_ip) {
        out.push(m("exit_is_home", exit == home));
    }
    // Own YaCy index (since 2026-12-14): reachable, documents, local crawler queue and pause
    if let Some(y) = v["yacy"].as_object() {
        out.push(m("yacy_up", y.get("up").and_then(|u| u.as_bool()).unwrap_or(false)));
        for key in ["docs", "crawl_queue"] {
            if let Some(n) = y.get(key).and_then(|n| n.as_u64()) {
                out.push(format!("ai_webvpn_yacy_{key}{{scope=\"ai\"}} {n}"));
            }
        }
        if let Some(p) = y.get("crawl_paused").and_then(|p| p.as_bool()) {
            out.push(m("yacy_crawl_paused", p));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODELS: &str = r#"{"data":[{"id":"qwen4-35b-a3b","status":{"value":"loaded","args":["--x"]}},{"id":"qwen4-35b-a3b-uncensored","status":{"value":"unloaded"}},{"id":"bad\"id","status":{"value":"loading"}}]}"#;

    #[test]
    fn models_with_state() {
        assert_eq!(
            models(MODELS).unwrap(),
            vec![
                ("qwen4-35b-a3b".to_string(), true),
                ("qwen4-35b-a3b-uncensored".to_string(), false),
                ("bad\"id".to_string(), false),
            ]
        );
        assert!(models("not json").is_none());
    }

    #[test]
    fn llama_renamed_and_labelled() {
        let text = "# HELP llamacpp:prompt_tokens_total x\n# TYPE llamacpp:prompt_tokens_total counter\nllamacpp:prompt_tokens_total 47744\nllamacpp:predicted_tokens_seconds 38.08\nllamacpp:spec_decode_num_accepted_tokens_per_pos_total{position=\"0\"} 91\n";
        assert_eq!(
            llama_lines(text, "qwen4-35b-a3b"),
            vec![
                "llamacpp_prompt_tokens_total{scope=\"ai\",model=\"qwen4-35b-a3b\"} 47744",
                "llamacpp_predicted_tokens_seconds{scope=\"ai\",model=\"qwen4-35b-a3b\"} 38.08",
                "llamacpp_spec_decode_num_accepted_tokens_per_pos_total{scope=\"ai\",model=\"qwen4-35b-a3b\",position=\"0\"} 91",
            ]
        );
    }

    #[test]
    fn llama_drops_foreign_and_bad_lines() {
        let text = "other_metric 1\nllamacpp:x NaNish\nllamacpp:y{a=\"b\" 1\nllamacpp:ok 2\n";
        assert_eq!(llama_lines(text, "m"), vec!["llamacpp_ok{scope=\"ai\",model=\"m\"} 2"]);
    }

    #[test]
    fn model_label_escaped() {
        assert_eq!(llama_lines("llamacpp:a 1", "x\"y\\z"), vec!["llamacpp_a{scope=\"ai\",model=\"x\\\"y\\\\z\"} 1"]);
    }

    #[test]
    fn dcgm_keeps_gpu_and_model_name() {
        let text = "# HELP DCGM_FI_DEV_FB_USED x\nDCGM_FI_DEV_FB_USED{gpu=\"0\",UUID=\"GPU-b0\",pci_bus_id=\"00:02\",device=\"nvidia0\",modelName=\"NVIDIA GeForce RTX 3060\",hostname=\"d0ed\"} 11134\nDCGM_FI_DEV_POWER_USAGE{gpu=\"0\",modelName=\"NVIDIA GeForce RTX 3060\"} 84.493\nfoo 1\n";
        assert_eq!(
            dcgm_lines(text),
            vec![
                "DCGM_FI_DEV_FB_USED{scope=\"ai\",gpu=\"0\",modelName=\"NVIDIA GeForce RTX 3060\"} 11134",
                "DCGM_FI_DEV_POWER_USAGE{scope=\"ai\",gpu=\"0\",modelName=\"NVIDIA GeForce RTX 3060\"} 84.493",
            ]
        );
    }

    #[test]
    fn influx_csv_last_value() {
        let csv = ",result,table,_time,_value\r\n,_result,0,2026-12-14T07:58:33Z,231.4\r\n\r\n";
        assert_eq!(influx_last(csv), Some(231.4));
        assert_eq!(influx_last(",result,table,_time,_value\r\n"), None);
        assert_eq!(influx_last(""), None);
    }

    #[test]
    fn env_value_reads_a_dotenv_key() {
        let t = "# HOME_DDNS=old\nNOIP_HOSTNAMES=a,b\nHOME_DDNS=home.example.net\n";
        assert_eq!(env_value(t, "HOME_DDNS").as_deref(), Some("home.example.net"));
        assert_eq!(env_value("HOME_DDNS=\n", "HOME_DDNS"), None);
        assert_eq!(env_value("HOME_DDNS_X=a\n", "HOME_DDNS"), None);
    }

    #[test]
    fn webvpn_up_with_vpn_exit() {
        let s = r#"{"exit_ip":"79.135.104.15","searxng":true,"tunnel":true}"#;
        assert_eq!(
            webvpn_lines(Some(s), Some("203.0.113.7"), false),
            vec![
                "ai_webvpn_paused{scope=\"ai\"} 0",
                "ai_webvpn_status_up{scope=\"ai\"} 1",
                "ai_webvpn_tunnel_up{scope=\"ai\"} 1",
                "ai_webvpn_searxng_up{scope=\"ai\"} 1",
                "ai_webvpn_exit_is_home{scope=\"ai\"} 0",
            ]
        );
    }

    #[test]
    fn webvpn_exit_on_home_ip_is_flagged() {
        let s = r#"{"exit_ip":"203.0.113.7","searxng":true,"tunnel":true}"#;
        assert!(webvpn_lines(Some(s), Some("203.0.113.7"), false).contains(&"ai_webvpn_exit_is_home{scope=\"ai\"} 1".to_string()));
    }

    #[test]
    fn webvpn_tunnel_without_exit_ip_is_down() {
        let s = r#"{"exit_ip":"","searxng":false,"tunnel":true}"#;
        let l = webvpn_lines(Some(s), Some("203.0.113.7"), false);
        assert!(l.contains(&"ai_webvpn_tunnel_up{scope=\"ai\"} 0".to_string()));
        assert!(l.contains(&"ai_webvpn_searxng_up{scope=\"ai\"} 0".to_string()));
        assert!(!l.iter().any(|x| x.starts_with("ai_webvpn_exit_is_home")));
    }

    #[test]
    fn webvpn_no_answer_or_garbage_only_status_down() {
        let want = vec!["ai_webvpn_paused{scope=\"ai\"} 1".to_string(), "ai_webvpn_status_up{scope=\"ai\"} 0".to_string()];
        assert_eq!(webvpn_lines(None, None, true), want);
        assert_eq!(webvpn_lines(Some("<html>"), None, true), want);
    }

    #[test]
    fn webvpn_yacy_index_and_crawler() {
        let s = r#"{"exit_ip":"79.135.104.15","searxng":true,"tunnel":true,"yacy":{"up":true,"docs":1234,"crawl_queue":17,"crawl_paused":false}}"#;
        let l = webvpn_lines(Some(s), None, false);
        for want in ["ai_webvpn_yacy_up{scope=\"ai\"} 1", "ai_webvpn_yacy_docs{scope=\"ai\"} 1234", "ai_webvpn_yacy_crawl_queue{scope=\"ai\"} 17", "ai_webvpn_yacy_crawl_paused{scope=\"ai\"} 0"] {
            assert!(l.contains(&want.to_string()), "{want} missing in {l:?}");
        }
    }

    #[test]
    fn webvpn_yacy_down_or_absent() {
        let down = r#"{"exit_ip":"","searxng":true,"tunnel":true,"yacy":{"up":false}}"#;
        let l = webvpn_lines(Some(down), None, false);
        assert!(l.contains(&"ai_webvpn_yacy_up{scope=\"ai\"} 0".to_string()));
        assert!(!l.iter().any(|x| x.starts_with("ai_webvpn_yacy_docs")));
        let old = r#"{"exit_ip":"","searxng":true,"tunnel":true}"#;
        assert!(!webvpn_lines(Some(old), None, false).iter().any(|x| x.starts_with("ai_webvpn_yacy")));
    }

    #[test]
    fn webvpn_unknown_home_ip_gives_no_home_verdict() {
        let s = r#"{"exit_ip":"79.135.104.15","searxng":true,"tunnel":true}"#;
        assert!(!webvpn_lines(Some(s), None, false).iter().any(|x| x.starts_with("ai_webvpn_exit_is_home")));
    }
}
