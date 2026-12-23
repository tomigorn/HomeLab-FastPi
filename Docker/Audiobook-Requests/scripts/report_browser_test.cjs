#!/usr/bin/env node
// Signed-in check of the audiobook problem reports, one phase per call (report-browser-test.sh runs them and changes the canary's groups in between).
// abs-login: first Holy Grail login into Audiobookshelf (creates the canary's ABS account). report: report from the Library page, refusals through the edge.
// admin: the report in the admin list, set to Fixed with a reply. reporter: the canary sees Fixed + reply, no Edit/Delete. Screenshots: $OUT.
const { chromium } = require("playwright");
const path = require("path");
const { login } = require(process.env.CANARY_LOGIN || "/home/pi/Projects/Docker/Authentik/scripts/canary_browser_login.cjs");
const OUT = process.env.OUT || "/tmp", B = "https://books.holy-grail.ch", ABS = "https://audiobookshelf.holy-grail.ch";
const REPLY = "Canary test: fixed";
const phase = process.argv[2];
let failed = 0;
const check = (ok, what) => { if (!ok) failed++; console.log(`${ok ? "PASS" : "FAIL"} ${what}`); };

async function books(page, p) {
  await page.goto(B + "/", { waitUntil: "load" });
  await page.waitForURL((u) => u.origin === B && !u.pathname.startsWith("/auth") && !u.pathname.startsWith("/login"), { timeout: 30000 });
  await page.goto(B + p, { waitUntil: "load" });
}
const api = (page, sub, body, origin = true) => page.evaluate(async ([sub, body, origin]) => {
  const r = await fetch("/_hg/report/api/reports" + sub, origin ? { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) } : {});
  return [r.status, await r.json().catch(() => null)];
}, [sub, body, origin]);

(async () => {
  const browser = await chromium.launch();
  let page;
  try {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 900 }, colorScheme: "dark" });
    await login(ctx);
    page = await ctx.newPage();
    page.on("pageerror", (e) => { failed++; console.log("FAIL script error: " + String(e).slice(0, 160)); });
    if (phase === "abs-login") {
      await page.goto(ABS + "/login", { waitUntil: "load" });
      await page.getByText("Login with Holy Grail").click();
      await page.waitForURL((u) => u.origin === ABS && !u.pathname.includes("/login") && !u.pathname.includes("/auth"), { timeout: 30000 });
      check(true, "signed in to Audiobookshelf at " + new URL(page.url()).pathname);
    } else if (phase === "report") {
      await books(page, "/_hg/library/");
      await page.waitForSelector("#books [data-book]", { timeout: 30000 });
      const cards = page.locator("#books [data-book]");
      const ids = await cards.evaluateAll((n) => n.map((x) => x.getAttribute("data-book")));
      check(ids.length >= 6, `library lists ${ids.length} books`);
      await page.screenshot({ path: path.join(OUT, "report-1-library-1280.png") });
      await cards.first().locator("a.report").click();
      await page.waitForURL((u) => u.pathname === "/_hg/report/");
      await page.waitForFunction(() => document.getElementById("item").value !== "");
      check((await page.inputValue("#item")) === ids[0], "report page opens with the book picked");
      await page.check("#reason-cover");
      await page.fill("#note", "Canary test report (wrong cover)");
      await page.click("#send");
      await page.waitForSelector(`#list [data-report]`, { timeout: 15000 });
      const card = page.locator("#list [data-report]").first();
      check(/Open/.test(await card.innerText()), "the report shows as Open under Your reports");
      check(/Sent/.test(await page.innerText("#msg")), "page says Sent");
      await page.screenshot({ path: path.join(OUT, "report-2-sent-1280.png"), fullPage: true });
      await page.setViewportSize({ width: 390, height: 844 });
      await page.screenshot({ path: path.join(OUT, "report-3-sent-390.png"), fullPage: true });
      const [, mine] = await api(page, "", null, false);
      check(mine.reports.every((r) => r.user === "canary-test") && mine.admin === false, `own list only (${mine.reports.length})`);
      const de = process.env.DE_ITEM;
      check((await api(page, "", { item: de, reason: "cover" }))[0] === 403, "DE book (not in the canary's ABS libraries) → 403");
      const dup = await api(page, "", { item: ids[0], reason: "audio" });
      check(dup[0] === 409 && dup[1].existing.status === "open", "second report on the same book → 409 with its status");
      const noOrigin = await ctx.request.post(B + "/_hg/report/api/reports", { data: { item: ids[1], reason: "cover" }, headers: { Origin: "" } });
      check(noOrigin.status() === 403, `POST without Origin → ${noOrigin.status()}`);
      const more = [];
      for (const id of ids.slice(1, 5)) more.push((await api(page, "", { item: id, reason: "metadata", note: "Canary test" }))[0]);
      check(more.join() === "201,201,201,201", `reports 2–5 → ${more.join()}`);
      check((await api(page, "", { item: ids[5], reason: "cover" }))[0] === 429, "6th report of the day → 429");
    } else if (phase === "admin") {
      await books(page, "/_hg/report/");
      await page.waitForSelector("#list [data-report] select.status", { timeout: 30000 });
      check(/All reports/.test(await page.innerText("#list-title")), "admin sees All reports");
      const first = page.locator("#list [data-report]").last();
      check(/canary-test/.test(await first.innerText()), "reporter name shown");
      await first.locator("select.status").selectOption("fixed");
      await first.locator("textarea.reply").fill(REPLY);
      await first.locator("button.save").click();
      await page.waitForFunction(() => /Saved/.test(document.getElementById("msg").textContent), null, { timeout: 15000 });
      check(true, "status Fixed saved with a reply");
      await page.screenshot({ path: path.join(OUT, "report-4-admin-1280.png"), fullPage: true });
    } else if (phase === "reporter") {
      await books(page, "/_hg/report/");
      await page.waitForSelector("#list [data-report]", { timeout: 30000 });
      const fixed = page.locator("#list [data-report]", { hasText: REPLY });
      check((await fixed.count()) === 1, "reporter sees the reply");
      check(/Fixed/.test(await fixed.innerText()), "reporter sees Fixed");
      check((await fixed.locator("button.edit, button.delete").count()) === 0, "no Edit/Delete on a fixed report");
      check((await page.locator("#list select.status").count()) === 0, "no admin controls for the reporter");
      await page.setViewportSize({ width: 390, height: 844 });
      await page.screenshot({ path: path.join(OUT, "report-5-reporter-390.png"), fullPage: true });
    } else throw new Error("phase: abs-login | report | admin | reporter");
  } catch (e) {
    failed++;
    console.log("FAIL " + e.message.split("\n")[0] + " at " + (page ? page.url() : "?"));
    if (page) {
      console.log("  page text: " + (await page.evaluate(() => document.body.innerText).catch(() => "")).replace(/\s+/g, " ").slice(0, 300));
      await page.screenshot({ path: path.join(OUT, `report-fail-${phase}.png`) }).catch(() => {});
    }
  } finally { await browser.close(); }
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error("FAIL " + e.message.split("\n")[0]); process.exit(1); });
