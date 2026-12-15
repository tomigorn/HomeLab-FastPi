// Page tests: www/index.html in headless Chromium with /api/state answered from fixtures (no service, no network).
//   node --test tests/page/page.test.cjs          the page in www/
//   PAGE=/path/to/index.html node --test ...      another copy (e.g. the last commit's, to see a test fail)
// Playwright: PLAYWRIGHT=<module dir>, else the global one, else the copy in ~/Documents/development/LoyaltyCards.
"use strict";
const { test, after } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");

function playwright() {
  for (const p of [process.env.PLAYWRIGHT, "playwright", path.join(os.homedir(), "Documents/development/LoyaltyCards/node_modules/playwright")]) {
    if (!p) continue;
    try { return require(p); } catch { /* next */ }
  }
  throw new Error("playwright not found (set PLAYWRIGHT)");
}
const { chromium } = playwright();
const PAGE = fs.readFileSync(process.env.PAGE || path.join(__dirname, "../../www/index.html"), "utf8");
// The policy the service sends (rust/src/csp.rs): the inline script and style by hash, nothing else inline.
const hash = (tag) => [...PAGE.matchAll(new RegExp(`<${tag}>([\\s\\S]*?)</${tag}>`, "g"))].map((m) => `'sha256-${require("node:crypto").createHash("sha256").update(m[1]).digest("base64")}'`).join(" ");
const CSP = `default-src 'none'; script-src ${hash("script")}; style-src ${hash("style")}; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`;
// Zurich, Thu 12 Nov 2026 14:00 (UTC+1)
const NOW = Date.UTC(2026, 10, 12, 13, 0, 0) / 1000;

let browser;
after(async () => browser && browser.close());

function base(over) {
  return Object.assign({
    now: NOW, beefy: "up", beefy_data: "live", watching: [], downloads: [], downloads_as_of: null,
    listening: { sessions: 0 }, audiobook_downloads: { downloading: 0, queued: 0 }, audiobook_requests: { open: 0, failed: 0 }, polled_at: NOW,
    streams_failed: false, downloads_failed: false, beefy_starting: false,
  }, over);
}

// Opens the page; `answers` are served in order (the last one repeats; a string = that HTTP status). Returns { page, calls, text }.
async function open(answers, opts = {}) {
  browser = browser || await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: "Europe/Zurich", locale: "en-GB" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => { if (/Content.Security.Policy/i.test(m.text())) errors.push(m.text()); });
  if (opts.clock !== false) await page.clock.install({ time: new Date(NOW * 1000) });
  const calls = { n: 0 };
  await page.route("**/api/state", (r) => {
    const a = answers[Math.min(calls.n, answers.length - 1)];
    calls.n++;
    if (typeof a === "number") return r.fulfill({ status: a, body: "no" });
    return r.fulfill({ contentType: "application/json", body: JSON.stringify(a) });
  });
  calls.pages = 0;
  await page.route("http://activity.test/favicon.svg", (r) => r.fulfill({ contentType: "image/svg+xml", body: fs.readFileSync(path.join(__dirname, "../../www/icons/favicon.svg")) }));
  await page.route("http://activity.test/", (r) => (calls.pages++, r.fulfill({ contentType: "text/html", headers: { "content-security-policy": CSP }, body: PAGE })));
  await page.goto("http://activity.test/");
  await page.waitForFunction(() => !document.getElementById("watching").textContent.includes("loading"));
  const text = async (sel) => (await page.locator(sel).innerText()).replace(/\s+/g, " ").trim();
  return { page, calls, text, errors, ctx };
}

test("the page runs under the hashed CSP without violations", async () => {
  const p = await open([base({ watching: [{ kind: "Movie", quality: "4K HDR", mode: "direct play", paused: false, n: 1 }] })]);
  assert.match(await p.text("#watching"), /Movie/);
  assert.deepEqual(p.errors, []);
  await p.ctx.close();
});

test("as of shows the time today and the day before that", async () => {
  let p = await open([base({ beefy: "asleep", beefy_data: "stale", downloads: [{ state: "downloading", kind: "Movie", quality: null, items: 1, seasons: 0, episodes: 0 }], downloads_as_of: NOW - 2 * 3600 })]);
  assert.match(await p.text("#downloads"), /as of 12:00 /);
  await p.ctx.close();
  p = await open([base({ beefy: "asleep", beefy_data: "stale", downloads: [], downloads_as_of: Date.UTC(2026, 10, 11, 21, 40) / 1000 })]);
  assert.match(await p.text("#downloads"), /as of yesterday 22:40/);
  await p.ctx.close();
  p = await open([base({ beefy: "asleep", beefy_data: "stale", downloads: [], downloads_as_of: Date.UTC(2026, 10, 9, 21, 40) / 1000 })]);
  assert.match(await p.text("#downloads"), /as of Mon,? 9 Nov 22:40/);
  await p.ctx.close();
});

test("the gate banner names the part that failed", async () => {
  const p = await open([base({ downloads_failed: true })]);
  assert.equal(await p.page.locator("#gate").isVisible(), true);
  assert.match(await p.text("#gate"), /beefy downloads unavailable/);
  await p.ctx.close();
});

test("waking and broken are not asleep", async () => {
  let p = await open([base({ beefy: "waking", beefy_data: "none", watching: [] })]);
  assert.match(await p.text("#watching"), /waking up/);
  assert.match(await p.text("#beefy"), /waking/);
  await p.ctx.close();
  p = await open([base({ beefy: "broken", beefy_data: "none", watching: null })]);
  assert.match(await p.text("#watching"), /did not wake/);
  await p.ctx.close();
});

test("an awake beefy without live data is asked again after 5 s, not 30 s", async () => {
  const p = await open([base({ beefy_data: "none", watching: null, beefy_starting: true }), base()]);
  assert.equal(p.calls.n, 1);
  assert.match(await p.text("#watching"), /starting/);
  await p.page.clock.runFor(5500);
  await p.page.waitForFunction(() => document.getElementById("watching").textContent.includes("nobody watching"));
  assert.equal(p.calls.n, 2);
  await p.page.clock.runFor(20000);
  assert.equal(p.calls.n, 2, "live: back to every 30 s");
  await p.ctx.close();
});

test("queued, stalled and paused queue items and audiobook problems get their own rows", async () => {
  const d = (state) => ({ state, kind: "Movie", quality: null, items: 1, seasons: 0, episodes: 0 });
  const p = await open([base({ downloads: [d("queued"), d("stalled"), d("paused")], audiobook_downloads: { downloading: 0, queued: 0, paused: 1, problem: 2 } })]);
  const t = await p.text("#downloads");
  for (const want of [/queued/, /stalled/, /paused/, /Audiobook\s*problem/]) assert.match(t, want);
  assert.equal(await p.page.locator("#downloads tr").count(), 5);
  await p.ctx.close();
});

test("audiobook requests: open and failed get their own rows, unavailable is named", async () => {
  let p = await open([base({ downloads: [], audiobook_requests: { open: 3, failed: 1 } })]);
  const rows = await p.page.locator("#downloads tr").evaluateAll((rs) => rs.map((r) => r.innerText.replace(/\s+/g, " ").trim()));
  assert.deepEqual(rows, ["📚 Audiobook requested, no download yet 3", "⚠️ Audiobook request failed, no download found 1"]);
  assert.doesNotMatch(await p.text("#downloads"), /nothing downloading/);
  await p.ctx.close();
  p = await open([base({ downloads: [], audiobook_requests: { open: 0, failed: 0 } })]);
  assert.equal(await p.page.locator("#downloads tr").count(), 0, "zero: no rows");
  assert.doesNotMatch(await p.text("#downloads"), /audiobook requests unavailable/);
  await p.ctx.close();
  p = await open([base({ downloads: [], audiobook_requests: null })]);
  assert.match(await p.text("#downloads"), /❔ audiobook requests unavailable/);
  await p.ctx.close();
});

test("gaps in the downloads are named", async () => {
  const p = await open([base({ downloads: [], downloads_gaps: { series_unavailable: true, night_unavailable: true, truncated: true }, streams_series_unavailable: true })]);
  const t = await p.text("#downloads");
  assert.match(t, /more in the queue than shown/);
  assert.match(t, /series list unavailable/);
  assert.match(t, /night list unavailable/);
  await p.ctx.close();
});

const W = (kind, mode, paused, n) => ({ kind, quality: null, mode, paused, n });
const D = (state, kind, items, extra) => Object.assign({ state, kind, quality: null, items, seasons: 0, episodes: 0 }, extra);

test("the headline sums up who is on and what moves", async () => {
  let p = await open([base({
    watching: [W("Movie", "direct play", false, 1), W("Episode", "transcode", false, 1), W("Anime", "direct play", true, 1), W("Music", "direct play", false, 1)],
    listening: { sessions: 1 },
    downloads: [D("downloading", "Movie", 2), D("downloading", "Episode", 1), D("waiting for night", "Movie", 4)],
    audiobook_downloads: { downloading: 1, queued: 0, paused: 0, problem: 0 },
  })]);
  assert.equal(await p.text("#headline"), "2 watching (1 transcoding) · 1 paused · 2 listening · 4 downloading");
  assert.equal(await p.text("#listening-n"), "2", "the Listening card counts what the headline counts");
  await p.ctx.close();
  p = await open([base({ beefy: "asleep", beefy_data: "stale", downloads: [D("waiting for release", "Movie", 3)], downloads_as_of: NOW - 60 })]);
  assert.equal(await p.text("#headline"), "All quiet");
  await p.ctx.close();
  p = await open([base({ beefy: "unknown", beefy_data: "none", watching: null, listening: { sessions: 1 } })]);
  assert.equal(await p.text("#headline"), "watching unknown · 1 listening");
  await p.ctx.close();
});

test("waiting for night says when the window opens", async () => {
  let p = await open([base({ downloads: [D("waiting for night", "Movie", 2)], night_open: false })]);
  assert.match(await p.text("#downloads"), /waiting for night · from 22:05/);
  await p.ctx.close();
  p = await open([base({ downloads: [D("waiting for night", "Movie", 2)], night_open: true })]);
  assert.match(await p.text("#downloads"), /night window open/);
  await p.ctx.close();
});

test("waiting for release is one folded line, not rows", async () => {
  const p = await open([base({ downloads: [D("downloading", "Movie", 1), D("waiting for release", "Movie", 6), D("waiting for release", "Episode", 3), D("waiting for release", "Anime", 1)] })]);
  assert.equal(await p.page.locator("#downloads > table tr").count(), 1);
  const fold = p.page.locator("#downloads details");
  assert.equal((await fold.locator("summary").innerText()).replace(/\s+/g, " ").trim(), "📅 waiting for release: 6 movies, 3 series, 1 anime");
  assert.equal(await fold.locator("tr").first().isVisible(), false, "collapsed");
  await fold.locator("summary").click();
  assert.equal(await fold.locator("tr").count(), 3);
  await p.ctx.close();
});

test("a failed refresh greys the page and says how to recover", async () => {
  const p = await open([base({ watching: [W("Movie", "direct play", false, 1)] }), 302]);
  assert.equal(await p.page.locator("main.stale").count(), 0);
  await p.page.clock.runFor(30500);
  await p.page.waitForSelector("main.stale");
  const t = await p.text("#stale");
  assert.match(t, /not updated since 14:00/);
  assert.match(t, /reload/);
  assert.equal(await p.page.locator("#stale a").getAttribute("href"), "./");
  await p.ctx.close();
});

test("a failed refresh is tried again after 5 s and the page recovers", async () => {
  const p = await open([base(), 302, base()]);
  await p.page.clock.runFor(30500);
  await p.page.waitForSelector("main.stale");
  assert.equal(p.calls.n, 2);
  await p.page.clock.runFor(5500);
  await p.page.waitForTimeout(300);
  assert.equal(p.calls.n, 3, "tried again after 5 s");
  assert.equal(await p.page.locator("main.stale").count(), 0);
  assert.equal(p.calls.pages, 1, "no reload needed");
  await p.ctx.close();
});

test("a second failure reloads the page to renew the sign-in, at most once per 2 min", async () => {
  const p = await open([base(), 302]);
  await p.page.clock.runFor(30500);
  await p.page.clock.runFor(5500);
  await p.page.waitForFunction(() => document.readyState === "complete" && document.getElementById("watching"));
  await p.page.waitForTimeout(300);
  assert.equal(p.calls.pages, 2, "reloaded once");
  await p.page.clock.runFor(45000);
  await p.page.waitForTimeout(300);
  assert.equal(p.calls.pages, 2, "no reload loop");
  await p.ctx.close();
});

test("a hidden tab never reloads itself", async () => {
  const p = await open([base(), 302]);
  await p.page.clock.runFor(30500);
  await p.page.waitForSelector("main.stale");
  await p.page.evaluate(() => { Object.defineProperty(document, "hidden", { value: true, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); });
  await p.page.clock.runFor(60000);
  assert.equal(p.calls.pages, 1);
  await p.ctx.close();
});

test("Watching and Downloads use the same kind labels", async () => {
  const p = await open([base({
    watching: [W("Episode", "direct play", false, 1), W("Live TV", "direct stream", false, 1), W("Audiobook", "direct play", false, 1)],
    downloads: [D("downloading", "Episode", 1, { seasons: 1, episodes: 2 })],
  })]);
  const w = await p.text("#watching");
  assert.match(w, /Series/);
  assert.doesNotMatch(w, /Episode/);
  assert.match(w, /Live TV/);
  assert.match(await p.text("#listening"), /Audiobook/, "Jellyfin audiobooks are listed under Listening");
  assert.match(await p.text("#downloads"), /Series/);
  assert.doesNotMatch(await p.text("#downloads"), /Anime series|1 title/);
  await p.ctx.close();
});

const PARTS = ["4K", "HDR", "subtitles", "audio"];
const LIM = { "4K": { n: 3, capped: false }, "HDR": { n: 2, capped: false }, "subtitles": { n: 5, capped: false }, "audio": { n: 16, capped: true } };
// marks("ok", "forces", ...) in the order 4K, HDR, subtitles, audio; limits from LIM unless `limits` is false
const MK = (states, limits = true) => states.map((state, i) => ({ part: PARTS[i], state, limit: limits ? LIM[PARTS[i]] : null }));
const TC = (kind, quality, mode, states, limit, extra) => Object.assign(W(kind, mode, false, 1), { quality, accel: mode === "transcode" ? "QSV" : null, reasons: [], marks: MK(states, limit !== undefined), limit: limit || null }, extra);

test("a transcode says on which encoder; reasons without a mark stay as plain words", async () => {
  const p = await open([base({ watching: [TC("Movie", "4K HDR", "transcode", ["ok", "forces", "forces", "ok"], { n: 2, capped: false, part: "HDR" }, { reasons: ["container", "subtitles", "HDR tone-mapping", "bitrate limit"] }),
    Object.assign(TC("Episode", "1080p SDR", "transcode", ["n/a", "n/a", "n/a", "ok"]), { accel: "software", reasons: ["video codec", "other"] })], limits_measured: NOW - 86400 })]);
  const rows = (await p.page.locator("#watching tr").allInnerTexts()).map((r) => r.replace(/\s+/g, " "));
  assert.match(rows[0], /transcode · configured encoder: QSV 4K ✅ HDR ❌ Subtitles ❌ Audio ✅ limit 2 at once \(HDR\) container, bitrate limit/, "HardwareAccelerationType is the server setting; subtitles and HDR are marks, not words");
  assert.doesNotMatch(rows[0], /tone-mapping|subtitles,/);
  assert.match(rows[1], /transcode · configured encoder: software 4K – HDR – Subtitles – Audio ✅ video codec, other/);
  assert.doesNotMatch(rows[1], /limit/, "nothing red: no part limit");
  await p.ctx.close();
});

test("the four marks: red forces, green fine, grey dash n/a, the limit in the hover", async () => {
  const p = await open([base({ watching: [TC("Movie", "4K HDR", "transcode", ["ok", "forces", "forces", "ok"], { n: 2, capped: false, part: "HDR" }),
    TC("Anime", "1080p SDR", "transcode (audio)", ["n/a", "n/a", "n/a", "forces"], { n: 16, capped: true, part: "audio" })], limits_measured: Date.UTC(2026, 10, 8, 12) / 1000 })]);
  const marks = p.page.locator("#watching tr").first().locator(".m");
  assert.deepEqual(await marks.evaluateAll((ms) => ms.map((m) => m.className)), ["m ok", "m bad", "m bad", "m ok"]);
  const tip = (i) => marks.nth(i).getAttribute("data-tip");
  assert.equal(await tip(1), "HDR → SDR tone-mapping forces this transcode. HDR tone-maps at once: up to 2 (measured 8 Nov).");
  assert.equal(await tip(2), "Picture subtitles are burned into the video. Subtitle burn-ins at once: up to 5 (measured 8 Nov).");
  assert.equal(await tip(0), "4K plays without scaling down. 4K transcodes at once: up to 3 (measured 8 Nov).");
  assert.equal(await tip(3), "Audio plays as it is. Audio conversions at once: at least 16 (measured 8 Nov).");
  const audio = p.page.locator("#watching tr").nth(1);
  assert.equal(await audio.locator(".m").first().getAttribute("data-tip"), "Not 4K: does not apply.");
  assert.equal(await audio.locator(".m").first().innerText(), "4K –");
  assert.match((await audio.innerText()).replace(/\s+/g, " "), /limit 16\+ at once \(audio\)/, "the run stopped at its top step: at least 16");
  await p.ctx.close();
});

test("before the first measurement the marks say so", async () => {
  const p = await open([base({ watching: [TC("Movie", "4K HDR", "transcode", ["ok", "forces", "n/a", "ok"])] })]);
  const t = (await p.page.locator("#watching tr").first().innerText()).replace(/\s+/g, " ");
  assert.match(t, /4K ✅ HDR ❌ Subtitles – Audio ✅ limit not measured yet/);
  assert.equal(await p.page.locator("#watching .m").nth(1).getAttribute("data-tip"), "HDR → SDR tone-mapping forces this transcode. Limit not measured yet.");
  await p.ctx.close();
});

test("a tap on a mark shows its limit on a phone", async () => {
  browser = browser || await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, timezoneId: "Europe/Zurich", locale: "en-GB" });
  const page = await ctx.newPage();
  await page.route("**/api/state", (r) => r.fulfill({ contentType: "application/json", body: JSON.stringify(base({ watching: [TC("Movie", "4K HDR", "transcode", ["ok", "forces", "forces", "ok"], { n: 2, capped: false, part: "HDR" })], limits_measured: NOW })) }));
  await page.route("http://activity.test/", (r) => r.fulfill({ contentType: "text/html", headers: { "content-security-policy": CSP }, body: PAGE }));
  await page.goto("http://activity.test/");
  const m = page.locator("#watching .m").nth(1);
  await m.waitFor();
  const shown = () => m.evaluate((e) => getComputedStyle(e, "::after").content);
  assert.equal(await shown(), "none", "hidden until tapped");
  await m.tap();
  assert.match(await shown(), /tone-mapping forces this transcode\. HDR tone-maps at once: up to 2/);
  await ctx.close();
});

test("direct plays get no marks", async () => {
  const p = await open([base({ watching: [Object.assign(W("Movie", "direct play", false, 1), { quality: "4K HDR", accel: null, reasons: [], marks: [], limit: null })] })]);
  assert.equal(await p.page.locator("#watching .m").count(), 0);
  assert.doesNotMatch(await p.text("#watching"), /limit/);
  await p.ctx.close();
});

test("bitrate, LAN or remote and people under Watching", async () => {
  let p = await open([base({ watching: [W("Movie", "direct play", false, 7)], watching_summary: { bitrate_kbps: 142960, lan: 4, remote: 3, people: 4 } })]);
  assert.match(await p.text("#watching"), /≈ 143 Mbit\/s · 4 LAN, 3 remote · 4 people on 7 streams/);
  await p.ctx.close();
  p = await open([base({ watching: [W("Movie", "direct play", false, 1)], watching_summary: { bitrate_kbps: null, lan: 0, remote: 1, people: 1 } })]);
  assert.match(await p.text("#watching"), /1 remote · 1 person on 1 stream/);
  assert.doesNotMatch(await p.text("#watching"), /Mbit/);
  await p.ctx.close();
});

test("download rows show the longest time and the size left", async () => {
  const p = await open([base({
    downloads: [D("downloading", "Movie", 1, { eta: 4205, left: 8000000000 }), D("problem", "Movie", 1, { eta: 60, left: 1000 }), D("stalled", "Movie", 1, { eta: null, left: 2000000000 })],
    audiobook_downloads: { downloading: 5, queued: 0, paused: 0, problem: 0, eta: 600, left: 170000000 },
  })]);
  const rows = await p.page.locator("#downloads tr").allInnerTexts();
  const row = (re) => rows.map((r) => r.replace(/\s+/g, " ")).find((r) => re.test(r)) || "";
  assert.match(row(/Movie downloading/), /~1 h 10 min left · 8\.0 GB to download/);
  assert.match(row(/stalled/), /2\.0 GB to download/);
  assert.doesNotMatch(row(/problem/), /left|to download/);
  assert.match(row(/Audiobook downloading/), /~10 min left · 170 MB to download/);
  await p.ctx.close();
});

test("Jellyfin music and audiobooks sit under Listening, not Watching", async () => {
  const p = await open([base({ watching: [W("Movie", "direct play", false, 1), W("Music", "direct play", false, 1)], listening: { sessions: 1 } })]);
  assert.equal(await p.text("#watching-n"), "1");
  assert.doesNotMatch(await p.text("#watching"), /Music/);
  assert.equal(await p.text("#listening-n"), "2");
  const l = await p.text("#listening");
  assert.match(l, /1 in Audiobookshelf/);
  assert.match(l, /Music/);
  assert.equal(await p.text("#headline"), "1 watching · 2 listening");
  await p.ctx.close();
});

test("audio-only transcodes are not counted as transcoding", async () => {
  const p = await open([base({ watching: [W("Movie", "transcode", false, 1), W("Episode", "transcode (audio)", false, 1)] })]);
  assert.equal(await p.text("#headline"), "2 watching (1 transcoding, 1 audio-only)");
  await p.ctx.close();
});

test("old downloads do not claim an open night window or a time left", async () => {
  const p = await open([base({ beefy: "asleep", beefy_data: "stale", night_open: true, downloads_as_of: NOW - 15 * 3600,
    downloads: [D("waiting for night", "Movie", 1), D("downloading", "Movie", 1, { eta: 600, left: 5e9 })] })]);
  const t = await p.text("#downloads");
  assert.match(t, /waiting for night/);
  assert.doesNotMatch(t, /night window open|from 22:05|left|to download/);
  await p.ctx.close();
});

test("a hidden tab cancels the pending quick refresh", async () => {
  const p = await open([base({ beefy_data: "none", watching: null }), base()]);
  assert.equal(p.calls.n, 1);
  await p.page.evaluate(() => { Object.defineProperty(document, "hidden", { value: true, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); });
  await p.page.clock.runFor(40000);
  assert.equal(p.calls.n, 1);
  await p.ctx.close();
});

test("a low bitrate shows in kbit/s", async () => {
  const p = await open([base({ watching: [W("Movie", "direct play", false, 1)], watching_summary: { bitrate_kbps: 320, lan: 1, remote: 0, people: 1 } })]);
  assert.match(await p.text("#watching"), /≈ 320 kbit\/s/);
  await p.ctx.close();
});

const GiB = 1024 ** 3;
const LOAD = { updated: NOW - 20, cpu_pct: 23.1, jellyfin_cpu_pct: 18.0, gpu_pct: 41.0, mem_used_bytes: 9.2 * GiB, mem_total_bytes: 61.4 * GiB, jellyfin_mem_bytes: 1.04 * GiB, up_kbps: 27013 };

test("beefy's load is one compact row under Watching", async () => {
  let p = await open([base({ watching: [W("Movie", "direct play", false, 2)], watching_summary: { bitrate_kbps: 27218, lan: 0, remote: 2, people: 2 }, beefy_resources: LOAD })]);
  assert.equal(await p.text("#watching .load"), "CPU 23 % (Jellyfin 18 %) · GPU 41 % · RAM 9.2 / 61 GiB (Jellyfin 1.0 GiB) · ↑ 27 Mbit/s");
  assert.match(await p.page.locator("#watching .load").getAttribute("title"), /last minute/);
  assert.deepEqual(p.errors, []);
  await p.ctx.close();
  p = await open([base({ beefy_resources: { updated: NOW, cpu_pct: 3.04, jellyfin_cpu_pct: null, gpu_pct: null, mem_used_bytes: null, mem_total_bytes: null, jellyfin_mem_bytes: null, up_kbps: 640 } })]);
  assert.equal(await p.text("#watching .load"), "CPU 3 % · ↑ 640 kbit/s", "unknown figures are left out, also with nobody watching");
  await p.ctx.close();
});

test("no load row while beefy sleeps or has no figures", async () => {
  let p = await open([base({ beefy: "asleep", beefy_data: "stale", beefy_resources: null })]);
  assert.match(await p.text("#watching"), /beefy asleep/);
  assert.equal(await p.page.locator("#watching .load").count(), 0);
  await p.ctx.close();
  p = await open([base({ watching: [W("Movie", "direct play", false, 1)] })]);
  assert.equal(await p.page.locator("#watching .load").count(), 0);
  await p.ctx.close();
});

test("beefy's GPU and Jellyfin CPU name what measured ffmpeg runs account for", async () => {
  let p = await open([base({ beefy_resources: { ...LOAD, cpu_pct: 13, jellyfin_cpu_pct: 5, gpu_pct: 24, streams_cpu_pct: 0.4, streams_gpu_pct: 0, background: [{ task: "preview images", cpu_pct: 4.2, gpu_pct: 22.3 }] } })]);
  assert.equal(await p.text("#watching .load"), "CPU 13 % (Jellyfin 5 %: streams 0.4 %, background: preview images 4.2 %) · GPU 24 % (background: preview images 22 %) · RAM 9.2 / 61 GiB (Jellyfin 1.0 GiB) · ↑ 27 Mbit/s");
  await p.ctx.close();
  p = await open([base({ beefy_resources: { ...LOAD, jellyfin_cpu_pct: 5, gpu_pct: 24, streams_cpu_pct: 0, streams_gpu_pct: 0, background: [] } })]);
  assert.match(await p.text("#watching .load"), /GPU 24 % \(not Jellyfin's ffmpeg\)/, "measured, nothing of Jellyfin's ffmpeg on the GPU");
  await p.ctx.close();
});

const SL = (kind, quality, mode, paused, cpu, gpu, kbps) => ({ kind, quality, mode, paused, cpu_pct: cpu, gpu_pct: gpu, kbps });

test("one line per stream under Watching, with only what was measured", async () => {
  const p = await open([base({
    watching: [W("Movie", "direct play", false, 1), W("Movie", "transcode", false, 1)], beefy_resources: LOAD,
    stream_loads: [SL("Movie", "4K HDR", "direct play", false, null, null, 18000), SL("Movie", "1080p SDR", "transcode", false, 34.2, 41, 8000),
      SL("Episode", "1080p HDR", "direct stream", false, 0.31, null, 12000), SL("Movie", "4K HDR", "direct play", true, null, null, null),
      SL("Music", null, "direct play", false, null, null, 320)],
  })]);
  const lines = await p.page.locator("#watching ul.each li").allInnerTexts();
  assert.deepEqual(lines.map((l) => l.replace(/\s+/g, " ")), [
    "Stream 1 · 4K HDR direct play · ≈ ↑ 18 Mbit/s",
    "Stream 2 · 1080p SDR transcode · CPU 34 % · GPU 41 % · ≈ ↑ 8 Mbit/s",
    "Stream 3 · 1080p HDR direct stream · CPU 0.3 % · ≈ ↑ 12 Mbit/s",
    "Stream 4 · 4K HDR direct play · paused",
  ], "direct play has no ffmpeg: no CPU; music goes to Listening");
  assert.match(await p.text("#listening"), /Listener 1 · Music · direct play · ≈ ↑ 320 kbit\/s/);
  assert.deepEqual(p.errors, []);
  await p.ctx.close();
});

test("Listening shows Audiobookshelf's load and one line per listener", async () => {
  const p = await open([base({
    listening: { sessions: 2, modes: ["direct play", "transcode"] },
    fastpi_load: { audiobookshelf: { cpu_pct: 0.42, mem_bytes: 45 * 1024 ** 2, up_kbps: 96, down_kbps: null }, downloads: null },
  })]);
  assert.equal(await p.text("#listening .load"), "Audiobookshelf · CPU 0.4 % · RAM 45 MiB · ↑ 96 kbit/s");
  assert.deepEqual(await p.page.locator("#listening ul.each li").allInnerTexts(), ["Listener 1 · direct play", "Listener 2 · transcode"]);
  await p.ctx.close();
});

const DL_LOAD = { ...LOAD, dl_cpu_pct: 22.04, dl_mem_bytes: 1.1 * GiB, dl_down_kbps: 432000, disk_write_kbps: 960000, sab_post: "unpacking" };
const DL = (state) => ({ state, kind: "Movie", quality: null, items: 1, seasons: 0, episodes: 0, eta: null, left: null });

test("download load lines lead the Downloads card only while something downloads", async () => {
  let p = await open([base({
    beefy_resources: DL_LOAD, downloads: [DL("downloading")],
    audiobook_downloads: { downloading: 1, queued: 0, paused: 0, problem: 0, eta: 60, left: 5e6 },
    fastpi_load: { audiobookshelf: null, downloads: { cpu_pct: 33.4, mem_bytes: 147 * 1024 ** 2, up_kbps: null, down_kbps: 54000 } },
  })]);
  const loads = await p.page.locator("#downloads .load").allInnerTexts();
  assert.deepEqual(loads.map((l) => l.replace(/\s+/g, " ")), [
    "beefy · ↓ 54 MB/s · SAB unpacking · CPU 22 % · RAM 1.1 GiB · disk write 120 MB/s",
    "fastpi audiobooks · ↓ 6.8 MB/s · CPU 33 % · RAM 147 MiB",
  ]);
  assert.equal(await p.page.locator("#downloads > :first-child").getAttribute("class"), "note load", "totals first");
  await p.ctx.close();
  p = await open([base({
    beefy_resources: { ...DL_LOAD, dl_down_kbps: 300, sab_post: null }, downloads: [DL("paused"), DL("waiting for night")],
    fastpi_load: { audiobookshelf: null, downloads: { cpu_pct: 1, mem_bytes: 1, up_kbps: null, down_kbps: 40 } },
  })]);
  assert.equal(await p.page.locator("#downloads .load").count(), 0, "nothing downloading: no load lines");
  await p.ctx.close();
  p = await open([base({ beefy_resources: { ...DL_LOAD, dl_down_kbps: 0 }, downloads: [DL("importing")] })]);
  assert.equal(await p.text("#downloads .load"), "beefy · ↓ 0.0 MB/s · SAB unpacking · CPU 22 % · RAM 1.1 GiB · disk write 120 MB/s", "importing: the unpack shows");
  await p.ctx.close();
});

test("the favicons are linked and load under the CSP", async () => {
  const p = await open([base()]);
  const links = await p.page.evaluate(() => [...document.querySelectorAll("link[rel~=icon], link[rel=apple-touch-icon]")].map((l) => l.rel + " " + l.getAttribute("href") + " " + (l.getAttribute("sizes") || l.type || "")));
  assert.deepEqual(links, ["icon favicon.svg image/svg+xml", "icon icons/favicon-32x32.png 32x32", "icon icons/favicon-16x16.png 16x16", "apple-touch-icon icons/apple-touch-icon.png "]);
  const loaded = await p.page.evaluate(() => new Promise((ok) => { const i = new Image(); i.onload = () => ok(i.naturalWidth > 0); i.onerror = () => ok(false); i.src = "favicon.svg"; }));
  assert.equal(loaded, true, "img-src 'self'");
  assert.deepEqual(p.errors, []);
  await p.ctx.close();
});

const DISK = (kind, n, over) => Object.assign({ kind, n, busy_pct: 0, read_kbps: 0, write_kbps: 0, asleep: false, used_bytes: null, total_bytes: null, yellow_pct: null, orange_pct: null, limit_pct: null, busy_hist: [] }, over);
const SSD_LIMITS = { yellow_pct: 70, orange_pct: 75, limit_pct: 80 };
const RES = {
  updated: NOW - 20, cpu_pct: 23.1, gpu_pct: 41.0, mem_used_bytes: 9878000000, mem_total_bytes: 65882521600, up_kbps: 27013, down_kbps: 1888,
  cores_pct: [75.0, 10.0, 2.5], swap_used_bytes: 48234496, swap_total_bytes: 8589930496, background: [],
  disks: [
    DISK("ssd", 1, { busy_pct: 50, read_kbps: 1638, write_kbps: 12288, used_bytes: 6374687449088, total_bytes: 7937302708224, ...SSD_LIMITS, busy_hist: [1, null, 50] }),
    DISK("ssd", 2, { busy_pct: 0.1, read_kbps: 2, write_kbps: 2183, used_bytes: 906611556352, total_bytes: 7937302708224, ...SSD_LIMITS }),
    DISK("hdd", 1, { asleep: true, used_bytes: 574425268224, total_bytes: 29998208495616, yellow_pct: 80, orange_pct: 85, limit_pct: 90 }),
  ],
  hist: { cpu_pct: [3, 23.1], mem_pct: [14, 15], gpu_pct: [null, 41], down_kbps: [900, 1888], up_kbps: [100, 27013] },
};
const FASTPI_HOST = { cpu_pct: 71.0, cores_pct: [59, 90.1, 80.3, 54.2], mem_used_bytes: 6228869120, mem_total_bytes: 8453947392, swap_used_bytes: 4642357248, swap_total_bytes: 10737401856, disks: [{ disk: "nvme", used_bytes: 252914872320, total_bytes: 477981716480 }, { disk: "seagate-red", used_bytes: 273804165120, total_bytes: 1970545786880 }, { disk: "seagate-black", used_bytes: 408021393408, total_bytes: 1970545786880 }] };
const rows = (p, host) => p.page.locator(`#resources [data-host=${host}] .r`).evaluateAll((rs) => rs.map((r) => r.innerText.replace(/\s+/g, " ").trim()));

test("the Resources card leads the page: beefy's CPU, RAM, swap, GPU, net and each pool disk, then fastpi", async () => {
  const p = await open([base({ beefy_resources: RES, fastpi_load: { audiobookshelf: null, downloads: null, host: FASTPI_HOST } })]);
  assert.equal(await p.page.locator("main > section").first().getAttribute("id"), "resources");
  assert.deepEqual(await rows(p, "beefy"), [
    "CPU 23 % busiest core 75 %",
    "RAM 9.2 / 61 GiB",
    "Swap 46 MiB / 8.0 GiB",
    "GPU 41 %",
    "Net ↓ 1.9 · ↑ 27 Mbit/s",
    "SSD 1 50 % R 0.2 · W 1.5 MB/s 80 % used · limit 80 % reached",
    "SSD 2 0.1 % R 0.0 · W 0.3 MB/s 11 % used · 5.4 TB free to the 80 % limit",
    "HDD 1 💤 asleep 1.9 % used · 26 TB free to the 90 % limit",
  ]);
  assert.deepEqual(await rows(p, "fastpi"), ["CPU 71 % busiest core 90 %", "RAM 5.8 / 7.9 GiB", "Swap 4.3 / 10 GiB", "NVMe 53 % used · 225 GB free", "HDD red · downloads 14 % used · 1.7 TB free", "HDD black · library 21 % used · 1.6 TB free"]);
  assert.deepEqual(await p.page.locator("#resources .host h3").allInnerTexts(), ["🖥️ beefy · last minute", "🍓 fastpi · last 10 s"], "each host its own box with a bold header");
  assert.equal(await p.page.locator("#resources .host[data-host=beefy] .r").count() + await p.page.locator("#resources .host[data-host=fastpi] .r").count(), await p.page.locator("#resources .r").count(), "every row inside its host's box");
  assert.deepEqual(await p.page.locator("#resources [data-host=beefy] .space").evaluateAll((m) => m.map((x) => x.getAttribute("data-level"))), ["full", "ok", "ok"], "the indexer bar's levels");
  assert.equal(await p.page.locator("#resources [data-host=beefy] .cores rect:not(.bg)").count(), 3, "one bar per core");
  assert.equal(await p.page.locator("#resources [data-host=beefy] .spark").count(), 4, "CPU, RAM, net and SSD 1: the series with two points or more (GPU has one)");
  assert.deepEqual(p.errors, []);
  await p.ctx.close();
});

test("the Resources card fits a phone without scrolling sideways", async () => {
  const p = await open([base({ beefy_resources: RES, fastpi_load: { audiobookshelf: null, downloads: null, host: FASTPI_HOST } })]);
  assert.equal(await p.page.evaluate(() => document.documentElement.scrollWidth), 390);
  await p.ctx.close();
});

test("a sleeping beefy has no live figures, fastpi still shows", async () => {
  let p = await open([base({ beefy: "asleep", beefy_data: "stale", beefy_resources: null, fastpi_load: { audiobookshelf: null, downloads: null, host: FASTPI_HOST } })]);
  assert.equal(await p.text("#resources [data-host=beefy]"), "🖥️ beefy · 💤 asleep — not woken for this", "asleep: the header line only");
  assert.equal((await rows(p, "fastpi")).length, 6);
  await p.ctx.close();
  p = await open([base({ beefy_resources: null, fastpi_load: null })]);
  assert.equal(await p.text("#resources [data-host=beefy]"), "🖥️ beefy · ❔ figures unavailable");
  assert.equal(await p.text("#resources [data-host=fastpi]"), "🍓 fastpi · ❔ figures unavailable");
  await p.ctx.close();
});

test("admins see the title in bold before the category; users see the rows unchanged", async () => {
  const tc = { kind: "Episode", quality: "1080p SDR", mode: "transcode", paused: false, n: 1, accel: "QSV", reasons: ["subtitles"], marks: [{ part: "subtitles", state: "forces", limit: { n: 9, capped: false } }], limit: { n: 9, capped: false, part: "subtitles" } };
  const admin = base({
    watching: [{ ...tc, title: "Fixture Show S01E03" }, { kind: "Music", quality: null, mode: "direct play", paused: false, n: 1, title: "Fixture Band – Fixture Album" }],
    listening: { sessions: 1, modes: ["direct play"], titles: ["Fixture Book"] },
  });
  let p = await open([admin]);
  assert.equal(await p.page.locator("#watching td b.title").first().innerText(), "Fixture Show S01E03");
  assert.match(await p.text("#watching tr"), /^▶️ Fixture Show S01E03 · Series · 1080p SDR transcode/);
  assert.equal(await p.page.locator("#listening td b.title").innerText(), "Fixture Band – Fixture Album");
  assert.match(await p.text("#listening"), /Listener 1 · Fixture Book · direct play/);
  assert.equal(await p.page.locator("#listening ul.each b.title").first().innerText(), "Fixture Book");
  await p.ctx.close();
  p = await open([base({ watching: [tc], listening: { sessions: 1, modes: ["direct play"] } })]);
  assert.equal(await p.page.locator("b.title").count(), 0);
  assert.match(await p.text("#watching tr"), /^▶️ Series · 1080p SDR transcode/);
  assert.match(await p.text("#listening"), /Listener 1 · direct play/);
  await p.ctx.close();
});

test("the headroom line leads Watching: transcodes left and what remote plays send of the measured upload", async () => {
  const tc = { kind: "Movie", quality: "4K HDR", mode: "transcode", paused: false, n: 1, accel: "QSV", reasons: ["HDR tone-mapping"], marks: [], limit: { n: 4, capped: false, part: "HDR" } };
  const summary = { bitrate_kbps: 30000, lan: 1, remote: 1, people: 2, remote_kbps: 12400 };
  let p = await open([base({ watching: [tc], watching_summary: summary, headroom: { n: 3, at_least: false, usual: null }, upload: { kbps: 48213, at: NOW - 86400 } })]);
  assert.equal(await p.text("#watching > p.headroom"), "room for ~3 more like the heaviest one now · direct plays: ↑ 12 of 48 Mbit/s");
  assert.equal(await p.page.locator("#watching > :first-child").getAttribute("class"), "note headroom", "at the top of the card");
  await p.ctx.close();
  p = await open([base({ watching: [{ ...tc, mode: "transcode (audio)", limit: { n: 24, capped: true, part: "audio" } }], watching_summary: { ...summary, remote_kbps: null }, headroom: { n: 23, at_least: true, usual: null } })]);
  assert.equal(await p.text("#watching > p.headroom"), "room for ~23+ more like the heaviest one now · direct plays: ↑ 0 Mbit/s · upload not measured yet");
  await p.ctx.close();
  p = await open([base({ watching: [], watching_summary: { ...summary, remote_kbps: null }, headroom: { n: 9, at_least: false, usual: "subtitles" }, upload: { kbps: 48213, at: NOW } })]);
  assert.equal(await p.text("#watching > p.headroom"), "room for ~9 transcodes like the usual ones (subtitles) · direct plays: ↑ 0 of 48 Mbit/s");
  await p.ctx.close();
  p = await open([base({ watching: [], watching_summary: { ...summary, remote_kbps: null }, headroom: { n: 9, at_least: false, usual: null }, upload: { kbps: 48213, at: NOW } })]);
  assert.equal(await p.text("#watching > p.headroom"), "room for ~9 transcodes · direct plays: ↑ 0 of 48 Mbit/s", "Prometheus failed: nothing extra");
  await p.ctx.close();
  p = await open([base({ beefy: "asleep", beefy_data: "stale", watching: [], headroom: null, upload: { kbps: 48213, at: NOW } })]);
  assert.equal(await p.page.locator("#watching > p.headroom").count(), 0, "asleep: no line");
  await p.ctx.close();
});
