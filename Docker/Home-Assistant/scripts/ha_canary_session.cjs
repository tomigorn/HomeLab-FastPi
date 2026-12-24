// Canary HA session for live-check: SSO login, prints "TOKEN <access token>", waits for a line on stdin, then deletes all of the canary's HA refresh tokens and prints "DELETED <n>".
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");
const { login } = require("/home/pi/Projects/Docker/Authentik/scripts/canary_browser_login.cjs");
const HA = "https://ha.holy-grail.ch/";
const TOTP_STATE = path.join(process.env.HOME, ".local/state/canary-totp-counter");

const step = () => Math.floor(Date.now() / 30000);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function lastStep() {
  try { return parseInt(fs.readFileSync(TOTP_STATE, "utf8"), 10) || -1; } catch { return -1; }
}

async function haReady(page) {
  for (let i = 0; i < 60; i++) {
    const ok = await page.evaluate(() => { const h = document.querySelector("home-assistant"); return !!(h && h.hass && h.hass.user && h.hass.auth); }).catch(() => false);
    if (ok) return;
    const finalize = await page.getByText(/continue on this device/i).first().isVisible().catch(() => false);
    if (finalize && process.env.CANARY_STRICT_DIRECT === "1") throw new Error("FINALIZE_PAGE: login stopped at 'Continue on this device' (" + page.url().split("?")[0] + ")");
    for (const label of [/continue/i, /log ?in/i, /sign ?in/i, /weiter/i, /anmelden/i]) {
      const b = page.getByRole("button", { name: label }).or(page.getByRole("link", { name: label })).first();
      if (await b.isVisible().catch(() => false)) { await b.click().catch(() => {}); break; }
    }
    await sleep(1000);
  }
  throw new Error("HA frontend did not load at " + page.url().split("?")[0]);
}

(async () => {
  const browser = await chromium.launch();
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  try {
    while (step() <= lastStep()) await sleep(1000);
    try { await login(ctx); } finally { fs.mkdirSync(path.dirname(TOTP_STATE), { recursive: true }); fs.writeFileSync(TOTP_STATE, String(step())); }
    await page.goto(HA, { waitUntil: "domcontentloaded" });
    await haReady(page);
    const user = await page.evaluate(() => document.querySelector("home-assistant").hass.user);
    if (user.is_admin) throw new Error("canary is an HA admin, refusing");
    const token = await page.evaluate(() => document.querySelector("home-assistant").hass.auth.data.access_token);
    process.stdout.write("TOKEN " + token + "\n");
    await new Promise((r) => { process.stdin.once("data", r); process.stdin.once("end", r); });
    const tokens = await page.evaluate(() => document.querySelector("home-assistant").hass.callWS({ type: "auth/refresh_tokens" }));
    const others = tokens.filter((t) => !t.is_current), current = tokens.find((t) => t.is_current);
    for (const t of others) await page.evaluate((id) => document.querySelector("home-assistant").hass.callWS({ type: "auth/delete_refresh_token", refresh_token_id: id }), t.id);
    // stop the frontend's connection for good: once its session is gone it would retry with it and HA logs a failed login
    await page.evaluate(() => { const c = document.querySelector("home-assistant").hass.connection; c.suspendReconnectUntil(new Promise(() => {})); c.suspend(); });
    let last = "no current session";
    if (current) last = await page.evaluate(({ id, tok }) => new Promise((resolve) => {
      const ws = new WebSocket(location.origin.replace(/^http/, "ws") + "/api/websocket");
      let sent = false;
      // HA closes the socket as soon as its own session is deleted, often before the result
      ws.onclose = () => resolve(sent ? "ok" : "closed before delete");
      ws.onmessage = (m) => {
        const d = JSON.parse(m.data);
        if (d.type === "auth_required") ws.send(JSON.stringify({ type: "auth", access_token: tok }));
        else if (d.type === "auth_ok") { sent = true; ws.send(JSON.stringify({ id: 1, type: "auth/delete_refresh_token", refresh_token_id: id })); }
        else if (d.id === 1) { ws.close(); resolve(d.success ? "ok" : "refused " + JSON.stringify(d.error)); }
        else resolve("unexpected " + d.type);
      };
      ws.onerror = () => resolve("websocket error");
      setTimeout(() => resolve("timeout"), 10000);
    }), { id: current.id, tok: token });
    if (last !== "ok" && current) process.stderr.write("current session delete: " + last + "\n");
    process.stdout.write((last === "ok" ? "DELETED " : "NOT_DELETED ") + tokens.length + "\n");
  } catch (e) {
    process.stderr.write("LOGIN_FAIL " + e.message + "\n");
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
})();
