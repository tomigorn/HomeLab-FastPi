#!/usr/bin/env node
// Signed-in check of the Tracker (Floppy): canary login, one film added, then every main page: no blocked or failing request, no "Unable to load".
// Run through tracker-browser-test.sh (it enables, cleans up and disables the canary). Screenshots: $OUT.
const { chromium } = require("playwright");
const path = require("path");
const { login } = require("./canary_browser_login.cjs");
const OUT = process.env.OUT || "/tmp", T = "https://tracker.holy-grail.ch";
const CLOSED = ["/api/active-playback/"]; // closed at the edge on purpose (Floppy README "Edge allow-list")
const FILM = "/details/tmdb/movie/653/item";
const PAGES = ["/", "/medialist/movie", FILM, "/discover", "/statistics", "/history", "/calendar", "/lists", "/settings/account"];

(async () => {
  const browser = await chromium.launch();
  let bad = [], failed = 0;
  try {
    const ctx = await browser.newContext({ viewport: { width: 412, height: 915 }, isMobile: true, hasTouch: true, colorScheme: "dark" });
    await login(ctx);
    const page = await ctx.newPage();
    page.on("response", (r) => { if (r.url().startsWith(T) && r.status() >= 400 && !CLOSED.includes(new URL(r.url()).pathname)) bad.push(`${r.status()} ${r.request().method()} ${new URL(r.url()).pathname}`); });
    page.on("pageerror", (e) => bad.push("script error: " + String(e).slice(0, 160)));
    await page.goto(T + "/");
    if (page.url().includes("/accounts/login")) {
      await Promise.all([page.waitForURL((u) => u.origin === T && !u.pathname.startsWith("/accounts/")), page.getByText("Holy Grail").first().click()]);
    }
    console.log("signed in, at " + new URL(page.url()).pathname);
    const added = await page.evaluate(async () => {
      const field = document.querySelector("[name=csrfmiddlewaretoken]"), cookie = document.cookie.match(/csrftoken=([^;]+)/);
      const token = field ? field.value : cookie ? cookie[1] : "";
      const body = new URLSearchParams({ media_id: "653", source: "tmdb", media_type: "movie", status: "In progress", csrfmiddlewaretoken: token });
      return (await fetch("/media_save", { method: "POST", body, headers: { "X-CSRFToken": token } })).status;
    });
    console.log("film added: " + added);
    bad = [];
    for (const p of PAGES) {
      await page.goto(T + p, { waitUntil: "load" });
      await page.waitForTimeout(3000);
      if (p === "/") {
        const sorted = page.waitForResponse((r) => /^\/api\/v1\/home\/row\/\d+\/sort\/$/.test(new URL(r.url()).pathname), { timeout: 8000 }).then((r) => r.status(), () => "no request");
        await page.locator("[data-home-root] :text(\"Recent\") >> visible=true").first().click({ timeout: 5000 }).catch((e) => console.log("sort click: " + e.message.split("\n")[0]));
        const status = await sorted;
        if (status !== 200) bad.push("row sort: " + status);
        await page.waitForTimeout(1000);
      }
      const rows = ((await page.evaluate(() => document.body.innerText)).match(/Unable to load/g) || []).length;
      const film = /Nosferatu/i.test(await page.content());
      const ok = !bad.length && !rows && (film || !["/", "/medialist/movie", FILM].includes(p));
      if (!ok) failed++;
      console.log(`${ok ? "PASS" : "FAIL"} ${p} -> ${new URL(page.url()).pathname} unable=${rows} film=${film} ${[...new Set(bad)].join(", ")}`);
      await page.screenshot({ path: path.join(OUT, `tracker${p.replace(/\W+/g, "-")}.png`) });
      bad = [];
    }
  } finally { await browser.close(); }
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error("FAIL " + e.message); process.exit(1); });
