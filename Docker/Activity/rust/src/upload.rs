//! fastpi's measured internet upload: the Prometheus text file the weekly speedtest timer writes (`Server/speedtest/`), mounted read-only.

use std::path::Path;

use serde::Serialize;

/// The file is two lines; anything larger is not ours.
pub const MAX_BYTES: u64 = 4 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Upload {
    pub kbps: u64,
    /// when it was measured
    pub at: i64,
}

/// None = no plausible upload in it.
pub fn parse(body: &[u8]) -> Option<Upload> {
    let text = std::str::from_utf8(body).ok()?;
    let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' ')?.trim().parse::<i64>().ok());
    let kbps = value("fastpi_speedtest_upload_kbps").filter(|k| (1..=MAX_KBPS).contains(k))?;
    let at = value("fastpi_speedtest_timestamp_seconds").filter(|t| *t > 0)?;
    Some(Upload { kbps: kbps as u64, at })
}

/// 50 Gbit/s: more than any line here.
const MAX_KBPS: i64 = 50_000_000;

/// None while the file is missing (never measured); Err for a file that cannot be read.
pub fn read(path: &Path) -> Result<Option<Upload>, String> {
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

    const FILE: &str = "# HELP fastpi_speedtest_upload_kbps Internet upload measured by Ookla speedtest.\n# TYPE fastpi_speedtest_upload_kbps gauge\nfastpi_speedtest_upload_kbps 48213\nfastpi_speedtest_timestamp_seconds 1796500000\n";

    #[test]
    fn the_upload_file_gives_the_upload_and_when() {
        assert_eq!(parse(FILE.as_bytes()), Some(Upload { kbps: 48_213, at: 1_796_500_000 }));
    }

    #[test]
    fn broken_or_partial_files_are_no_upload() {
        assert_eq!(parse(b""), None);
        assert_eq!(parse(b"fastpi_speedtest_upload_kbps 48213\n"), None, "no time: not trusted");
        assert_eq!(parse(b"fastpi_speedtest_timestamp_seconds 1796500000\n"), None);
        assert_eq!(parse(b"fastpi_speedtest_upload_kbps 0\nfastpi_speedtest_timestamp_seconds 1796500000\n"), None, "0 = a failed run");
        assert_eq!(parse(b"fastpi_speedtest_upload_kbps -5\nfastpi_speedtest_timestamp_seconds 1796500000\n"), None);
        assert_eq!(parse(b"fastpi_speedtest_upload_kbps 4.8e4\nfastpi_speedtest_timestamp_seconds 1796500000\n"), None, "whole kbit/s only");
        assert_eq!(parse(b"fastpi_speedtest_upload_kbps 99000000\nfastpi_speedtest_timestamp_seconds 1796500000\n"), None, "over 50 Gbit/s: not a measurement");
        assert_eq!(parse(&[0xff, 0xfe]), None);
    }

    #[test]
    fn a_missing_file_is_not_measured_yet_and_a_huge_one_is_refused() {
        let dir = std::env::temp_dir().join(format!("activity-upload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir.join("missing.prom")), Ok(None));
        let p = dir.join("upload.prom");
        std::fs::write(&p, FILE).unwrap();
        assert_eq!(read(&p), Ok(Some(Upload { kbps: 48_213, at: 1_796_500_000 })));
        std::fs::write(&p, "#".repeat(MAX_BYTES as usize + 1)).unwrap();
        assert!(read(&p).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
