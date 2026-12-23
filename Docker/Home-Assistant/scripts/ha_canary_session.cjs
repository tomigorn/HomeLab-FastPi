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
    if (current) await page.evaluate((id) => { document.querySelector("home-assistant").hass.callWS({ type: "auth/delete_refresh_token", refresh_token_id: id }).catch(() => {}); }, current.id);
    await sleep(1500);
    process.stdout.write("DELETED " + tokens.length + "\n");
  } catch (e) {
    process.stderr.write("LOGIN_FAIL " + e.message + "\n");
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
})();
