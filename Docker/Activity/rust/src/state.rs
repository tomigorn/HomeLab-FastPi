//! Category values, the anonymous snapshot of beefy, the staleness rule and the view the page reads.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// beefy data counts only while the last successful poll is younger than this.
pub const STALE_AFTER: i64 = 90;
/// After the Waker turns up, failures are not reported for this long: Jellyfin and the arrs start after sshd.
pub const WARM_UP: i64 = 90;
pub const SNAPSHOT_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Movie,
    Episode,
    Anime,
    Audiobook,
    Music,
    #[serde(rename = "Live TV")]
    LiveTv,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Quality {
    #[serde(rename = "4K HDR")]
    Uhd4kHdr,
    #[serde(rename = "4K SDR")]
    Uhd4kSdr,
    #[serde(rename = "1080p HDR")]
    Fhd1080Hdr,
    #[serde(rename = "1080p SDR")]
    Fhd1080Sdr,
    #[serde(rename = "720p")]
    Hd720,
    #[serde(rename = "SD")]
    Sd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Mode {
    #[serde(rename = "direct play")]
    DirectPlay,
    #[serde(rename = "direct stream")]
    DirectStream,
    #[serde(rename = "transcode")]
    Transcode,
    #[serde(rename = "transcode (audio)")]
    TranscodeAudio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DlState {
    #[serde(rename = "downloading")]
    Downloading,
    #[serde(rename = "importing")]
    Importing,
    /// waiting to start: the client's queue, or a delay profile holding the release back
    #[serde(rename = "queued")]
    Queued,
    /// the client reports a warning (stalled, no connections) or is unavailable
    #[serde(rename = "stalled")]
    Stalled,
    /// paused in the client, not by the night rules
    #[serde(rename = "paused")]
    Paused,
    #[serde(rename = "waiting for night")]
    WaitingNight,
    #[serde(rename = "waiting for release")]
    WaitingRelease,
    #[serde(rename = "problem")]
    Problem,
}

/// Why a stream transcodes, grouped from Jellyfin's TranscodeReasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Reason {
    #[serde(rename = "video codec")]
    VideoCodec,
    #[serde(rename = "container")]
    Container,
    /// subtitles burned into the picture
    #[serde(rename = "subtitles")]
    Subtitles,
    #[serde(rename = "HDR tone-mapping")]
    HdrToneMap,
    #[serde(rename = "bitrate limit")]
    Bitrate,
    #[serde(rename = "audio")]
    Audio,
    #[serde(rename = "other")]
    Other,
}

/// The video encoder of a transcode: Jellyfin's HardwareAccelerationType (the server's encoding setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Accel {
    #[serde(rename = "QSV")]
    Qsv,
    #[serde(rename = "VA-API")]
    Vaapi,
    #[serde(rename = "hardware")]
    OtherHardware,
    #[serde(rename = "software")]
    Software,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Reason::VideoCodec => "video codec",
            Reason::Container => "container",
            Reason::Subtitles => "subtitles",
            Reason::HdrToneMap => "HDR tone-mapping",
            Reason::Bitrate => "bitrate limit",
            Reason::Audio => "audio",
            Reason::Other => "other",
        }
    }
}

impl Accel {
    pub fn label(self) -> &'static str {
        match self {
            Accel::Qsv => "QSV",
            Accel::Vaapi => "VA-API",
            Accel::OtherHardware => "hardware",
            Accel::Software => "software",
        }
    }
}

impl Quality {
    /// Resolution bucket from the frame size (height, or width for letterboxed films) plus dynamic range.
    pub fn from_frame(height: u32, width: u32, hdr: bool) -> Option<Quality> {
        if height == 0 && width == 0 {
            return None;
        }
        let q = if height >= 2000 || width >= 3800 {
            if hdr { Quality::Uhd4kHdr } else { Quality::Uhd4kSdr }
        } else if height >= 1000 || width >= 1900 {
            if hdr { Quality::Fhd1080Hdr } else { Quality::Fhd1080Sdr }
        } else if height >= 700 || width >= 1260 {
            Quality::Hd720
        } else {
            Quality::Sd
        };
        Some(q)
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Uhd4kHdr => "4K HDR",
            Quality::Uhd4kSdr => "4K SDR",
            Quality::Fhd1080Hdr => "1080p HDR",
            Quality::Fhd1080Sdr => "1080p SDR",
            Quality::Hd720 => "720p",
            Quality::Sd => "SD",
        }
    }
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Movie => "Movie",
            Kind::Episode => "Episode",
            Kind::Anime => "Anime",
            Kind::Audiobook => "Audiobook",
            Kind::Music => "Music",
            Kind::LiveTv => "Live TV",
            Kind::Other => "Other",
        }
    }
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::DirectPlay => "direct play",
            Mode::DirectStream => "direct stream",
            Mode::Transcode => "transcode",
            Mode::TranscodeAudio => "transcode (audio)",
        }
    }
}

impl DlState {
    pub fn label(self) -> &'static str {
        match self {
            DlState::Downloading => "downloading",
            DlState::Importing => "importing",
            DlState::Queued => "queued",
            DlState::Stalled => "stalled",
            DlState::Paused => "paused",
            DlState::WaitingNight => "waiting for night",
            DlState::WaitingRelease => "waiting for release",
            DlState::Problem => "problem",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    pub kind: Kind,
    pub quality: Option<Quality>,
    pub mode: Mode,
    pub paused: bool,
    pub n: u32,
    /// video transcodes only
    pub accel: Option<Accel>,
    /// transcodes only, sorted, no duplicates
    pub reasons: Vec<Reason>,
    /// transcodes only: 4K, HDR, subtitles, audio, always in this order
    #[serde(default)]
    pub marks: Vec<Mark>,
    /// the lowest measured limit among the marks that force the transcode (filled from the limits file in the view)
    #[serde(default)]
    pub limit: Option<StreamLimit>,
    /// what is playing, for admins only (README "Titles"); never stored, logged or in the metrics
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// The four parts of a stream that can force a transcode, each with its own measured limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Part {
    #[serde(rename = "4K")]
    Uhd,
    #[serde(rename = "HDR")]
    Hdr,
    #[serde(rename = "subtitles")]
    Subtitles,
    #[serde(rename = "audio")]
    Audio,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Uhd, Part::Hdr, Part::Subtitles, Part::Audio];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MarkState {
    /// this part makes Jellyfin transcode
    #[serde(rename = "forces")]
    Forces,
    /// the part is there and plays as it is
    #[serde(rename = "ok")]
    Ok,
    /// the stream has no such part (not 4K, not HDR, no subtitles on, no audio)
    #[serde(rename = "n/a")]
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub part: Part,
    pub state: MarkState,
    /// streams of this kind beefy takes at once (None = not measured yet)
    #[serde(default)]
    pub limit: Option<Limit>,
}

/// A measured limit: `n` streams at once; `capped` = the run stopped at its highest step with every copy still fast enough (at least n).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub n: u32,
    pub capped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamLimit {
    pub n: u32,
    pub capped: bool,
    pub part: Part,
}

/// beefy's measured transcode limits (the limits file, pulled from beefy); a part not measured yet is missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    pub parts: Vec<(Part, Limit)>,
    /// the newest measurement of any part
    pub measured: Option<i64>,
}

impl Limits {
    pub fn get(&self, part: Part) -> Option<Limit> {
        self.parts.iter().find(|(p, _)| *p == part).map(|(_, l)| *l)
    }
}

/// Over all playing Jellyfin sessions, counts only: addresses and user ids are dropped right after counting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WatchSummary {
    /// sum over the streams not paused (None = no bitrate known)
    pub bitrate_kbps: Option<u64>,
    /// client address private (home, VPN) or public
    pub lan: u32,
    pub remote: u32,
    /// distinct users
    pub people: u32,
    /// bitrate sum of the remote streams not paused, transcodes included: what goes out through the internet upload (None = none known)
    pub remote_kbps: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub state: DlState,
    pub kind: Kind,
    pub quality: Option<Quality>,
    pub items: u32,
    pub seasons: u32,
    pub episodes: u32,
    /// the longest time left of the row's downloads, seconds (None = none known)
    #[serde(default)]
    pub eta: Option<u64>,
    /// download size still to fetch, bytes (each download once)
    #[serde(default)]
    pub left: Option<u64>,
}

/// beefy's load, averaged over the idle watcher's last cycle (`/beefy/resources.json`); numbers only, None = not reported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resources {
    /// when beefy wrote them
    pub updated: i64,
    /// whole host, and Jellyfin's share of the whole host (its container, transcodes included)
    pub cpu_pct: Option<f64>,
    pub jellyfin_cpu_pct: Option<f64>,
    /// the busiest engine of the iGPU (QSV)
    pub gpu_pct: Option<f64>,
    pub mem_used_bytes: Option<u64>,
    pub mem_total_bytes: Option<u64>,
    pub jellyfin_mem_bytes: Option<u64>,
    /// everything beefy's NIC sends, kbit/s
    pub up_kbps: Option<u64>,
    /// the download containers (SABnzbd, qBittorrent, their VPN): CPU share of the host, memory
    #[serde(default)]
    pub dl_cpu_pct: Option<f64>,
    #[serde(default)]
    pub dl_mem_bytes: Option<u64>,
    /// what the VPN tunnel receives (both download clients), kbit/s
    #[serde(default)]
    pub dl_down_kbps: Option<u64>,
    /// writes to the data disks, kbit/s
    #[serde(default)]
    pub disk_write_kbps: Option<u64>,
    /// SABnzbd post-processing, from its running unrar/7-Zip/par2
    #[serde(default)]
    pub sab_post: Option<SabPost>,
    /// summed over every stream ffmpeg (matched to a session or not): CPU share of the host, iGPU engine busy
    #[serde(default)]
    pub streams_cpu_pct: Option<f64>,
    #[serde(default)]
    pub streams_gpu_pct: Option<f64>,
    /// Jellyfin's background ffmpeg/ffprobe jobs by kind (from their arguments)
    #[serde(default)]
    pub background: Vec<TaskLoad>,
    /// busy % of each logical CPU
    #[serde(default)]
    pub cores_pct: Vec<f64>,
    #[serde(default)]
    pub swap_used_bytes: Option<u64>,
    #[serde(default)]
    pub swap_total_bytes: Option<u64>,
    /// everything beefy's NIC receives, kbit/s
    #[serde(default)]
    pub down_kbps: Option<u64>,
    /// the pool's data disks: SSD 1, SSD 2, HDD 1…
    #[serde(default)]
    pub disks: Vec<DiskLoad>,
    /// the watcher's last cycles (one point per minute), oldest first
    #[serde(default)]
    pub hist: History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiskKind {
    Ssd,
    Hdd,
    Disk,
}

/// One data disk: load over the last cycle and space against its limit (never planned to 100 %).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskLoad {
    pub kind: DiskKind,
    /// number within its kind
    pub n: u8,
    /// share of the time the disk was busy (Task Manager's active time)
    pub busy_pct: Option<f64>,
    pub read_kbps: Option<u64>,
    pub write_kbps: Option<u64>,
    /// a parked HDD, known without touching it
    pub asleep: bool,
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    /// used % where the bar turns yellow (mover), orange, and the disk counts as full
    pub yellow_pct: Option<f64>,
    pub orange_pct: Option<f64>,
    pub limit_pct: Option<f64>,
    pub busy_hist: Vec<Option<f64>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub cpu_pct: Vec<Option<f64>>,
    pub mem_pct: Vec<Option<f64>>,
    pub gpu_pct: Vec<Option<f64>>,
    pub down_kbps: Vec<Option<u64>>,
    pub up_kbps: Vec<Option<u64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    #[serde(rename = "preview images")]
    PreviewImages,
    #[serde(rename = "chapter images")]
    ChapterImages,
    #[serde(rename = "intro/credits detection")]
    IntroDetection,
    #[serde(rename = "keyframe extraction")]
    Keyframes,
    #[serde(rename = "media probing")]
    Probing,
    #[serde(rename = "other ffmpeg")]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskLoad {
    pub task: Task,
    pub cpu_pct: Option<f64>,
    pub gpu_pct: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SabPost {
    #[serde(rename = "unpacking")]
    Unpacking,
    #[serde(rename = "verifying")]
    Verifying,
}

/// One playing Jellyfin session, anonymous: its category, and only what was measured for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamLoad {
    pub kind: Kind,
    pub quality: Option<Quality>,
    pub mode: Mode,
    pub paused: bool,
    /// its ffmpeg (transcode or remux) as a share of beefy's CPU; None = no ffmpeg measured for it (direct play, or not matched)
    pub cpu_pct: Option<f64>,
    /// the busiest iGPU engine its ffmpeg used
    pub gpu_pct: Option<f64>,
    /// the stream's bitrate (Jellyfin), not measured traffic; None while paused
    pub kbps: Option<u64>,
}

/// Audiobookshelf's play method of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ListenMode {
    #[serde(rename = "direct play")]
    DirectPlay,
    #[serde(rename = "direct stream")]
    DirectStream,
    #[serde(rename = "transcode")]
    Transcode,
    #[serde(rename = "local")]
    Local,
    #[serde(rename = "other")]
    Other,
}

/// A fastpi container group's load from Telegraf (InfluxDB): CPU share of fastpi, memory, traffic; None = not reported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Load {
    pub cpu_pct: Option<f64>,
    pub mem_bytes: Option<u64>,
    pub up_kbps: Option<u64>,
    pub down_kbps: Option<u64>,
}

/// Audiobookshelf and the mouse download stack (its VPN, qBittorrent, SABnzbd) on fastpi, and fastpi as a whole.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FastpiLoad {
    pub audiobookshelf: Option<Load>,
    pub downloads: Option<Load>,
    pub host: Option<Host>,
}

/// fastpi from Telegraf's system inputs: CPU (all, per core), RAM, swap, its disks; None = not reported.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Host {
    pub cpu_pct: Option<f64>,
    pub cores_pct: Vec<f64>,
    pub mem_used_bytes: Option<u64>,
    pub mem_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
    pub swap_total_bytes: Option<u64>,
    /// the root SSD, then the download and the library HDD; a disk without figures is left out
    pub disks: Vec<Disk>,
}

/// One fastpi disk's space: `nvme`, `seagate-red` (downloads), `seagate-black` (library).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Disk {
    pub disk: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

/// The Jellyfin side of one successful poll of beefy, already aggregated: categories and counts only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamsPart {
    pub at: i64,
    pub streams: Vec<Stream>,
    /// the Sonarr series list was not available: anime counts as Episode
    #[serde(default)]
    pub series_unavailable: bool,
    #[serde(default)]
    pub summary: WatchSummary,
    /// None = the gate had no fresh figures
    #[serde(default)]
    pub resources: Option<Resources>,
    /// one per playing session
    #[serde(default)]
    pub loads: Vec<StreamLoad>,
}

/// What a downloads part may be missing: the series list (anime, series counts), the night list (night-held items look paused), or queue records beyond the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gaps {
    pub series_unavailable: bool,
    pub night_unavailable: bool,
    pub truncated: bool,
}

/// The queue side of one successful poll of beefy; kept on disk for "as of" after a restart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownloadsPart {
    pub at: i64,
    pub list: Vec<Download>,
    #[serde(default)]
    pub gaps: Gaps,
    /// night-waiting.json `low_tariff`: the night window (22:00–06:00, Sundays all day) is open
    #[serde(default)]
    pub night_open: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    v: u32,
    downloads: DownloadsPart,
}

/// last.json before the parts were split: one `at` for streams and downloads.
#[derive(Deserialize)]
struct SavedV1 {
    v: u32,
    at: i64,
    downloads: Vec<Download>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WakerState {
    Up,
    Down,
    /// a wake (or its recovery) is in progress: still off
    Waking,
    /// the last wake failed
    Broken,
    Unknown,
}

/// qBittorrent category abr torrents by state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Abr {
    pub downloading: u32,
    pub queued: u32,
    pub paused: u32,
    pub problem: u32,
    /// the longest finite ETA of the downloading ones, seconds
    pub eta: Option<u64>,
    /// download size still to fetch of the downloading ones, bytes
    pub left: u64,
}

/// fastpi-local audiobook figures; None = source unavailable.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Local {
    /// play method per listening ABS session
    pub listening: Option<Vec<ListenMode>>,
    /// the ABS display title of each of those sessions, same order (admins only)
    pub listening_titles: Vec<Option<String>>,
    pub abr: Option<Abr>,
    pub requests: Option<Requests>,
    pub load: Option<FastpiLoad>,
    /// beefy's measured transcode limits (None = no limits file yet)
    pub limits: Option<Limits>,
    /// the most common transcode kind over 30 days from Prometheus, audio only left out (None = unknown)
    pub usual: Option<Part>,
    /// fastpi's internet upload, measured weekly (None = not measured yet)
    pub upload: Option<crate::upload::Upload>,
}

/// Audiobook requests per book from the importer's `/counts`: requested without a download yet, and failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requests {
    pub open: u32,
    pub failed: u32,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Listening {
    pub sessions: u32,
    pub modes: Vec<ListenMode>,
    /// per session, same order as `modes` (admins only)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titles: Option<Vec<Option<String>>>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct View {
    pub now: i64,
    /// "up" | "asleep" | "waking" | "broken" (the last wake failed) | "unknown" (Waker /status)
    pub beefy: &'static str,
    /// "live" (fresh streams, Waker up) | "stale" (last known only) | "none" (never polled)
    pub beefy_data: &'static str,
    /// None = unavailable (awake without fresh data, wake failed, or Waker state unknown); empty while asleep or waking = nobody watching
    pub watching: Option<Vec<Stream>>,
    /// bitrate, LAN/remote and people of the live streams
    pub watching_summary: Option<WatchSummary>,
    /// beefy's CPU, GPU, RAM and upload, with the live streams only
    pub beefy_resources: Option<Resources>,
    /// one per playing session, with the live streams only
    pub stream_loads: Option<Vec<StreamLoad>>,
    /// None = never polled
    pub downloads: Option<Vec<Download>>,
    /// set when `downloads` is the last known state, not live
    pub downloads_as_of: Option<i64>,
    /// what the downloads may be missing (None = no downloads)
    pub downloads_gaps: Option<Gaps>,
    /// the night window was open at the last downloads poll (None = unknown)
    pub night_open: Option<bool>,
    /// the live streams were grouped without the Sonarr series list (anime shows as Episode)
    pub streams_series_unavailable: bool,
    pub listening: Option<Listening>,
    pub audiobook_downloads: Option<Abr>,
    pub audiobook_requests: Option<Requests>,
    /// Audiobookshelf and the mouse downloads on fastpi (None = InfluxDB unavailable)
    pub fastpi_load: Option<FastpiLoad>,
    /// when the last poll finished (None = no poll since the start)
    pub polled_at: Option<i64>,
    /// the Waker says up (past the warm-up) but the last poll got no sessions / no queues from the gate
    pub streams_failed: bool,
    pub downloads_failed: bool,
    /// beefy woke within the last WARM_UP seconds and has no live data yet: its services are still starting
    pub beefy_starting: bool,
    /// when beefy's transcode limits were last measured (None = never)
    pub limits_measured: Option<i64>,
    /// with the live streams only
    pub headroom: Option<Headroom>,
    /// fastpi's measured internet upload (None = not measured yet)
    pub upload: Option<crate::upload::Upload>,
}

/// How many more transcodes beefy takes now (README "Headroom"); shown to everyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Headroom {
    pub n: u32,
    /// a capped limit is involved (audio only: "24 or more"): N is at least this
    pub at_least: bool,
    /// nothing transcodes: the kind N is for, when Prometheus named the most common one (None = the subtitles fallback, or transcodes running)
    pub usual: Option<Part>,
}

/// Each running transcode with limit L takes 1/L of the GPU; N = floor((1 − Σ 1/L) × the lowest running L), never below 0.
/// A transcode's L: its lowest red mark, else the 4K limit (4K picture) or the subtitles limit. Nothing running: the limit of `usual`, else subtitles.
/// None while a limit it needs is not measured.
pub fn headroom(watching: &[Stream], limits: Option<&Limits>, usual: Option<Part>) -> Option<Headroom> {
    let limits = limits?;
    let mut running: Vec<Limit> = Vec::new();
    for w in watching.iter().filter(|w| !w.paused && matches!(w.mode, Mode::Transcode | Mode::TranscodeAudio)) {
        let l = match w.limit {
            Some(l) => Limit { n: l.n, capped: l.capped },
            None if matches!(w.quality, Some(Quality::Uhd4kHdr | Quality::Uhd4kSdr)) => limits.get(Part::Uhd)?,
            None => limits.get(Part::Subtitles)?,
        };
        running.extend(std::iter::repeat_n(l, w.n as usize));
    }
    let Some(lowest) = running.iter().map(|l| l.n).min() else {
        let l = limits.get(usual.unwrap_or(Part::Subtitles))?;
        return Some(Headroom { n: l.n, at_least: l.capped, usual });
    };
    let at_least = running.iter().any(|l| l.capped);
    if lowest == 0 {
        return Some(Headroom { n: 0, at_least, usual: None });
    }
    let used: f64 = running.iter().map(|l| 1.0 / f64::from(l.n)).sum();
    let n = (f64::from(lowest) * (1.0 - used) + 1e-9).floor().max(0.0) as u32;
    Some(Headroom { n, at_least, usual: None })
}

/// The marks' limits from the limits file, and the stream's limit: the lowest among the parts that force the transcode.
pub fn with_limits(s: &Stream, limits: Option<&Limits>) -> Stream {
    let marks: Vec<Mark> = s.marks.iter().map(|m| Mark { limit: limits.and_then(|l| l.get(m.part)), ..*m }).collect();
    let limit = marks
        .iter()
        .filter(|m| m.state == MarkState::Forces)
        .filter_map(|m| m.limit.map(|l| StreamLimit { n: l.n, capped: l.capped, part: m.part }))
        .min_by_key(|l| (l.n, l.capped));
    Stream { marks, limit, ..s.clone() }
}

impl View {
    /// The view for users: no title field anywhere, and the Watching rows merged back into their categories.
    pub fn for_user(self) -> View {
        let watching = self.watching.map(|ws| {
            let mut out: Vec<Stream> = Vec::new();
            for w in ws.into_iter().map(|w| Stream { title: None, ..w }) {
                match out.iter_mut().find(|o| Stream { n: w.n, ..(*o).clone() } == w) {
                    Some(o) => o.n += w.n,
                    None => out.push(w),
                }
            }
            out
        });
        let listening = self.listening.map(|l| Listening { titles: None, ..l });
        View { watching, listening, ..self }
    }
}

/// What the last poll left behind besides the data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Polled {
    pub at: Option<i64>,
    pub streams_failed: bool,
    pub downloads_failed: bool,
    /// when the Waker turned up after an observed sleep or wake (None = up since before the service saw it)
    pub up_since: Option<i64>,
}

/// Fresh = taken within STALE_AFTER and not in the future (a stepped clock never makes old data live).
fn fresh(now: i64, at: i64) -> bool {
    (0..STALE_AFTER).contains(&(now - at))
}

pub fn view(now: i64, streams: Option<&StreamsPart>, downloads: Option<&DownloadsPart>, waker: WakerState, local: &Local, polled: Polled) -> View {
    let up = waker == WakerState::Up;
    let live = up && streams.is_some_and(|s| fresh(now, s.at));
    let downloads_live = up && downloads.is_some_and(|d| fresh(now, d.at));
    let warming = up && polled.up_since.is_some_and(|t| (0..WARM_UP).contains(&(now - t)));
    let watching = match (live, waker) {
        (true, _) => streams.map(|s| s.streams.iter().map(|w| with_limits(w, local.limits.as_ref())).collect()),
        (false, WakerState::Down | WakerState::Waking) => Some(Vec::new()),
        _ => None,
    };
    let room = watching.as_deref().filter(|_| live).and_then(|ws| headroom(ws, local.limits.as_ref(), local.usual));
    View {
        now,
        beefy: match waker {
            WakerState::Up => "up",
            WakerState::Down => "asleep",
            WakerState::Waking => "waking",
            WakerState::Broken => "broken",
            WakerState::Unknown => "unknown",
        },
        beefy_data: if live { "live" } else if streams.is_some() || downloads.is_some() { "stale" } else { "none" },
        watching,
        watching_summary: streams.filter(|_| live).map(|s| s.summary),
        beefy_resources: streams.filter(|_| live).and_then(|s| s.resources.clone()),
        stream_loads: streams.filter(|_| live).map(|s| s.loads.clone()),
        downloads: downloads.map(|d| d.list.clone()),
        downloads_as_of: downloads.filter(|_| !downloads_live).map(|d| d.at),
        downloads_gaps: downloads.map(|d| d.gaps),
        night_open: downloads.and_then(|d| d.night_open),
        streams_series_unavailable: live && streams.is_some_and(|s| s.series_unavailable),
        listening: local.listening.as_ref().map(|m| Listening { sessions: m.len() as u32, modes: m.clone(), titles: Some((0..m.len()).map(|i| local.listening_titles.get(i).cloned().flatten()).collect()) }),
        audiobook_downloads: local.abr,
        audiobook_requests: local.requests,
        fastpi_load: local.load.clone(),
        polled_at: polled.at,
        streams_failed: up && !warming && polled.streams_failed,
        downloads_failed: up && !warming && polled.downloads_failed,
        beefy_starting: warming && !live,
        limits_measured: local.limits.as_ref().and_then(|l| l.measured),
        headroom: room,
        upload: local.upload,
    }
}

/// Last downloads from a previous run; anything unreadable, of another version or with unknown categories is ignored.
pub fn load(path: &Path) -> Option<DownloadsPart> {
    let raw = std::fs::read(path).ok()?;
    if let Ok(s) = serde_json::from_slice::<Saved>(&raw) {
        return (s.v == SNAPSHOT_VERSION).then_some(s.downloads);
    }
    let old: SavedV1 = serde_json::from_slice(&raw).ok()?;
    (old.v == 1).then_some(DownloadsPart { at: old.at, list: old.downloads, gaps: Gaps::default(), night_open: None })
}

/// Atomic write: temp file in the same directory, then rename.
pub fn save(path: &Path, downloads: &DownloadsPart) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec(&Saved { v: SNAPSHOT_VERSION, downloads: downloads.clone() }).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn streams_part(at: i64) -> StreamsPart {
        StreamsPart {
            at,
            series_unavailable: false,
            summary: WatchSummary { bitrate_kbps: Some(8000), lan: 1, remote: 0, people: 1, remote_kbps: None },
            resources: None,
            loads: vec![],
            streams: vec![Stream { kind: Kind::Episode, quality: Some(Quality::Fhd1080Sdr), mode: Mode::DirectPlay, paused: false, n: 1, accel: None, reasons: vec![], marks: vec![], limit: None, title: None }],
        }
    }
    pub fn downloads_part(at: i64) -> DownloadsPart {
        DownloadsPart { at, gaps: Gaps::default(), night_open: None, list: vec![Download { state: DlState::Downloading, kind: Kind::Movie, quality: Some(Quality::Uhd4kHdr), items: 1, seasons: 0, episodes: 0, eta: Some(600), left: Some(1_000_000) }] }
    }

    const NOW: i64 = 1_794_430_000;

    fn v(s: Option<i64>, d: Option<i64>, w: WakerState, p: Polled) -> View {
        view(NOW, s.map(streams_part).as_ref(), d.map(downloads_part).as_ref(), w, &Local::default(), p)
    }

    #[test]
    fn view_fresh_parts_and_waker_up_shows_streams() {
        let x = v(Some(NOW - 30), Some(NOW - 30), WakerState::Up, Polled::default());
        assert_eq!(x.beefy, "up");
        assert_eq!(x.beefy_data, "live");
        assert_eq!(x.watching, Some(streams_part(0).streams));
        assert_eq!(x.downloads, Some(downloads_part(0).list));
        assert_eq!(x.downloads_as_of, None);
    }

    #[test]
    fn a_failed_downloads_part_keeps_the_streams_live() {
        let p = Polled { at: Some(NOW - 5), downloads_failed: true, ..Polled::default() };
        let x = v(Some(NOW - 5), Some(NOW - 900), WakerState::Up, p);
        assert_eq!(x.beefy_data, "live");
        assert_eq!(x.watching, Some(streams_part(0).streams), "the streams do not depend on the queues");
        assert_eq!(x.downloads_as_of, Some(NOW - 900), "the downloads stay as last known");
        assert!(x.downloads_failed && !x.streams_failed);
        let p = Polled { at: Some(NOW - 5), streams_failed: true, ..Polled::default() };
        let x = v(Some(NOW - 900), Some(NOW - 5), WakerState::Up, p);
        assert_eq!(x.watching, None, "no fresh streams while awake = unavailable");
        assert_eq!(x.downloads_as_of, None, "the downloads are live");
        assert!(x.streams_failed && !x.downloads_failed);
    }

    #[test]
    fn view_old_parts_show_nobody_watching_and_downloads_as_of() {
        let x = v(Some(NOW - 600), Some(NOW - 600), WakerState::Down, Polled::default());
        assert_eq!(x.beefy, "asleep");
        assert_eq!(x.beefy_data, "stale");
        assert_eq!(x.watching, Some(vec![]));
        assert_eq!(x.downloads_as_of, Some(NOW - 600));
        let x = v(Some(NOW - 90), Some(NOW - 90), WakerState::Up, Polled::default());
        assert_eq!(x.beefy_data, "stale");
        assert_eq!(x.watching, None, "awake but no fresh data = unavailable, never old streams");
        assert_eq!(x.downloads_as_of, Some(NOW - 90));
    }

    #[test]
    fn a_future_dated_part_is_stale_not_live() {
        let x = v(Some(NOW + 600), Some(NOW + 600), WakerState::Up, Polled::default());
        assert_eq!(x.beefy_data, "stale", "clock skew: a snapshot from the future is never fresh");
        assert_eq!(x.watching, None);
        assert_eq!(x.downloads_as_of, Some(NOW + 600));
    }

    #[test]
    fn view_waker_down_ignores_fresh_streams() {
        let x = v(Some(NOW - 5), Some(NOW - 5), WakerState::Down, Polled::default());
        assert_eq!(x.watching, Some(vec![]));
        assert_eq!(x.downloads_as_of, Some(NOW - 5));
    }

    #[test]
    fn waking_and_broken_are_not_asleep() {
        let x = v(None, None, WakerState::Waking, Polled::default());
        assert_eq!(x.beefy, "waking");
        assert_eq!(x.watching, Some(vec![]), "still off while it wakes: nobody can be watching yet");
        let x = v(Some(NOW - 5), None, WakerState::Broken, Polled::default());
        assert_eq!(x.beefy, "broken");
        assert_eq!(x.watching, None, "a failed wake: state unknown");
    }

    #[test]
    fn view_waker_unknown_never_trusts_the_parts() {
        let x = v(Some(NOW - 10), Some(NOW - 10), WakerState::Unknown, Polled::default());
        assert_eq!(x.beefy, "unknown");
        assert_eq!(x.beefy_data, "stale", "only fresh streams with the Waker saying up are live");
        assert_eq!(x.watching, None);
        assert_eq!(x.downloads_as_of, Some(NOW - 10));
    }

    #[test]
    fn view_without_any_part_has_no_beefy_data() {
        let x = v(None, None, WakerState::Up, Polled::default());
        assert_eq!((x.beefy_data, x.watching, x.downloads, x.downloads_as_of), ("none", None, None, None));
        assert_eq!(v(None, None, WakerState::Down, Polled::default()).watching, Some(vec![]));
    }

    #[test]
    fn view_local_figures_or_unavailable() {
        let abr = Abr { downloading: 1, queued: 3, paused: 1, problem: 0, eta: Some(60), left: 5 };
        let load = FastpiLoad { audiobookshelf: Some(Load { cpu_pct: Some(0.4), mem_bytes: Some(45), up_kbps: Some(96), down_kbps: None }), downloads: None, host: None };
        let l = Local { listening: Some(vec![ListenMode::DirectPlay, ListenMode::Transcode]), abr: Some(abr), requests: Some(Requests { open: 2, failed: 1 }), load: Some(load.clone()), ..Local::default() };
        let x = view(NOW, None, None, WakerState::Down, &l, Polled::default());
        assert_eq!(x.listening, Some(Listening { sessions: 2, modes: vec![ListenMode::DirectPlay, ListenMode::Transcode], titles: Some(vec![None, None]) }));
        assert_eq!(x.audiobook_downloads, Some(abr));
        assert_eq!(x.audiobook_requests, Some(Requests { open: 2, failed: 1 }));
        assert_eq!(x.fastpi_load, Some(load), "fastpi figures do not depend on beefy");
        let j = serde_json::to_string(&x.for_user()).unwrap();
        assert!(j.contains(r#""listening":{"sessions":2,"modes":["direct play","transcode"]}"#), "{j}");
        assert!(j.contains(r#""fastpi_load":{"audiobookshelf":{"cpu_pct":0.4,"mem_bytes":45,"up_kbps":96,"down_kbps":null},"downloads":null,"host":null}"#), "{j}");
        let x = view(NOW, None, None, WakerState::Down, &Local::default(), Polled::default());
        assert_eq!((x.listening, x.audiobook_downloads, x.audiobook_requests, x.fastpi_load), (None, None, None, None));
    }

    #[test]
    fn gaps_in_the_downloads_are_shown() {
        let mut d = downloads_part(NOW - 5);
        d.gaps = Gaps { series_unavailable: true, night_unavailable: false, truncated: true };
        let x = view(NOW, None, Some(&d), WakerState::Up, &Local::default(), Polled::default());
        assert_eq!(x.downloads_gaps, Some(Gaps { series_unavailable: true, night_unavailable: false, truncated: true }));
        let j = serde_json::to_string(&x).unwrap();
        assert!(j.contains(r#""downloads_gaps":{"series_unavailable":true,"night_unavailable":false,"truncated":true}"#), "{j}");
        let x = view(NOW, Some(&StreamsPart { series_unavailable: true, ..streams_part(NOW - 5) }), None, WakerState::Up, &Local::default(), Polled::default());
        assert!(x.streams_series_unavailable, "anime cannot be told apart without the series list");
    }

    #[test]
    fn failures_are_reported_only_while_up_and_after_the_warm_up() {
        let failed = Polled { at: Some(NOW - 5), streams_failed: true, downloads_failed: true, up_since: None };
        let x = v(None, None, WakerState::Up, failed);
        assert_eq!((x.polled_at, x.streams_failed, x.downloads_failed, x.beefy_starting), (Some(NOW - 5), true, true, false));
        assert!(!v(None, None, WakerState::Down, failed).streams_failed, "asleep: the gate is not asked");
        assert!(!v(None, None, WakerState::Unknown, failed).downloads_failed);
        let woke = Polled { up_since: Some(NOW - 20), ..failed };
        let x = v(None, None, WakerState::Up, woke);
        assert_eq!((x.streams_failed, x.downloads_failed, x.beefy_starting), (false, false, true), "just woke: services still starting, no false alarm");
        let x = v(Some(NOW - 3), Some(NOW - 3), WakerState::Up, Polled { streams_failed: false, downloads_failed: false, ..woke });
        assert!(!x.beefy_starting, "live data: no longer starting");
        let x = v(None, None, WakerState::Up, Polled { up_since: Some(NOW - WARM_UP), ..failed });
        assert!(x.streams_failed && !x.beefy_starting, "after the warm-up a failure counts");
        let j = serde_json::to_string(&v(None, None, WakerState::Up, failed)).unwrap();
        assert!(j.contains(r#""polled_at":1794429995,"streams_failed":true,"downloads_failed":true,"beefy_starting":false"#), "{j}");
    }

    #[test]
    fn category_strings_are_exact() {
        let j = serde_json::to_string(&streams_part(1)).unwrap() + &serde_json::to_string(&downloads_part(1)).unwrap();
        assert!(j.contains(r#""kind":"Episode","quality":"1080p SDR","mode":"direct play""#), "{j}");
        assert!(j.contains(r#""state":"downloading","kind":"Movie","quality":"4K HDR""#), "{j}");
        for (m, s) in [(Mode::DirectStream, "direct stream"), (Mode::Transcode, "transcode"), (Mode::TranscodeAudio, "transcode (audio)")] {
            assert_eq!(serde_json::to_string(&m).unwrap(), format!("\"{s}\""));
            assert_eq!(m.label(), s);
        }
        for (d, s) in [
            (DlState::WaitingNight, "waiting for night"),
            (DlState::WaitingRelease, "waiting for release"),
            (DlState::Importing, "importing"),
            (DlState::Queued, "queued"),
            (DlState::Stalled, "stalled"),
            (DlState::Paused, "paused"),
            (DlState::Problem, "problem"),
        ] {
            assert_eq!(serde_json::to_string(&d).unwrap(), format!("\"{s}\""));
            assert_eq!(d.label(), s);
        }
    }

    #[test]
    fn the_watch_summary_comes_only_with_live_streams() {
        let x = v(Some(NOW - 5), None, WakerState::Up, Polled::default());
        assert_eq!(x.watching_summary, Some(WatchSummary { bitrate_kbps: Some(8000), lan: 1, remote: 0, people: 1, remote_kbps: None }));
        assert_eq!(v(Some(NOW - 5), None, WakerState::Down, Polled::default()).watching_summary, None);
        let j = serde_json::to_string(&streams_part(1)).unwrap();
        assert!(j.contains(r#""accel":null,"reasons":[]"#), "{j}");
        for (r, s) in [(Reason::VideoCodec, "video codec"), (Reason::Container, "container"), (Reason::Subtitles, "subtitles"), (Reason::HdrToneMap, "HDR tone-mapping"), (Reason::Bitrate, "bitrate limit"), (Reason::Audio, "audio"), (Reason::Other, "other")] {
            assert_eq!(serde_json::to_string(&r).unwrap(), format!("\"{s}\""));
        }
        for (a, s) in [(Accel::Qsv, "QSV"), (Accel::Vaapi, "VA-API"), (Accel::OtherHardware, "hardware"), (Accel::Software, "software")] {
            assert_eq!(serde_json::to_string(&a).unwrap(), format!("\"{s}\""));
        }
    }

    #[test]
    fn beefy_resources_come_only_with_live_streams() {
        let r = Resources {
            updated: NOW - 20, cpu_pct: Some(23.1), jellyfin_cpu_pct: Some(18.0), gpu_pct: Some(41.0), mem_used_bytes: Some(9), mem_total_bytes: Some(62), jellyfin_mem_bytes: Some(1), up_kbps: Some(27_013),
            dl_cpu_pct: Some(22.0), dl_mem_bytes: Some(11), dl_down_kbps: Some(432_000), disk_write_kbps: Some(960_000), sab_post: Some(SabPost::Unpacking),
            streams_cpu_pct: Some(2.5), streams_gpu_pct: Some(41.0), background: vec![TaskLoad { task: Task::PreviewImages, cpu_pct: Some(4.0), gpu_pct: None }],
            cores_pct: vec![50.0], swap_used_bytes: Some(3), swap_total_bytes: Some(8), down_kbps: Some(1_888),
            disks: vec![DiskLoad { kind: DiskKind::Hdd, n: 1, busy_pct: Some(0.0), read_kbps: Some(0), write_kbps: Some(0), asleep: true, used_bytes: Some(5), total_bytes: Some(30),
                                   yellow_pct: Some(80.0), orange_pct: Some(85.0), limit_pct: Some(90.0), busy_hist: vec![None, Some(0.0)] }],
            hist: History { cpu_pct: vec![Some(3.0)], ..History::default() },
        };
        let load = StreamLoad { kind: Kind::Movie, quality: Some(Quality::Uhd4kHdr), mode: Mode::Transcode, paused: false, cpu_pct: Some(34.0), gpu_pct: Some(41.0), kbps: Some(8000) };
        let sp = StreamsPart { resources: Some(r.clone()), loads: vec![load.clone()], ..streams_part(NOW - 5) };
        let x = view(NOW, Some(&sp), None, WakerState::Up, &Local::default(), Polled::default());
        assert_eq!(x.beefy_resources, Some(r));
        assert_eq!(x.stream_loads, Some(vec![load]));
        let asleep = view(NOW, Some(&sp), None, WakerState::Down, &Local::default(), Polled::default());
        assert_eq!((asleep.beefy_resources, asleep.stream_loads), (None, None), "asleep: nothing");
        let old = StreamsPart { at: NOW - 600, ..sp.clone() };
        let stale = view(NOW, Some(&old), None, WakerState::Up, &Local::default(), Polled::default());
        assert_eq!((stale.beefy_resources, stale.stream_loads), (None, None), "stale: nothing");
        let j = serde_json::to_string(&view(NOW, Some(&sp), None, WakerState::Up, &Local::default(), Polled::default())).unwrap();
        assert!(j.contains(r#""beefy_resources":{"updated":1794429980,"cpu_pct":23.1,"jellyfin_cpu_pct":18.0,"gpu_pct":41.0,"mem_used_bytes":9,"mem_total_bytes":62,"jellyfin_mem_bytes":1,"up_kbps":27013,"dl_cpu_pct":22.0,"dl_mem_bytes":11,"dl_down_kbps":432000,"disk_write_kbps":960000,"sab_post":"unpacking","streams_cpu_pct":2.5,"streams_gpu_pct":41.0,"background":[{"task":"preview images","cpu_pct":4.0,"gpu_pct":null}],"cores_pct":[50.0],"swap_used_bytes":3,"swap_total_bytes":8,"down_kbps":1888,"disks":[{"kind":"hdd","n":1,"busy_pct":0.0,"read_kbps":0,"write_kbps":0,"asleep":true,"used_bytes":5,"total_bytes":30,"yellow_pct":80.0,"orange_pct":85.0,"limit_pct":90.0,"busy_hist":[null,0.0]}],"hist":{"cpu_pct":[3.0],"mem_pct":[],"gpu_pct":[],"down_kbps":[],"up_kbps":[]}}"#), "{j}");
        assert!(j.contains(r#""stream_loads":[{"kind":"Movie","quality":"4K HDR","mode":"transcode","paused":false,"cpu_pct":34.0,"gpu_pct":41.0,"kbps":8000}]"#), "{j}");
        let j = serde_json::to_string(&view(NOW, None, None, WakerState::Down, &Local::default(), Polled::default())).unwrap();
        assert!(j.contains(r#""beefy_resources":null,"stream_loads":null"#), "{j}");
    }

    fn tc(marks: &[(Part, MarkState)]) -> Stream {
        Stream {
            kind: Kind::Movie, quality: Some(Quality::Uhd4kHdr), mode: Mode::Transcode, paused: false, n: 1, accel: Some(Accel::Qsv), reasons: vec![Reason::Subtitles, Reason::HdrToneMap],
            marks: marks.iter().map(|&(part, state)| Mark { part, state, limit: None }).collect(), limit: None, title: None,
        }
    }
    fn lim(n: u32) -> Limit {
        Limit { n, capped: false }
    }
    fn measured() -> Limits {
        Limits { parts: vec![(Part::Uhd, lim(3)), (Part::Hdr, lim(2)), (Part::Subtitles, lim(4)), (Part::Audio, Limit { n: 12, capped: true })], measured: Some(NOW - 86_400) }
    }
    const HDR_SUBS: [(Part, MarkState); 4] = [(Part::Uhd, MarkState::Ok), (Part::Hdr, MarkState::Forces), (Part::Subtitles, MarkState::Forces), (Part::Audio, MarkState::Ok)];

    fn live_view(streams: Vec<Stream>, limits: Option<Limits>) -> View {
        let sp = StreamsPart { streams, ..streams_part(NOW - 5) };
        view(NOW, Some(&sp), None, WakerState::Up, &Local { limits, ..Local::default() }, Polled::default())
    }

    #[test]
    fn every_mark_carries_its_limit_and_the_stream_the_lowest_forcing_one() {
        let x = live_view(vec![tc(&HDR_SUBS)], Some(measured()));
        let w = &x.watching.as_ref().unwrap()[0];
        assert_eq!(w.marks.iter().map(|m| (m.part, m.limit.map(|l| l.n))).collect::<Vec<_>>(), vec![(Part::Uhd, Some(3)), (Part::Hdr, Some(2)), (Part::Subtitles, Some(4)), (Part::Audio, Some(12))], "the hover shows every part's limit, red or not");
        assert_eq!(w.limit, Some(StreamLimit { n: 2, capped: false, part: Part::Hdr }), "HDR (2) and subtitles (4) force it: HDR is the bottleneck");
        assert_eq!(x.limits_measured, Some(NOW - 86_400));
        let j = serde_json::to_string(w).unwrap();
        assert!(j.contains(r#""marks":[{"part":"4K","state":"ok","limit":{"n":3,"capped":false}},{"part":"HDR","state":"forces","limit":{"n":2,"capped":false}},{"part":"subtitles","state":"forces","limit":{"n":4,"capped":false}},{"part":"audio","state":"ok","limit":{"n":12,"capped":true}}],"limit":{"n":2,"capped":false,"part":"HDR"}"#), "{j}");
    }

    #[test]
    fn a_limit_only_from_red_marks_and_only_once_measured() {
        let audio_only = [(Part::Uhd, MarkState::NotApplicable), (Part::Hdr, MarkState::NotApplicable), (Part::Subtitles, MarkState::NotApplicable), (Part::Audio, MarkState::Forces)];
        let x = live_view(vec![tc(&audio_only)], Some(measured()));
        assert_eq!(x.watching.unwrap()[0].limit, Some(StreamLimit { n: 12, capped: true, part: Part::Audio }), "the lower 4K/HDR limits do not apply: those parts do not force it");
        let none_red = [(Part::Uhd, MarkState::Ok), (Part::Hdr, MarkState::Ok), (Part::Subtitles, MarkState::NotApplicable), (Part::Audio, MarkState::Ok)];
        assert_eq!(live_view(vec![tc(&none_red)], Some(measured())).watching.unwrap()[0].limit, None, "a transcode forced by the container alone has no part limit");
        let x = live_view(vec![tc(&HDR_SUBS)], None);
        let w = &x.watching.as_ref().unwrap()[0];
        assert_eq!((w.limit, w.marks.iter().all(|m| m.limit.is_none()), x.limits_measured), (None, true, None), "no limits file: not measured yet");
        let only_subs = Limits { parts: vec![(Part::Subtitles, lim(4))], measured: Some(NOW) };
        assert_eq!(live_view(vec![tc(&HDR_SUBS)], Some(only_subs)).watching.unwrap()[0].limit, Some(StreamLimit { n: 4, capped: false, part: Part::Subtitles }), "HDR not measured yet: the lowest measured one");
        let direct = streams_part(0).streams;
        assert_eq!(live_view(direct.clone(), Some(measured())).watching.unwrap(), direct, "direct plays get no marks and no limit");
    }

    fn hr(streams: &[Stream], usual: Option<Part>) -> Option<(u32, bool, Option<Part>)> {
        let l = beefy_limits();
        let ws: Vec<Stream> = streams.iter().map(|s| with_limits(s, Some(&l))).collect();
        headroom(&ws, Some(&l), usual).map(|h| (h.n, h.at_least, h.usual))
    }
    /// the measured limits of 2026-12-04: 4K 5, HDR 4, subtitles 9, audio 24 or more
    fn beefy_limits() -> Limits {
        Limits { parts: vec![(Part::Uhd, lim(5)), (Part::Hdr, lim(4)), (Part::Subtitles, lim(9)), (Part::Audio, Limit { n: 24, capped: true })], measured: Some(NOW) }
    }
    fn red(quality: Quality, mode: Mode, forces: &[Part]) -> Stream {
        let marks = Part::ALL.iter().map(|&part| Mark { part, state: if forces.contains(&part) { MarkState::Forces } else { MarkState::NotApplicable }, limit: None }).collect();
        Stream { kind: Kind::Movie, quality: Some(quality), mode, paused: false, n: 1, accel: None, reasons: vec![], marks, limit: None, title: None }
    }

    #[test]
    fn headroom_by_gpu_share() {
        let subs = red(Quality::Fhd1080Sdr, Mode::Transcode, &[Part::Subtitles]);
        let hdr = red(Quality::Uhd4kHdr, Mode::Transcode, &[Part::Hdr]);
        let audio = red(Quality::Fhd1080Sdr, Mode::TranscodeAudio, &[Part::Audio]);
        assert_eq!(hr(&[subs.clone()], None), Some((8, false, None)), "one of 9 subtitle burn-ins");
        assert_eq!(hr(&[hdr.clone(), subs.clone()], None), Some((2, false, None)), "mixed: 1 − 1/4 − 1/9 of the GPU left, in HDR-sized steps");
        assert_eq!(hr(&[red(Quality::Uhd4kHdr, Mode::Transcode, &[Part::Hdr, Part::Subtitles])], None), Some((3, false, None)), "one stream, two red marks: the lower limit (HDR 4)");
        assert_eq!(hr(&[Stream { n: 2, ..subs.clone() }], None), Some((7, false, None)), "a row of two counts twice");
        assert_eq!(hr(&[Stream { paused: true, ..hdr.clone() }, subs.clone()], None), Some((8, false, None)), "a paused transcode is not running");
        assert_eq!(hr(&[Stream { n: 4, ..hdr.clone() }], None), Some((0, false, None)), "full");
        assert_eq!(hr(&[Stream { n: 5, ..hdr.clone() }], None), Some((0, false, None)), "over the limit: never below 0");
        assert_eq!(hr(&[audio.clone()], None), Some((23, true, None)), "audio only: 24 or more counts as 24, N shown as N+");
        assert_eq!(hr(&[hdr.clone(), audio], None), Some((2, true, None)));
    }

    #[test]
    fn a_transcode_without_a_red_mark_counts_as_4k_or_subtitles() {
        assert_eq!(hr(&[red(Quality::Uhd4kSdr, Mode::Transcode, &[])], None), Some((4, false, None)), "4K picture: the 4K limit (5)");
        assert_eq!(hr(&[red(Quality::Fhd1080Sdr, Mode::Transcode, &[])], None), Some((8, false, None)), "otherwise the subtitles limit (9)");
        let mut no_quality = red(Quality::Sd, Mode::TranscodeAudio, &[]);
        no_quality.quality = None;
        assert_eq!(hr(&[no_quality], None), Some((8, false, None)));
    }

    #[test]
    fn nothing_transcoding_uses_the_most_common_kind() {
        let direct = streams_part(0).streams;
        assert_eq!(hr(&direct, None), Some((9, false, None)), "no answer from Prometheus: the subtitles limit, nothing extra");
        assert_eq!(hr(&[], Some(Part::Subtitles)), Some((9, false, Some(Part::Subtitles))));
        assert_eq!(hr(&[], Some(Part::Hdr)), Some((4, false, Some(Part::Hdr))));
        assert_eq!(hr(&direct, Some(Part::Uhd)), Some((5, false, Some(Part::Uhd))));
    }

    #[test]
    fn no_headroom_without_measured_limits() {
        let subs = red(Quality::Fhd1080Sdr, Mode::Transcode, &[Part::Subtitles]);
        assert_eq!(headroom(&[subs.clone()], None, None), None, "no limits file yet");
        let only_hdr = Limits { parts: vec![(Part::Hdr, lim(4))], measured: Some(NOW) };
        assert_eq!(headroom(&[with_limits(&subs, Some(&only_hdr))], Some(&only_hdr), None), None, "a running kind not measured yet");
        assert_eq!(headroom(&[], Some(&only_hdr), None), None, "the subtitles fallback not measured yet");
        let x = live_view(vec![subs], Some(beefy_limits()));
        assert_eq!(x.headroom, Some(Headroom { n: 8, at_least: false, usual: None }), "in the view while live");
        let j = serde_json::to_string(&x).unwrap();
        assert!(j.contains(r#""headroom":{"n":8,"at_least":false,"usual":null}"#), "{j}");
        assert_eq!(v(Some(NOW - 5), None, WakerState::Down, Polled::default()).headroom, None, "asleep: no line");
    }

    #[test]
    fn kind_strings_are_exact() {
        for (k, s) in [(Kind::Movie, "Movie"), (Kind::Episode, "Episode"), (Kind::Anime, "Anime"), (Kind::Audiobook, "Audiobook"), (Kind::Music, "Music"), (Kind::LiveTv, "Live TV"), (Kind::Other, "Other")] {
            assert_eq!(serde_json::to_string(&k).unwrap(), format!("\"{s}\""));
            assert_eq!(k.label(), s);
        }
    }

    #[test]
    fn the_night_window_state_is_shown_with_the_downloads() {
        let d = DownloadsPart { night_open: Some(true), ..downloads_part(NOW - 5) };
        assert_eq!(view(NOW, None, Some(&d), WakerState::Up, &Local::default(), Polled::default()).night_open, Some(true));
        assert_eq!(view(NOW, None, None, WakerState::Up, &Local::default(), Polled::default()).night_open, None);
    }

    #[test]
    fn quality_buckets() {
        assert_eq!(Quality::from_frame(2160, 3840, true), Some(Quality::Uhd4kHdr));
        assert_eq!(Quality::from_frame(1600, 3840, false), Some(Quality::Uhd4kSdr), "letterboxed 4K");
        assert_eq!(Quality::from_frame(1080, 1920, true), Some(Quality::Fhd1080Hdr));
        assert_eq!(Quality::from_frame(800, 1920, false), Some(Quality::Fhd1080Sdr), "letterboxed 1080p");
        assert_eq!(Quality::from_frame(720, 1280, true), Some(Quality::Hd720), "720p has no HDR split");
        assert_eq!(Quality::from_frame(576, 720, false), Some(Quality::Sd));
        assert_eq!(Quality::from_frame(0, 0, false), None);
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("activity-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("last.json")
    }

    #[test]
    fn persisted_downloads_round_trip_and_reject_unknown() {
        let p = tmp("rt");
        let d = downloads_part(NOW);
        save(&p, &d).unwrap();
        assert_eq!(load(&p), Some(d));
        std::fs::write(&p, br#"{"v":3,"downloads":{"at":1,"list":[]}}"#).unwrap();
        assert_eq!(load(&p), None);
        std::fs::write(&p, br#"{"v":2,"downloads":{"at":1,"list":[{"state":"exploded","kind":"Movie","quality":null,"items":1,"seasons":0,"episodes":0}]}}"#).unwrap();
        assert_eq!(load(&p), None);
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_version_1_file_keeps_its_downloads() {
        let p = tmp("v1");
        std::fs::write(&p, br#"{"v":1,"at":7,"streams":[{"kind":"Movie","quality":null,"mode":"direct play","paused":false,"n":1}],"downloads":[{"state":"downloading","kind":"Movie","quality":"4K HDR","items":1,"seasons":0,"episodes":0}]}"#).unwrap();
        let mut want = downloads_part(7);
        (want.list[0].eta, want.list[0].left) = (None, None);
        assert_eq!(load(&p), Some(want), "fields added since then are empty");
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
