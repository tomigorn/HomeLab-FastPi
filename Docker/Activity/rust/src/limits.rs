//! beefy's measured transcode limits: the Prometheus text file beefy's monthly measurement writes (beefy repo `Docker/Jellyfin/transcode-limits/`), pulled to fastpi by `beefy-idle-pull`.

use std::path::Path;

use crate::state::{Limit, Limits, Part};

/// The file is a few hundred bytes; anything larger is not ours.
pub const MAX_BYTES: u64 = 16 * 1024;

/// The limits per part; None = no part measured (or not our file).
pub fn parse(body: &[u8]) -> Option<Limits> {
    let text = std::str::from_utf8(body).ok()?;
    let mut streams: Vec<(Part, u32)> = Vec::new();
    let mut capped: Vec<Part> = Vec::new();
    let mut measured: Option<i64> = None;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let Some((name, rest)) = line.split_once("{part=\"") else { continue };
        let Some((label, value)) = rest.split_once("\"} ") else { continue };
        let part = match label {
            "4k" => Part::Uhd,
            "hdr" => Part::Hdr,
            "subtitles" => Part::Subtitles,
            "audio" => Part::Audio,
            _ => continue,
        };
        let Ok(v) = value.trim().parse::<i64>() else { continue };
        match name {
            "beefy_transcode_limit_streams" if (0..=MAX_STREAMS).contains(&v) => streams.push((part, v as u32)),
            "beefy_transcode_limit_capped" if v == 1 => capped.push(part),
            "beefy_transcode_limit_measured_timestamp_seconds" if v > 0 => measured = measured.max(Some(v)),
            _ => {}
        }
    }
    let parts: Vec<(Part, Limit)> = Part::ALL
        .iter()
        .filter_map(|p| streams.iter().find(|(q, _)| q == p).map(|&(_, n)| (*p, Limit { n, capped: capped.contains(p) })))
        .collect();
    (!parts.is_empty()).then_some(Limits { parts, measured })
}

/// More streams at once than any measurement steps to.
const MAX_STREAMS: i64 = 1000;

/// None while the file is missing (never measured); Err for a file that cannot be read.
pub fn read(path: &Path) -> Result<Option<Limits>, String> {
    use std::io::Read;
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut body = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut body).map_err(|e| e.to_string())?;
    if body.len() as u64 > MAX_BYTES {
        return Err(format!("larger than {MAX_BYTES} bytes"));
    }
    Ok(parse(&body))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = include_str!("../fixtures/transcode-limits.prom");

    #[test]
    fn the_limits_file_gives_one_limit_per_measured_part() {
        let l = parse(FILE.as_bytes()).unwrap();
        assert_eq!(
            l.parts,
            vec![(Part::Uhd, Limit { n: 3, capped: false }), (Part::Hdr, Limit { n: 2, capped: false }), (Part::Subtitles, Limit { n: 5, capped: false }), (Part::Audio, Limit { n: 16, capped: true })]
        );
        assert_eq!(l.measured, Some(1_796_300_000), "the newest part's measurement");
        assert_eq!(l.get(Part::Hdr), Some(Limit { n: 2, capped: false }));
    }

    #[test]
    fn unknown_or_broken_lines_are_skipped_and_an_empty_file_is_no_limits() {
        let body = "# comment\nbeefy_transcode_limit_streams{part=\"hdr\"} 2\nbeefy_transcode_limit_streams{part=\"8k\"} 1\nbeefy_transcode_limit_streams{part=\"audio\"} -1\nbeefy_transcode_limit_streams{part=\"4k\"} 2.5\nbeefy_transcode_limit_streams{part=\"subtitles\"} NaN\nbeefy_transcode_limit_streams{part=\"subtitles\"\nother_metric{part=\"4k\"} 9\n";
        let l = parse(body.as_bytes()).unwrap();
        assert_eq!(l.parts, vec![(Part::Hdr, Limit { n: 2, capped: false })], "only whole numbers for the four parts");
        assert_eq!(l.measured, None);
        assert_eq!(parse(b"beefy_transcode_limit_run_timestamp_seconds 1\n"), None, "a run that measured nothing yet: not measured");
        assert_eq!(parse(b""), None);
        assert_eq!(parse(b"beefy_transcode_limit_streams{part=\"hdr\"} 100000\n"), None, "no plausible limit");
    }

    #[test]
    fn a_missing_file_is_not_measured_yet_and_a_huge_one_is_refused() {
        let dir = std::env::temp_dir().join(format!("activity-limits-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir.join("missing.prom")), Ok(None));
        let p = dir.join("limits.prom");
        std::fs::write(&p, FILE).unwrap();
        assert_eq!(read(&p).unwrap().unwrap().parts.len(), 4);
        std::fs::write(&p, "#".repeat(MAX_BYTES as usize + 1)).unwrap();
        assert!(read(&p).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
