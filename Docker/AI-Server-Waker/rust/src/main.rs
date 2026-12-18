//! AI-Server-Waker: wake gate (Traefik forwardAuth behind Authentik) + LAN wake page for ai-server on fastpi :9003.
#![forbid(unsafe_code)]

mod alert;
mod client;
#[allow(dead_code)]
mod web;
mod wol;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::net::{TcpListener, TcpStream};
use web::{log, py_int, take_chars, Req, Resp};

const TCP_TIMEOUT: Duration = Duration::from_secs(1);
const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
/// One failure alert and at most one plug power-cycle per this window.
const LATCH: Duration = Duration::from_secs(6 * 3600);
/// A healthy Open WebUI answer is reused this long (the gate runs for every request of the chat).
const HEALTHY_CACHE: Duration = Duration::from_secs(5);
const RETRY_PARAM: &str = "ai-wake-retry=1";

const WAKE_PAGE: &str = include_str!("pages/wake.html");
const WAKING_PAGE: &str = include_str!("pages/waking.html");
const BROKEN_PAGE: &str = include_str!("pages/broken.html");
const ASLEEP_TEXT: &str = "AI chat is asleep. Open it in the browser to start it.\n";

/// Why the plug cut was skipped; decides the failure reason of a wake that never got ssh.
#[derive(Clone, Copy, PartialEq, Debug)]
enum CutSkip {
    BoxOn,
    NoReading,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Idle,
    Waking,
    PowerCycle,
    Broken,
}

impl Phase {
    fn idx(self) -> usize {
        self as usize
    }

    fn name(self) -> &'static str {
        alert::PHASES[self.idx()]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Model {
    /// no key, or the router gave no usable answer: the model is not waited for
    Unknown,
    Down,
    Unloaded,
    Loading,
    Loaded,
}

impl Model {
    fn name(self) -> &'static str {
        match self {
            Model::Unknown => "unknown",
            Model::Down => "down",
            Model::Unloaded => "unloaded",
            Model::Loading => "loading",
            Model::Loaded => "loaded",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Snapshot {
    ssh: bool,
    webui: bool,
    model: Model,
}

impl Snapshot {
    const DOWN: Snapshot = Snapshot { ssh: false, webui: false, model: Model::Down };

    fn ready(&self) -> bool {
        self.webui && matches!(self.model, Model::Loaded | Model::Unknown)
    }

    fn fail_reason(&self, skipped: Option<CutSkip>) -> (usize, &'static str, &'static str) {
        if let (Some(skip), false, false) = (skipped, self.ssh, self.webui) {
            return match skip {
                CutSkip::BoxOn => (3, "box_on", "No ssh answer, but the plug reads more than 20 W: ai-server is on and still booting or hung, so the plug was not power-cycled (a cut would hard-power-off it). Check on fastpi: ssh ai-server-direct."),
                CutSkip::NoReading => (4, "no_power_reading", "No ssh answer and no fresh plug power reading from Home Assistant, so the plug was not power-cycled (it could cut a box that is on). Check Home Assistant (sensor.ai_power, automation ai_wake_power_push)."),
            };
        }
        if !self.ssh && !self.webui {
            (0, "no_boot", "No answer from ai-server at all: it did not power on (Wake-on-LAN does not work after a power cut, and the plug power-cycle did not help) or it hangs in the BIOS.")
        } else if !self.webui {
            (1, "service_down", "ai-server answers on ssh but Open WebUI is not healthy: Docker or the open-webui container is broken.")
        } else {
            (2, "model_not_loaded", "Open WebUI answers but the llama router has no model loaded: check the llama-server log.")
        }
    }
}

/// Model state from the router's `/v1/models`: loaded if any model is, else loading if any is.
fn model_state(body: &str) -> Model {
    let mut seen = false;
    let mut loading = false;
    let mut rest = body;
    while let Some(i) = rest.find("\"value\"") {
        rest = &rest[i + 7..];
        let v = rest.trim_start().strip_prefix(':').map(str::trim_start).and_then(|s| s.strip_prefix('"'));
        if let Some(v) = v {
            let val = &v[..v.find('"').unwrap_or(0)];
            seen = true;
            match val {
                "loaded" => return Model::Loaded,
                "loading" => loading = true,
                _ => {}
            }
        }
    }
    match (seen, loading) {
        (_, true) => Model::Loading,
        (true, false) => Model::Unloaded,
        _ => Model::Unknown,
    }
}

/// Only a browser page load of a signed-in user from Traefik wakes ai-server; background calls of an open tab never do.
fn is_navigation(r: &Req) -> bool {
    match r.header("Sec-Fetch-Mode") {
        Some(m) => m.eq_ignore_ascii_case("navigate"),
        None => r.header_or("Accept").to_lowercase().contains("text/html"),
    }
}

fn signed_in(r: &Req, trusted_proxy: &str) -> bool {
    r.peer == trusted_proxy && !r.header_or("X-Authentik-Username").trim().is_empty()
}

fn wants_retry(r: &Req) -> bool {
    r.header_or("X-Forwarded-Uri").split(['?', '&']).any(|p| p == RETRY_PARAM)
}

fn mss(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn usual_text(n: u64) -> String {
    let about = if n < 90 { format!("about {n} s") } else { format!("about {} min", (n + 30) / 60) };
    format!("Usually ready after {about}")
}

fn bar_pct(waited: u64, n: u64) -> u64 {
    if waited > n {
        100
    } else {
        (waited * 100 / n.max(1)).min(95)
    }
}

fn stage_li(state: &str, label: &str) -> String {
    let mark = match state {
        "done" => "&#10003;",
        "active" => "&#8226;",
        _ => "&#9675;",
    };
    format!("    <li class=\"{state}\"><span>{mark}</span>{label}</li>")
}

/// The four boot stages; the first unfinished one is active.
fn stages_html(phase: Phase, s: &Snapshot) -> String {
    let power = if phase == Phase::PowerCycle && !s.ssh { "Power on: Restarting the power (about 1 min)" } else { "Power on" };
    let model = if s.model == Model::Loading { "Model loaded: Loading the model&hellip;" } else { "Model loaded" };
    let done = [phase != Phase::PowerCycle || s.ssh, s.ssh, s.webui, s.ready()];
    let labels = [power, "Server reachable", "Chat app", model];
    let first = done.iter().position(|d| !d);
    labels
        .iter()
        .enumerate()
        .map(|(i, l)| stage_li(if done[i] { "done" } else if Some(i) == first { "active" } else { "todo" }, l))
        .collect::<Vec<_>>()
        .join("\n")
}

fn waking_page(phase: Phase, s: &Snapshot, waited: Option<u64>, n: u64) -> String {
    let w = waited.unwrap_or(0);
    WAKING_PAGE
        .replace("__TIMER_HIDDEN__", if waited.is_some() { "" } else { " hidden" })
        .replace("__LATE_HIDDEN__", if waited.is_some() && w > n { "" } else { " hidden" })
        .replace("__STAGES__", &stages_html(phase, s))
        .replace("__MSS__", &mss(w))
        .replace("__PCT__", &bar_pct(w, n).to_string())
        .replace("__WAITED__", &w.to_string())
        .replace("__COUNTDOWN__", &n.to_string())
        .replace("__USUAL__", &usual_text(n))
}

fn status_body(phase: Phase, s: &Snapshot, waited: Option<u64>, cycled: bool) -> String {
    let w = waited.map_or("null".to_string(), |w| w.to_string());
    format!(
        r#"{{"up": {}, "phase": "{}", "stage": {{"ssh": {}, "webui": {}, "model": "{}"}}, "waited_seconds": {w}, "power_cycled": {cycled}}}"#,
        s.ready(),
        phase.name(),
        s.ssh,
        s.webui,
        s.model.name()
    )
}

struct Cfg {
    mac: [u8; 6],
    mac_str: String,
    broadcast: String,
    host: String,
    webui_port: u16,
    llama_port: u16,
    llama_key: Option<String>,
    tls: client::Tls,
    trusted_proxy: String,
    countdown: u64,
    probe_interval: Duration,
    retry_interval: Duration,
    cycle_after: Duration,
    giveup: Duration,
    recovery_poll: Duration,
    ha_url: Option<client::BaseUrl>,
    ha_hook: String,
    power_token: String,
    power_from: String,
    cut_max_w: f64,
    power_fresh: Duration,
    alert_url: String,
    metrics_path: String,
}

struct State {
    phase: Phase,
    started: Option<Instant>,
    snap: Snapshot,
    cycled_this: bool,
    power_cycled: bool,
    last_cycle: Option<Instant>,
    power: Option<(f64, Instant)>,
    cut_skip: Option<CutSkip>,
    alerted: Option<Instant>,
    healthy_until: Option<Instant>,
    last_probe_err: String,
}

struct App {
    cfg: Cfg,
    page: String,
    state: Mutex<State>,
    stats: Mutex<alert::Stats>,
    campaign: AtomicBool,
    watching: AtomicBool,
}

async fn tcp_up(host: &str, port: u16) -> bool {
    matches!(tokio::time::timeout(TCP_TIMEOUT, TcpStream::connect((host, port))).await, Ok(Ok(_)))
}

impl App {
    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn update(&self, f: impl FnOnce(&mut alert::Stats)) {
        let mut s = self.stats.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
        alert::write_textfile(&self.cfg.metrics_path, &s);
    }

    fn set_phase(&self, p: Phase) {
        self.st().phase = p;
        self.update(|s| s.phase = p.idx());
    }

    async fn webui_healthy(&self) -> bool {
        let r = client::request(Some(&self.cfg.tls), "GET", &self.cfg.host, self.cfg.webui_port, "/health", &[], None, 4096, HTTP_TIMEOUT).await;
        let ok = matches!(r, Ok(ref r) if r.status == 200);
        self.st().healthy_until = ok.then(|| Instant::now() + HEALTHY_CACHE);
        ok
    }

    async fn healthy_cached(&self) -> bool {
        if self.st().healthy_until.is_some_and(|t| Instant::now() < t) {
            return true;
        }
        self.webui_healthy().await
    }

    async fn model(&self) -> Model {
        let Some(key) = &self.cfg.llama_key else { return Model::Unknown };
        let auth = format!("Bearer {key}");
        match client::request(Some(&self.cfg.tls), "GET", &self.cfg.host, self.cfg.llama_port, "/v1/models", &[("authorization", &auth)], None, 1 << 20, HTTP_TIMEOUT).await {
            Ok(r) if r.status == 200 && !r.truncated => model_state(&String::from_utf8_lossy(&r.body)),
            Ok(r) => {
                self.probe_error(&format!("llama /v1/models answered {}", r.status));
                Model::Unknown
            }
            Err(e) => {
                self.probe_error(&format!("llama /v1/models: {e}"));
                Model::Down
            }
        }
    }

    /// Log a probe problem once until it changes.
    fn probe_error(&self, msg: &str) {
        let mut st = self.st();
        if st.last_probe_err != msg {
            st.last_probe_err = msg.to_string();
            println!("{msg}");
        }
    }

    async fn snapshot(&self) -> Snapshot {
        let (ssh, webui) = tokio::join!(tcp_up(&self.cfg.host, 22), self.webui_healthy());
        let model = if webui { self.model().await } else { Model::Down };
        Snapshot { ssh, webui, model }
    }

    fn waited(&self) -> Option<u64> {
        let st = self.st();
        if matches!(st.phase, Phase::Waking | Phase::PowerCycle) {
            st.started.map(|t| t.elapsed().as_secs())
        } else {
            None
        }
    }

    /// Send a packet now and run one campaign until ai-server is ready or the give-up time; joins a running one.
    fn wake(self: &Arc<Self>) -> std::io::Result<bool> {
        wol::send(&self.cfg.mac, &self.cfg.broadcast)?;
        if self.campaign.swap(true, Ordering::SeqCst) {
            return Ok(false);
        }
        {
            let mut st = self.st();
            st.started = Some(Instant::now());
            st.cycled_this = false;
            st.cut_skip = None;
            st.power_cycled = false;
            st.snap = Snapshot::DOWN;
        }
        self.set_phase(Phase::Waking);
        self.update(|s| {
            s.campaigns += 1;
            s.last.insert("campaign", alert::now());
        });
        let app = self.clone();
        tokio::spawn(async move { app.campaign_loop().await });
        Ok(true)
    }

    async fn campaign_loop(self: Arc<Self>) {
        let t0 = Instant::now();
        let mut last_wol = t0;
        loop {
            tokio::time::sleep(self.cfg.probe_interval).await;
            let snap = self.snapshot().await;
            let prev = std::mem::replace(&mut self.st().snap, snap);
            if prev != snap {
                println!("stage: ssh={} webui={} model={} after {} s", snap.ssh, snap.webui, snap.model.name(), t0.elapsed().as_secs());
            }
            if snap.ready() {
                self.campaign.store(false, Ordering::SeqCst);
                self.on_up().await;
                return;
            }
            let el = t0.elapsed();
            if !snap.ssh && el >= self.cfg.cycle_after && !self.st().cycled_this {
                self.st().cycled_this = true;
                self.plug_cycle().await;
            }
            if el >= self.cfg.giveup {
                self.campaign.store(false, Ordering::SeqCst);
                self.on_failed(snap).await;
                return;
            }
            if !snap.ssh && last_wol.elapsed() >= self.cfg.retry_interval {
                let _ = wol::send(&self.cfg.mac, &self.cfg.broadcast);
                last_wol = Instant::now();
            }
        }
    }

    /// Plug off 60 s, then on, done by a Home Assistant automation (local-only webhook); at most once per LATCH.
    async fn plug_cycle(&self) {
        let Some(ha) = self.cfg.ha_url.as_ref().filter(|_| !self.cfg.ha_hook.is_empty()) else {
            println!("no ssh after {} s - no plug webhook configured, no power-cycle", self.cfg.cycle_after.as_secs());
            return;
        };
        if self.st().last_cycle.is_some_and(|t| t.elapsed() < LATCH) {
            println!("no ssh after {} s - plug already power-cycled within 6 h, no second cut", self.cfg.cycle_after.as_secs());
            return;
        }
        let reading = self.st().power.filter(|(_, at)| at.elapsed() <= self.cfg.power_fresh);
        match reading {
            None => {
                self.st().cut_skip = Some(CutSkip::NoReading);
                println!("no ssh after {} s - no fresh power reading, no power cut", self.cfg.cycle_after.as_secs());
                return;
            }
            Some((w, _)) if w > self.cfg.cut_max_w => {
                self.st().cut_skip = Some(CutSkip::BoxOn);
                println!("no ssh after {} s - box is on ({w} W), no power cut", self.cfg.cycle_after.as_secs());
                return;
            }
            Some(_) => {}
        }
        let path = format!("{}/api/webhook/{}", ha.base, self.cfg.ha_hook);
        let r = client::request(None, "POST", &ha.host, ha.port, &path, &[("content-type", "application/json")], Some(b"{}".to_vec()), 4096, HTTP_TIMEOUT).await;
        match r {
            Ok(r) if (200..300).contains(&r.status) => {
                {
                    let mut st = self.st();
                    st.last_cycle = Some(Instant::now());
                    st.power_cycled = true;
                }
                self.set_phase(Phase::PowerCycle);
                self.update(|s| {
                    s.power_cycles += 1;
                    s.last.insert("power_cycle", alert::now());
                });
                println!("no ssh after {} s - plug power-cycle requested from Home Assistant", self.cfg.cycle_after.as_secs());
            }
            Ok(r) => println!("plug power-cycle webhook answered {}", r.status),
            Err(e) => println!("plug power-cycle webhook failed: {e}"),
        }
    }

    async fn send_alert(&self, a: alert::Alert<'_>) {
        if self.cfg.alert_url.is_empty() {
            return;
        }
        if !alert::post(&self.cfg.alert_url, &a).await {
            println!("alert {} could not be sent to {}", a.name, self.cfg.alert_url);
        }
    }

    async fn on_up(&self) {
        let (alerted, cycled) = {
            let mut st = self.st();
            st.started = None;
            (st.alerted.take().is_some(), std::mem::take(&mut st.power_cycled))
        };
        self.set_phase(Phase::Idle);
        self.update(|s| {
            s.last.insert("up", alert::now());
            if alerted || cycled {
                s.recoveries += 1;
                s.last.insert("recovery", alert::now());
            }
        });
        if alerted || cycled {
            let details = if cycled { "The chat is ready again after a plug power-cycle." } else { "The chat is ready again after a failed wake." };
            println!("ai-server ready again ({})", if cycled { "after a plug power-cycle" } else { "after a failed wake" });
            self.send_alert(alert::Alert {
                name: "AiServerWakeRecovered",
                severity: "info",
                reason: "",
                summary: "ai-server is ready again",
                details,
                description: "Why WoL did not work is in the journal of the boot before: on ai-server journalctl -b -1 -n 50 (ssh ai-server-direct).",
            })
            .await;
        }
    }

    async fn on_failed(self: &Arc<Self>, snap: Snapshot) {
        let skipped = self.st().cut_skip;
        let (idx, reason, details) = snap.fail_reason(skipped);
        self.set_phase(Phase::Broken);
        self.update(|s| {
            s.failures[idx] += 1;
            s.last.insert("failure", alert::now());
        });
        println!("wake failed ({reason}) - not ready within {} s", self.cfg.giveup.as_secs());
        let send = {
            let mut st = self.st();
            st.started = None;
            let fresh = st.alerted.is_none_or(|t| t.elapsed() >= LATCH);
            if fresh {
                st.alerted = Some(Instant::now());
            }
            fresh
        };
        if send {
            self.send_alert(alert::Alert {
                name: "AiServerWakeFailed",
                severity: "critical",
                reason,
                summary: "ai-server did not start after a wake",
                details,
                description: "Check on fastpi: ssh ai-server-direct; the plug is switch.ai_socket in Home Assistant (off at least 60 s, then on; the BIOS powers on after AC loss). One message per 6 h.",
            })
            .await;
        }
        self.watch();
    }

    /// While broken, poll Open WebUI so a recovery is seen without a new request.
    fn watch(self: &Arc<Self>) {
        if self.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.clone();
        tokio::spawn(async move {
            let end = Instant::now() + LATCH;
            while Instant::now() < end {
                tokio::time::sleep(app.cfg.recovery_poll).await;
                if app.st().phase != Phase::Broken {
                    break;
                }
                if app.webui_healthy().await {
                    app.on_up().await;
                    break;
                }
            }
            if app.st().phase == Phase::Broken {
                app.set_phase(Phase::Idle);
            }
            app.watching.store(false, Ordering::SeqCst);
        });
    }

    fn start_wake(self: &Arc<Self>, r: &Req, why: &str) {
        match self.wake() {
            Ok(true) => log(&r.peer, &format!("{why} - sent WoL to {} via {}", self.cfg.mac_str, self.cfg.broadcast)),
            Ok(false) => {}
            Err(e) => log(&r.peer, &format!("WoL send failed: {e}")),
        }
    }

    fn waking(&self) -> Resp {
        let (phase, snap) = {
            let st = self.st();
            (st.phase, st.snap)
        };
        Resp::html(503, waking_page(phase, &snap, self.waited(), self.cfg.countdown)).retry_after(5)
    }

    async fn gate(self: &Arc<Self>, r: &Req) -> Resp {
        if self.campaign.load(Ordering::SeqCst) {
            return self.waking();
        }
        if self.healthy_cached().await {
            if self.st().phase == Phase::Broken {
                self.on_up().await;
            }
            return Resp::text(200, "");
        }
        let user = take_chars(r.header_or("X-Authentik-Username").trim(), 64).to_string();
        if !signed_in(r, &self.cfg.trusted_proxy) || !is_navigation(r) {
            return Resp::new(503, "text/plain; charset=utf-8", ASLEEP_TEXT).retry_after(5);
        }
        if self.st().phase == Phase::Broken && !wants_retry(r) {
            return Resp::html(503, BROKEN_PAGE);
        }
        self.start_wake(r, &format!("chat asleep, page load by {user}"));
        self.waking()
    }

    fn manual_wake(self: &Arc<Self>, r: &Req) -> Resp {
        if r.method != "POST" {
            return Resp::json(405, r#"{"error": "POST only"}"#);
        }
        if !wake_request_allowed(r) {
            return Resp::json(403, r#"{"error": "needs X-Wake: 1 from this origin"}"#);
        }
        match self.wake() {
            Ok(started) => {
                if started {
                    log(&r.peer, &format!("manual wake - sent WoL to {} via {}", self.cfg.mac_str, self.cfg.broadcast));
                }
                Resp::json(200, r#"{"sent": true}"#)
            }
            Err(e) => {
                log(&r.peer, &format!("WoL send failed: {e}"));
                Resp::json(200, r#"{"sent": false}"#)
            }
        }
    }

    /// Home Assistant pushes the plug's watts (`POST /power?w=7.1`, header X-Power-Token) from the host only; the cut needs a fresh reading.
    fn power_push(&self, r: &Req) -> Resp {
        if r.method != "POST" {
            return Resp::json(405, r#"{"error": "POST only"}"#);
        }
        let token = r.header_or("X-Power-Token");
        if r.peer != self.cfg.power_from || self.cfg.power_token.is_empty() || !const_eq(token, &self.cfg.power_token) {
            return Resp::json(403, r#"{"error": "forbidden"}"#);
        }
        match parse_watts(&web::qs_first(&r.query(), "w").unwrap_or_default()) {
            Some(w) => {
                self.st().power = Some((w, Instant::now()));
                Resp::json(200, r#"{"ok": true}"#)
            }
            None => Resp::json(400, r#"{"error": "w must be 0..5000"}"#),
        }
    }

    async fn status(&self) -> Resp {
        let snap = if self.campaign.load(Ordering::SeqCst) { self.st().snap } else { self.snapshot().await };
        let (phase, cycled) = {
            let st = self.st();
            (st.phase, st.power_cycled)
        };
        Resp::json(200, status_body(phase, &snap, self.waited(), cycled))
    }

    async fn handle(self: Arc<Self>, r: Req) -> Resp {
        match r.route().as_str() {
            "/" => Resp::html(200, self.page.clone()),
            "/healthz" => Resp::text(200, "ok\n"),
            "/status" => self.status().await,
            "/wake" => self.manual_wake(&r),
            "/power" => self.power_push(&r),
            "/gate" => self.gate(&r).await,
            _ => Resp::not_found(),
        }
    }
}

fn parse_watts(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|w| w.is_finite() && (0.0..=5000.0).contains(w))
}

fn const_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// CSRF guard: a cross-site page cannot add X-Wake without a CORS preflight, which the waker never answers.
fn wake_request_allowed(r: &Req) -> bool {
    if r.header("X-Wake") != Some("1") {
        return false;
    }
    let Some(origin) = r.header("Origin") else { return true };
    let host = r.header_or("Host").to_lowercase();
    !host.is_empty() && origin_netloc(origin).to_lowercase() == host
}

/// `urlparse(origin).netloc`
fn origin_netloc(origin: &str) -> &str {
    let mut u = origin;
    if let Some(i) = u.find(':') {
        let scheme = &u[..i];
        if i > 0 && scheme.as_bytes()[0].is_ascii_alphabetic() && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) {
            u = &u[i + 1..];
        }
    }
    match u.strip_prefix("//") {
        Some(rest) => &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())],
        None => "",
    }
}

fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

fn env_int(k: &str, d: &str) -> i64 {
    let v = env_or(k, d);
    py_int(&v).unwrap_or_else(|| fail(&format!("invalid integer '{v}' ({k})")))
}

fn env_secs(k: &str, d: &str) -> Duration {
    Duration::from_secs(env_int(k, d).max(1) as u64)
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}

fn read_version() -> String {
    match std::fs::read_to_string(env_or("WAKER_VERSION_FILE", "/app/VERSION")) {
        Ok(v) if !v.trim().is_empty() => v.trim().to_string(),
        _ => "dev".to_string(),
    }
}

/// First non-empty line of the llama router's key file (llama-server --api-key-file format).
fn read_key(path: &str) -> Option<String> {
    let t = std::fs::read_to_string(path).ok()?;
    t.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string)
}

fn main() {
    let port = u16::try_from(env_int("WAKER_LISTEN_PORT", "9003")).unwrap_or_else(|_| fail("WAKER_LISTEN_PORT out of range"));
    let bind = env_or("WAKER_BIND", "0.0.0.0");
    if std::env::args().nth(1).as_deref() == Some("--health") {
        std::process::exit(web::health_check(&bind, port));
    }
    let mac_str = env_or("TARGET_MAC", "");
    let host = env_or("TARGET_HOST", "");
    if mac_str.is_empty() || host.is_empty() {
        fail("missing required env: TARGET_MAC, TARGET_HOST");
    }
    let mac = wol::parse_mac(&mac_str).unwrap_or_else(|| fail(&format!("invalid MAC: '{mac_str}'")));
    let port_of = |k: &str, d: &str| u16::try_from(env_int(k, d)).unwrap_or_else(|_| fail(&format!("{k} out of range")));
    let key_file = env_or("LLAMA_KEY_FILE", "/run/secrets/llama-api-key");
    let llama_key = read_key(&key_file);
    if llama_key.is_none() {
        println!("no llama key in {key_file}: the model stage is skipped (ready = Open WebUI healthy)");
    }
    let tls = client::Tls::load(
        &env_or("AI_TLS_CA", "/run/secrets/ai-ca.crt"),
        &env_or("AI_TLS_CERT", "/run/secrets/waker.crt"),
        &env_or("AI_TLS_KEY", "/run/secrets/waker.key"),
        &env_or("AI_TLS_NAME", "ai-server.lan"),
    )
    .unwrap_or_else(|e| fail(&format!("AI_TLS (client certificate for ai-server's TLS proxy): {e}")));
    let ha = env_or("HA_URL", "");
    let countdown = env_int("WAKE_COUNTDOWN", "240").max(1) as u64;
    let version = read_version();
    let cfg = Cfg {
        mac,
        broadcast: env_or("TARGET_BROADCAST", "255.255.255.255"),
        webui_port: port_of("WEBUI_PORT", "3000"),
        llama_port: port_of("LLAMA_PORT", "8080"),
        llama_key,
        tls,
        trusted_proxy: env_or("TRUSTED_PROXY", "172.24.255.3"),
        countdown,
        probe_interval: env_secs("WAKE_PROBE_INTERVAL", "5"),
        retry_interval: env_secs("WAKE_RETRY_INTERVAL", "20"),
        cycle_after: env_secs("PLUG_CYCLE_AFTER", "180"),
        giveup: env_secs("WAKE_GIVEUP", "480"),
        recovery_poll: env_secs("WAKE_RECOVERY_POLL", "30"),
        ha_url: client::BaseUrl::parse(&ha),
        ha_hook: env_or("HA_WEBHOOK_ID", ""),
        power_token: read_key(&env_or("AI_POWER_TOKEN_FILE", "/run/secrets/ai-power-token")).unwrap_or_default(),
        power_from: env_or("POWER_PUSH_FROM", "127.0.0.1"),
        cut_max_w: env_or("POWER_CUT_MAX_W", "20").parse().unwrap_or(20.0),
        power_fresh: env_secs("POWER_FRESH", "180"),
        alert_url: env_or("ALERTMANAGER_URL", ""),
        metrics_path: env_or("WAKE_METRICS", ""),
        mac_str,
        host,
    };
    if cfg.ha_url.is_none() || cfg.ha_hook.is_empty() {
        println!("no plug webhook configured (HA_URL, HA_WEBHOOK_ID): a failed wake gets no power-cycle");
    }
    if cfg.power_token.is_empty() {
        println!("no power-push token (AI_POWER_TOKEN_FILE): no power readings, so a failed wake gets no power-cycle");
    }
    let app = Arc::new(App {
        page: WAKE_PAGE.replace("__USUAL__", &usual_text(countdown)).replace("__VERSION__", &version),
        cfg,
        state: Mutex::new(State { phase: Phase::Idle, started: None, snap: Snapshot::DOWN, cycled_this: false, power_cycled: false, last_cycle: None, power: None, cut_skip: None, alerted: None, healthy_until: None, last_probe_err: String::new() }),
        stats: Mutex::new(alert::Stats::default()),
        campaign: AtomicBool::new(false),
        watching: AtomicBool::new(false),
    });
    app.update(|_| {});
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap_or_else(|e| fail(&format!("runtime: {e}")));
    rt.block_on(async move {
        let listener = TcpListener::bind((bind.as_str(), port)).await.unwrap_or_else(|e| fail(&format!("bind {bind}:{port}: {e}")));
        println!(
            "ai-server-waker {version} listening on {bind}:{port} - page=/ gate=/gate, wake {} via {}, probe {} (ssh, TLS :{}, :{})",
            app.cfg.mac_str, app.cfg.broadcast, app.cfg.host, app.cfg.webui_port, app.cfg.llama_port
        );
        let a = app.clone();
        tokio::select! {
            _ = web::serve(listener, move |r| a.clone().handle(r)) => {}
            _ = shutdown() => {}
        }
    });
}

async fn shutdown() {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(peer: &str, h: &[(&str, &str)]) -> Req {
        Req::new("GET", "/gate", peer, h.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    const ROUTER: &str = r#"{"data":[{"id":"qwen4-35b-a3b","status":{"value":"unloaded","args":["--port","1"]}},{"id":"b","status":{"value" : "loaded"}}]}"#;

    #[test]
    fn model_states() {
        assert_eq!(model_state(ROUTER), Model::Loaded);
        assert_eq!(model_state(r#"{"data":[{"status":{"value":"loading"}},{"status":{"value":"unloaded"}}]}"#), Model::Loading);
        assert_eq!(model_state(r#"{"data":[{"status":{"value":"unloaded"}}]}"#), Model::Unloaded);
        assert_eq!(model_state(r#"{"data":[]}"#), Model::Unknown);
        assert_eq!(model_state("garbage \"value\""), Model::Unknown);
    }

    #[test]
    fn ready_needs_webui_and_a_model() {
        let s = |webui, model| Snapshot { ssh: true, webui, model };
        assert!(s(true, Model::Loaded).ready());
        assert!(s(true, Model::Unknown).ready());
        assert!(!s(true, Model::Loading).ready());
        assert!(!s(true, Model::Unloaded).ready());
        assert!(!s(false, Model::Loaded).ready());
    }

    #[test]
    fn fail_reasons() {
        assert_eq!(Snapshot::DOWN.fail_reason(None).1, "no_boot");
        assert_eq!(Snapshot { ssh: true, webui: false, model: Model::Down }.fail_reason(None).1, "service_down");
        assert_eq!(Snapshot { ssh: true, webui: true, model: Model::Unloaded }.fail_reason(None).1, "model_not_loaded");
    }

    #[test]
    fn only_signed_in_page_loads_from_traefik_wake() {
        let t = "172.24.255.3";
        assert!(signed_in(&req(t, &[("X-Authentik-Username", "a")]), t));
        assert!(!signed_in(&req(t, &[("X-Authentik-Username", " ")]), t));
        assert!(!signed_in(&req("192.168.1.50", &[("X-Authentik-Username", "a")]), t));
        assert!(is_navigation(&req(t, &[("Sec-Fetch-Mode", "navigate")])));
        assert!(!is_navigation(&req(t, &[("Sec-Fetch-Mode", "cors"), ("Accept", "text/html")])));
        assert!(is_navigation(&req(t, &[("Accept", "text/html,*/*")])));
        assert!(!is_navigation(&req(t, &[("Accept", "*/*")])));
    }

    #[test]
    fn watts_parse() {
        assert_eq!(parse_watts("7.1"), Some(7.1));
        assert_eq!(parse_watts(" 20 "), Some(20.0));
        for bad in ["", "x", "-1", "nan", "inf", "5000.1"] {
            assert_eq!(parse_watts(bad), None, "{bad}");
        }
        assert!(const_eq("abc", "abc") && !const_eq("abc", "abd") && !const_eq("abc", "ab"));
    }

    #[test]
    fn skipped_cut_reasons() {
        assert_eq!(Snapshot::DOWN.fail_reason(Some(CutSkip::BoxOn)).1, "box_on");
        assert_eq!(Snapshot::DOWN.fail_reason(Some(CutSkip::NoReading)).1, "no_power_reading");
        assert_eq!(Snapshot { ssh: true, webui: false, model: Model::Down }.fail_reason(Some(CutSkip::BoxOn)).1, "service_down");
    }

    #[test]
    fn retry_param() {
        assert!(wants_retry(&req("x", &[("X-Forwarded-Uri", "/?ai-wake-retry=1")])));
        assert!(wants_retry(&req("x", &[("X-Forwarded-Uri", "/c?x=2&ai-wake-retry=1")])));
        assert!(!wants_retry(&req("x", &[("X-Forwarded-Uri", "/ai-wake-retry=1x")])));
        assert!(!wants_retry(&req("x", &[])));
    }

    #[test]
    fn stages_mark_first_open_one_active() {
        let html = stages_html(Phase::Waking, &Snapshot { ssh: true, webui: false, model: Model::Down });
        assert!(html.contains(r#"<li class="done"><span>&#10003;</span>Power on</li>"#));
        assert!(html.contains(r#"<li class="done"><span>&#10003;</span>Server reachable</li>"#));
        assert!(html.contains(r#"<li class="active"><span>&#8226;</span>Chat app</li>"#));
        assert!(html.contains(r#"<li class="todo"><span>&#9675;</span>Model loaded</li>"#));
        let cyc = stages_html(Phase::PowerCycle, &Snapshot::DOWN);
        assert!(cyc.contains(r#"<li class="active"><span>&#8226;</span>Power on: Restarting the power (about 1 min)</li>"#));
        let loading = stages_html(Phase::Waking, &Snapshot { ssh: true, webui: true, model: Model::Loading });
        assert!(loading.contains("Loading the model"));
    }

    #[test]
    fn waking_page_counts_up() {
        let p = waking_page(Phase::Waking, &Snapshot::DOWN, Some(23), 240);
        assert!(p.contains(r#"<div class="n" id="n">0:23</div>"#));
        assert!(p.contains(r#"style="width:9%""#));
        assert!(p.contains("<p>Usually ready after about 4 min</p>"));
        assert!(p.contains("let w = 23;"));
        assert!(!p.contains("__"));
        assert!(waking_page(Phase::Waking, &Snapshot::DOWN, Some(300), 240).contains(r#"<p id="late">"#));
        assert!(waking_page(Phase::Waking, &Snapshot::DOWN, None, 240).contains(r#"<div class="timer" hidden>"#));
    }

    #[test]
    fn status_json() {
        let s = Snapshot { ssh: true, webui: true, model: Model::Loaded };
        assert_eq!(
            status_body(Phase::Idle, &s, None, false),
            r#"{"up": true, "phase": "idle", "stage": {"ssh": true, "webui": true, "model": "loaded"}, "waited_seconds": null, "power_cycled": false}"#
        );
        assert!(status_body(Phase::PowerCycle, &Snapshot::DOWN, Some(200), true).contains(r#""phase": "power_cycle""#));
    }

    #[test]
    fn usual_texts() {
        assert_eq!(usual_text(60), "Usually ready after about 60 s");
        assert_eq!(usual_text(240), "Usually ready after about 4 min");
    }

    #[test]
    fn key_file_first_line() {
        let p = std::env::temp_dir().join("ai-waker-key-test");
        std::fs::write(&p, "\n  abc  \nsecond\n").unwrap();
        assert_eq!(read_key(p.to_str().unwrap()).as_deref(), Some("abc"));
        std::fs::write(&p, "\n").unwrap();
        assert_eq!(read_key(p.to_str().unwrap()), None);
        let _ = std::fs::remove_file(&p);
        assert_eq!(read_key("/nonexistent/key"), None);
    }

    #[test]
    fn csrf() {
        assert!(!wake_request_allowed(&req("x", &[])));
        assert!(wake_request_allowed(&req("x", &[("X-Wake", "1")])));
        assert!(!wake_request_allowed(&req("x", &[("X-Wake", "1"), ("Origin", "https://evil.example"), ("Host", "a.example")])));
        assert!(wake_request_allowed(&req("x", &[("X-Wake", "1"), ("Origin", "http://a.example"), ("Host", "a.example")])));
    }
}
