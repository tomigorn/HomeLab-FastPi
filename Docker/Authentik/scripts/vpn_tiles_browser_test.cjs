#!/usr/bin/env node
// Real logged-in check of the VPN hint: canary login, from the public path (outside) and the LAN (home).
// Two extra tiles exist only in this browser, the account needs no groups. Inject the script unless the page already has it.
// Run through vpn-tiles-browser-test.sh (it enables and disables the canary). Screenshots: $OUT.
const { chromium } = require("playwright");
const { SSO, login } = require("./canary_browser_login.cjs");
const crypto = require("crypto"), fs = require("fs"), path = require("path"), dns = require("dns").promises;
const SCRIPTS = __dirname, JS = path.join(process.env.VPN_TILES_TEMPLATES || path.join(SCRIPTS, "..", "custom-templates"), "holy-grail", "vpn-tiles.js");
const OUT = process.env.OUT || "/tmp";
const fake = (t, name, slug, url) => ({ ...t, pk: crypto.randomUUID(), name, slug, launch_url: url, launchUrl: url, meta_launch_url: url, metaLaunchUrl: url, group: "Homelab", meta_description: "test tile", metaDescription: "test tile" });

async function run(where, ip, inject) {
  const browser = await chromium.launch({ args: [`--host-resolver-rules=MAP sso.holy-grail.ch ${ip}`] });
  const ctx = await browser.newContext({ viewport: process.env.MOBILE ? { width: 412, height: 915 } : { width: 1200, height: 800 }, isMobile: !!process.env.MOBILE, hasTouch: !!process.env.MOBILE, colorScheme: process.env.SCHEME || "dark" });
  await login(ctx);
  await ctx.route("**/api/v3/core/applications/**", async (route) => {
    const res = await route.fetch(), j = await res.json();
    if (j.results && j.results[0]) {
      const filler = Array.from({ length: 12 }, (_, i) => fake(j.results[0], `Filler ${i}`, `fake-filler-${i}`, `https://filler-${i}.example.org`));
      j.results.unshift(fake(j.results[0], "Grafana", "fake-grafana", "https://grafana.holy-grail.ch"), fake(j.results[0], "Jellyfin", "fake-jellyfin", "https://jellyfin.holy-grail.ch"), ...filler);
    }
    await route.fulfill({ response: res, json: j });
  });
  if (inject) {
    await ctx.addInitScript({ path: JS });
    await ctx.route("**/if/user/", async (route) => {
      const res = await route.fetch();
      await route.fulfill({ response: res, body: (await res.text()).replace(/<script>\(function \(\) \{\s*"use strict";[\s\S]*?data-hg-vpn[\s\S]*?<\/script>/, "") });
    });
  }
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(SSO + "/if/user/");
  await page.waitForTimeout(7000);
  const look = () => page.evaluate(() => {
    const roots = [];
    (function walk(r) { roots.push(r); for (const e of r.querySelectorAll("*")) if (e.shadowRoot) walk(e.shadowRoot); })(document);
    const anywhere = (sel) => roots.some((r) => r.querySelector(sel));
    const r = roots.find((x) => x.querySelector('[part="app-list"]'));
    const card = (h) => { const a = r.querySelector(`[part="app-list"] a[href*="${h}"]`); return a ? a.closest('[part="card"],[part="row"]') : null; };
    const g = card("grafana."), j = card("jellyfin.");
    const badge = g && g.querySelector(".hg-vpn-badge");
    const note = roots.map((x) => x.querySelector(".hg-vpn-note.hg-show")).find(Boolean);
    const title = g && g.querySelector('[part="card-title"],[part="row-title"]');
    let titleOnTop = null, titleColor = null;
    if (title) {
      const b = title.getBoundingClientRect(), top = r.elementsFromPoint(b.left + b.width / 2, b.top + b.height / 2)[0];
      titleOnTop = !!top && (top === title || title.contains(top));
      titleColor = getComputedStyle(title).color;
    }
    const hit = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
    const overlap = !!(note && badge && getComputedStyle(badge).visibility !== "hidden" && hit(note.getBoundingClientRect(), badge.getBoundingClientRect()));
    return {
      banner: anywhere("#hg-vpn-banner"), tag: anywhere("#hg-vpn-tag"),
      grafana: g ? g.hasAttribute("data-hg-vpn") : null, jellyfin: j ? j.hasAttribute("data-hg-vpn") : null,
      marked: r.querySelectorAll("[data-hg-vpn]").length,
      badge: badge ? badge.textContent.replace(/\s+/g, " ").trim() : null,
      badgeStruck: !!(badge && badge.querySelector("s") && badge.querySelector("s").textContent === "VPN"),
      note: note ? note.textContent : null,
      titleOnTop, titleColor, overlap,
    };
  });
  const shot = (s) => page.screenshot({ path: path.join(OUT, `vpn-tiles-${where}${s}-${process.env.SCHEME || "dark"}${process.env.MOBILE ? "-phone" : ""}.png`) });
  await page.waitForTimeout(2300);
  const state = await look();
  await shot("");
  let opened = null;
  if (state.grafana) {
    ctx.on("page", () => { opened = true; });
    await page.locator('[part="app-list"] a[href*="grafana."]').first().click({ force: true }).catch(() => {});
    await page.waitForTimeout(400);
    const tapped = await look();
    state.noteAfterTap = tapped.note;
    state.overlapAfterTap = tapped.overlap;
    await shot("-tapped");
    await page.waitForTimeout(3500);
    state.noteLater = (await look()).note;
    opened = !!opened;
  }
  await browser.close();
  return { ...state, opened, errors };
}

(async () => {
  const inject = process.argv.includes("--inject");
  const publicIp = (await dns.resolve4("sso.holy-grail.ch").catch(() => []))[0] || process.env.PUBLIC_IP;
  const outside = await run("outside", process.env.PUBLIC_IP || publicIp, inject);
  const home = await run("home", "192.168.1.2", inject);
  console.log(JSON.stringify({ outside, home }));
  const NOTE = "Only works on the VPN or at home";
  const ok = !outside.banner && !outside.tag && outside.grafana === true && outside.jellyfin === false && outside.marked >= 1
    && outside.badge === "⚠ VPN" && outside.badgeStruck && outside.opened === false
    && outside.titleOnTop === true && outside.overlapAfterTap === false
    && outside.note === null && outside.noteAfterTap === NOTE && outside.noteLater === null && !outside.errors.length
    && !home.banner && !home.tag && home.grafana === false && home.jellyfin === false && home.marked === 0 && home.note === null && !home.errors.length;
  console.log(ok ? "VPN_TILES_OK" : "VPN_TILES_FAIL");
  process.exit(ok ? 0 : 1);
})().catch((e) => { console.error(String(e).slice(0, 400)); process.exit(1); });
