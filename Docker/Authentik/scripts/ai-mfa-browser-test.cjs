// AI chat login as the canary in a real browser, through the direct path (spec docs/specs/ai-mfa-sessions.md). Never prints a secret, code or cookie value.
//   node ai-mfa-browser-test.cjs enrol|login|fromother|wrong [out-dir]
// enrol: canary has no authenticator, expects the authenticator-app setup, enrols from the shown secret.  login: canary's own TOTP.  fromother: signs in on the normal login first, then opens the AI (the 14-day re-check).  wrong: one wrong code, expects refusal.
// Prints STAGE lines, CODES_ASKED, COOKIE flags, RESULT. Canary enable/disable and groups are the caller's job.
const { chromium } = require("/home/pi/development/private/claude-config/tools/browser/node_modules/playwright");
const { createHmac } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { Resolver } = require("node:dns").promises;

const [mode = "login", out = "/home/pi/.cache/claude-work/ai-mfa"] = process.argv.slice(2);
const STATE = path.join(process.env.HOME, ".local/state/canary-totp-counter");

const env = {};
for (const l of fs.readFileSync("/home/pi/Projects/Docker/Authentik/secrets/canary.env", "utf8").split("\n")) {
  const i = l.indexOf("=");
  if (i > 0) env[l.slice(0, i)] = l.slice(i + 1).trim();
}

function totp(b32, counter) {
  const a = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const c of b32.replace(/=+$/, "").toUpperCase()) bits += a.indexOf(c).toString(2).padStart(5, "0");
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const buf = Buffer.alloc(8);
  buf.writeBigUInt64BE(BigInt(counter));
  const mac = createHmac("sha1", key).update(buf).digest();
  const off = mac[mac.length - 1] & 0x0f;
  return String((mac.readUInt32BE(off) & 0x7fffffff) % 1000000).padStart(6, "0");
}

let lastCounter = -1;
try { lastCounter = Number(fs.readFileSync(STATE, "utf8")); } catch {}
async function freshCode(page, b32) {
  let counter = Math.floor(Date.now() / 30000);
  if (counter <= lastCounter) {
    await page.waitForTimeout((lastCounter + 1) * 30000 - Date.now() + 500);
    counter = lastCounter + 1;
  }
  lastCounter = counter;
  fs.mkdirSync(path.dirname(STATE), { recursive: true });
  fs.writeFileSync(STATE, String(counter));
  return totp(b32, counter);
}

const visible = async (page, sel) => { const e = page.locator(sel).first(); return (await e.count()) > 0 && (await e.isVisible()); };

// The home IP from the public DNS of the home DDNS name (Docker/DDNS/.env HOME_DDNS; not in this public repo).
async function homeIp() {
  let host = process.env.HOME_DDNS;
  if (!host) { try { host = (fs.readFileSync("/home/pi/Projects/Docker/DDNS/.env", "utf8").match(/^HOME_DDNS=(.+)$/m) || [])[1]?.trim(); } catch {} }
  if (!host) throw new Error("HOME_DDNS not set (Docker/DDNS/.env)");
  const r = new Resolver();
  r.setServers(["1.1.1.1"]);
  return (await r.resolve4(host)).at(-1);
}

(async () => {
  const IP = await homeIp();
  const browser = await chromium.launch({ args: [`--host-resolver-rules=MAP ai.holy-grail.ch ${IP}, MAP sso.holy-grail.ch ${IP}`] });
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const page = await ctx.newPage();
  let component = "", enrolSecret = null, codesAsked = 0, wrongSent = false, refused = false;
  const assetRedirects = new Set();
  page.on("response", async (r) => {
    if (!r.url().includes("/api/v3/flows/executor/")) return;
    try {
      const j = await r.json();
      if (j.component && j.component !== component) {
        component = j.component;
        console.log(`STAGE ${new URL(r.url()).pathname.split("/")[5]} ${component}`);
      }
      if (j.component === "ak-stage-authenticator-totp" && j.config_url) enrolSecret = new URL(j.config_url).searchParams.get("secret");
      if (j.response_errors && Object.keys(j.response_errors).length) {
        const errs = JSON.stringify(j.response_errors);
        refused = errs.includes("Empty response") ? refused : true;
        console.log(`REFUSED ${r.request().method()} ${Object.entries(j.response_errors).map(([k, v]) => `${k}: ${v.map((e) => e.string).join("; ")}`).join(" | ")}`);
      }
    } catch {}
  });
  // A login-page asset (logo, icon under /files/) answered with a redirect starts a second authorize in the same session, which replaces the open flow ("No compatible device class allowed").
  page.on("response", (r) => {
    const u = new URL(r.url());
    if (u.host === "sso.holy-grail.ch" && u.pathname.startsWith("/files/") && r.status() >= 300 && r.status() < 400) assetRedirects.add(u.pathname);
  });
  let rc = 1;
  try {
    if (mode === "fromother") await page.goto("https://sso.holy-grail.ch/if/flow/default-authentication-flow/?next=%2Fif%2Fuser%2F", { waitUntil: "networkidle", timeout: 45000 });
    let other = mode === "fromother";
    if (!other) await page.goto("https://ai.holy-grail.ch/", { waitUntil: "networkidle", timeout: 45000 });
    for (let step = 0; step < 25; step++) {
      await page.waitForLoadState("networkidle").catch(() => {});
      const u = new URL(page.url());
      if (other && u.pathname.startsWith("/if/user")) {
        console.log("OTHER_LOGIN_DONE");
        if (process.env.HOOK) console.log(require("node:child_process").execSync(process.env.HOOK).toString().trim());
        other = false;
        await page.goto("https://ai.holy-grail.ch/", { waitUntil: "networkidle", timeout: 45000 });
        continue;
      }
      if (u.host === "ai.holy-grail.ch") {
        if (u.pathname.startsWith("/auth")) {
          const btn = page.locator('button:has-text("Holy Grail")').first();
          if (await btn.count()) { await btn.click(); await page.waitForTimeout(2000); continue; }
        } else if (await page.locator("#chat-input, textarea, [contenteditable=true]").first().isVisible().catch(() => false)) break;
        await page.waitForTimeout(1500);
        continue;
      }
      if (mode === "wrong" && wrongSent) { await page.waitForTimeout(3000); break; }
      if (await visible(page, 'input[name="uidField"]')) {
        await page.fill('input[name="uidField"]', env.CANARY_USERNAME);
        if (await visible(page, 'input[name="password"]')) await page.fill('input[name="password"]', env.CANARY_PASSWORD);
        await page.locator('button[type="submit"]').first().click();
      } else if (await visible(page, 'input[name="password"]')) {
        await page.fill('input[name="password"]', env.CANARY_PASSWORD);
        await page.locator('button[type="submit"]').first().click();
      } else if (await visible(page, 'input[name="code"]')) {
        if (++codesAsked > 3) throw new Error("asked for a code more than 3 times");
        if (refused === true && mode !== "wrong") throw new Error("a code was refused; stopped before the lockout policy counts more failures");
        let code;
        if (mode === "wrong") { code = "000000"; wrongSent = true; }
        else if (component === "ak-stage-authenticator-totp") {
          if (!enrolSecret) throw new Error("setup page without secret");
          code = await freshCode(page, enrolSecret);
        } else code = await freshCode(page, enrolSecret || env.CANARY_TOTP_B32);
        console.log(`CODE_PAGE ${component}`);
        await page.fill('input[name="code"]', code);
        await page.locator('button[type="submit"]').first().click();
      } else if (await visible(page, 'button:text-is("No")')) {
        await page.locator('button:text-is("No")').first().click();
      } else await page.waitForTimeout(1000);
      await page.waitForTimeout(1500);
    }
    await page.waitForTimeout(2000);
    const u = new URL(page.url());
    await page.screenshot({ path: `${out}/ai-mfa-${mode}.png` });
    console.log(`CODES_ASKED ${codesAsked} ENROLLED ${enrolSecret ? "yes" : "no"}`);
    for (const c of await ctx.cookies()) console.log(`COOKIE ${c.domain} ${c.name} secure=${c.secure} httpOnly=${c.httpOnly} sameSite=${c.sameSite} expires_h=${c.expires > 0 ? ((c.expires - Date.now() / 1000) / 3600).toFixed(1) : "session"}`);
    const onChat = u.host === "ai.holy-grail.ch" && !u.pathname.startsWith("/auth");
    console.log(`URL ${u.host}${u.pathname}`);
    for (const a of assetRedirects) console.log(`ASSET_REDIRECT ${a}`);
    if (mode === "wrong") rc = refused === true && !onChat ? 0 : 1;
    else rc = onChat && !refused && assetRedirects.size === 0 ? 0 : 1;
  } catch (e) {
    console.log(`ERROR ${e.message.split("\n")[0]}`);
    await page.screenshot({ path: `${out}/ai-mfa-${mode}-error.png` }).catch(() => {});
  } finally {
    await browser.close();
  }
  console.log(`RESULT ${rc === 0 ? "PASS" : "FAIL"} ${mode}`);
  process.exitCode = rc;
})();
