//! The most common transcode kind over the last 30 days, from Prometheus (README "Headroom"): asked through Traefik's internal route, which allows only this one query.

use serde::Deserialize;

use crate::state::Part;

/// Samples over 30 days per transcode reason and per stream group; one sample = one stream for one scrape.
pub const QUERY: &str = r#"sum by (reason, quality, mode) (sum_over_time({__name__=~"activity_transcode_reasons|activity_streams"}[30d]))"#;
/// At most this often, and only from a poll (someone is viewing).
pub const EVERY: i64 = 3600;
pub const LIMIT: usize = 64 << 10;

pub fn path() -> String {
    format!("/api/v1/query?query={}", encode(QUERY))
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
struct Answer {
    status: String,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    result: Vec<Series>,
}

#[derive(Deserialize)]
struct Series {
    #[serde(default)]
    metric: Labels,
    value: (f64, String),
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Labels {
    reason: Option<String>,
    quality: Option<String>,
    mode: Option<String>,
}

/// 4K: video transcodes of a 4K picture; HDR: tone-mapping; subtitles: burn-ins. Audio only is left out. None = no transcode in 30 days.
pub fn parse(body: &[u8]) -> Result<Option<Part>, String> {
    let a: Answer = serde_json::from_slice(body).map_err(|_| "unreadable answer".to_string())?;
    if a.status != "success" {
        return Err(format!("status {}", a.status));
    }
    let mut counts = [(Part::Uhd, 0.0), (Part::Hdr, 0.0), (Part::Subtitles, 0.0)];
    for s in &a.data.result {
        let m = &s.metric;
        let part = match (m.reason.as_deref(), m.quality.as_deref(), m.mode.as_deref()) {
            (Some("HDR tone-mapping"), _, _) => Part::Hdr,
            (Some("subtitles"), _, _) => Part::Subtitles,
            (None, Some(q), Some("transcode")) if q.starts_with("4K") => Part::Uhd,
            _ => continue,
        };
        let n: f64 = s.value.1.parse().unwrap_or(0.0);
        if n.is_finite() && n > 0.0 {
            if let Some(c) = counts.iter_mut().find(|(p, _)| *p == part) {
                c.1 += n;
            }
        }
    }
    // the first of equal counts wins: 4K, HDR, subtitles is heaviest first
    let best = counts.iter().fold(None, |best: Option<(Part, f64)>, &(p, n)| if n > 0.0 && best.is_none_or(|(_, b)| n > b) { Some((p, n)) } else { best });
    Ok(best.map(|(p, _)| p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(result: &str) -> Vec<u8> {
        format!(r#"{{"status":"success","data":{{"resultType":"vector","result":[{result}]}}}}"#).into_bytes()
    }
    fn row(labels: &str, n: u32) -> String {
        format!(r#"{{"metric":{{{labels}}},"value":[1796500000.1,"{n}"]}}"#)
    }

    #[test]
    fn the_path_carries_exactly_the_query() {
        let p = path();
        let q = p.strip_prefix("/api/v1/query?query=").unwrap();
        assert!(q.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%".contains(&b)), "{q}");
        let decoded: Vec<u8> = {
            let b = q.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' {
                    out.push(u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap(), 16).unwrap());
                    i += 3;
                } else {
                    out.push(b[i]);
                    i += 1;
                }
            }
            out
        };
        assert_eq!(String::from_utf8(decoded).unwrap(), QUERY);
    }

    #[test]
    fn the_most_common_kind_wins_and_audio_only_is_left_out() {
        let today = [
            row(r#""mode":"transcode","quality":"4K HDR""#, 123),
            row(r#""mode":"transcode (audio)","quality":"4K HDR""#, 28),
            row(r#""mode":"direct play","quality":"4K HDR""#, 900),
            row(r#""mode":"transcode","quality":"1080p SDR""#, 31),
            row(r#""reason":"HDR tone-mapping""#, 28),
            row(r#""reason":"audio""#, 185),
            row(r#""reason":"subtitles""#, 139),
            row(r#""reason":"video codec""#, 10),
        ]
        .join(",");
        assert_eq!(parse(&answer(&today)), Ok(Some(Part::Subtitles)), "the real counts of 2026-12-04: audio (185) would win if counted");
        let fourk = [row(r#""mode":"transcode","quality":"4K SDR""#, 50), row(r#""mode":"transcode","quality":"4K HDR""#, 50), row(r#""reason":"subtitles""#, 99)].join(",");
        assert_eq!(parse(&answer(&fourk)), Ok(Some(Part::Uhd)), "both 4K qualities add up");
        let hdr = [row(r#""reason":"HDR tone-mapping""#, 40), row(r#""reason":"subtitles""#, 39)].join(",");
        assert_eq!(parse(&answer(&hdr)), Ok(Some(Part::Hdr)));
        let tie = [row(r#""reason":"HDR tone-mapping""#, 40), row(r#""reason":"subtitles""#, 40)].join(",");
        assert_eq!(parse(&answer(&tie)), Ok(Some(Part::Hdr)), "a tie: the heavier kind (lower limit)");
    }

    #[test]
    fn no_transcodes_or_a_bad_answer() {
        assert_eq!(parse(&answer("")), Ok(None), "no transcode in 30 days");
        assert_eq!(parse(&answer(&row(r#""reason":"audio""#, 5))), Ok(None), "audio only does not count");
        assert!(parse(br#"{"status":"error","errorType":"bad_data","error":"x"}"#).is_err());
        assert!(parse(b"<html>").is_err());
        assert!(parse(&answer(&row(r#""reason":"subtitles""#, 0).replace("\"0\"", "\"NaN\""))).is_ok(), "NaN counts as nothing");
    }
}
