import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { load, tick } from "./fixture.mjs";

const HTML = readFileSync(new URL("../www/report/index.html", import.meta.url), "utf8");
const BODY = HTML.slice(HTML.indexOf("<body>") + 6, HTML.indexOf("</body>")).replace(/<script[\s\S]*?<\/script>/g, "");
const CONF = readFileSync(new URL("../nginx.conf", import.meta.url), "utf8");
const LIB = { count: 2, noAbsUser: false, abs: "https://abs.example.com/item/", items: [
  { id: "a", title: "Alpha", author: "Zed Writer", library: "[EN] Audiobooks" },
  { id: "b", title: "Beta", author: "Amy Author", library: "[DE] Hörbücher" },
] };
function report(id, o = {}) {
  return { id, item: "a", title: "Alpha", author: "Zed Writer", library: "[EN] Audiobooks", user: "jane", reason: "cover", note: "", position: "",
    status: "open", reply: "", created: 1798016400, updated: 1798016400, ...o };
}

const open = [];
afterEach(() => { while (open.length) open.pop().close(); });

// fetch stub: GETs answer from `reports`/LIB, POSTs answer `post` (status, body) and are recorded.
async function page({ url = "https://books.example.com/_hg/report/?item=b", reports = { admin: false, reports: [] }, post = [201, report("r9")], lang = "en-GB", calls = [] } = {}) {
  const w = load("report/report.js", BODY, (win) => {
    Object.defineProperty(win.navigator, "language", { value: lang });
    win.fetch = (u, o = {}) => {
      calls.push([u, o]);
      const [status, body] = o.method === "POST" ? post : [200, u.startsWith("/_hg/library/") ? LIB : reports];
      return Promise.resolve({ ok: status < 300, status, json: () => Promise.resolve(body) });
    };
  }, url, "");
  open.push(w);
  for (let i = 0; i < 8; i++) await tick();
  return w;
}
const $ = (w, s) => w.document.querySelector(s);
const posts = (calls) => calls.filter(([, o]) => o.method === "POST").map(([u, o]) => [u, JSON.parse(o.body), o.headers["Content-Type"]]);
function pick(w, reason) {
  const r = $(w, `input[name=reason][value="${reason}"]`);
  r.checked = true;
  r.dispatchEvent(new w.Event("change", { bubbles: true }));
}
async function send(w) {
  $(w, "#form").dispatchEvent(new w.Event("submit", { cancelable: true }));
  for (let i = 0; i < 8; i++) await tick();
}

test("the book from ?item= is picked, six reasons offered", async () => {
  const calls = [];
  const w = await page({ calls });
  assert.ok(calls.some(([u]) => u === "/_hg/library/data.json"));
  assert.ok(calls.some(([u]) => u === "/_hg/report/api/reports"));
  assert.equal($(w, "#item").value, "b");
  assert.match($(w, "#item").selectedOptions[0].textContent, /Beta/);
  assert.deepEqual([...w.document.querySelectorAll("input[name=reason]")].map((r) => r.value), ["chapters", "audio", "wrong-book", "metadata", "cover", "other"]);
});

test("Other needs a note: required, and nothing is sent without one", async () => {
  const calls = [];
  const w = await page({ calls });
  pick(w, "other");
  assert.equal($(w, "#note").required, true);
  await send(w);
  assert.deepEqual(posts(calls), []);
  assert.match($(w, "#msg").textContent, /note/i);
  pick(w, "cover");
  assert.equal($(w, "#note").required, false);
});

test("send posts JSON to the importer and shows the report as Open", async () => {
  const calls = [];
  const w = await page({ calls, post: [201, report("r9", { item: "b", title: "Beta" })] });
  pick(w, "audio");
  $(w, "#note").value = "cuts out";
  $(w, "#position").value = "ch 3, 12:40";
  await send(w);
  assert.deepEqual(posts(calls), [["/_hg/report/api/reports", { item: "b", reason: "audio", note: "cuts out", position: "ch 3, 12:40" }, "application/json"]]);
  assert.match($(w, "#msg").textContent, /sent/i);
  assert.ok(calls.filter(([u, o]) => u === "/_hg/report/api/reports" && !o.method).length >= 2, "list reloaded");
});

test("server refusals are shown as text, EN and DE", async () => {
  for (const [lang, code, body, re] of [
    ["en-GB", 429, { error: "limit" }, /5 reports per day/],
    ["en-GB", 409, { error: "open", existing: { status: "progress", created: 1798016400 } }, /already an open report.*In progress/],
    ["en-GB", 403, { error: "access" }, /cannot open this book/i],
    ["de-CH", 429, { error: "limit" }, /5 Meldungen pro Tag/],
    ["de-CH", 409, { error: "open", existing: { status: "open", created: 1798016400 } }, /bereits eine offene Meldung.*Offen/],
  ]) {
    const w = await page({ lang, post: [code, body] });
    pick(w, "cover");
    await send(w);
    assert.match($(w, "#msg").textContent, re, `${lang} ${code}`);
  }
});

test("German page texts", async () => {
  const w = await page({ lang: "de-CH" });
  assert.match(w.document.body.textContent, /Problem melden/);
  assert.match($(w, 'label[for="reason-cover"]').textContent, /Cover/);
});

test("own reports: Edit and Delete only while open, status and reply shown, text never as HTML", async () => {
  const reports = { admin: false, reports: [
    report("r1", { note: "<img src=x onerror=alert(1)>" }),
    report("r2", { status: "fixed", reply: "New cover is in" }),
  ] };
  const w = await page({ reports });
  const r1 = $(w, '[data-report="r1"]'), r2 = $(w, '[data-report="r2"]');
  assert.match(r1.textContent, /Open/);
  assert.ok(r1.querySelector("button.edit") && r1.querySelector("button.delete"));
  assert.match(r2.textContent, /Fixed/);
  assert.match(r2.textContent, /New cover is in/);
  assert.equal(r2.querySelector("button.edit"), null);
  assert.equal(r2.querySelector("button.delete"), null);
  assert.equal(w.document.querySelectorAll("#list img").length, 0);
  assert.match(r1.textContent, /<img src=x/);
  assert.equal(r1.querySelector("select.status"), null);
});

test("edit fills the form and posts to /edit; delete needs a second tap", async () => {
  const calls = [];
  const w = await page({ calls, reports: { admin: false, reports: [report("r1", { reason: "metadata", note: "wrong year" })] }, post: [200, report("r1")] });
  $(w, '[data-report="r1"] button.edit').click();
  assert.equal($(w, "input[name=reason]:checked").value, "metadata");
  assert.equal($(w, "#note").value, "wrong year");
  $(w, "#note").value = "year is 1999";
  await send(w);
  assert.deepEqual(posts(calls)[0], ["/_hg/report/api/reports/edit", { id: "r1", reason: "metadata", note: "year is 1999", position: "" }, "application/json"]);
  const del = $(w, '[data-report="r1"] button.delete');
  del.click();
  await tick();
  assert.equal(posts(calls).length, 1);
  assert.match(del.textContent, /again/i);
  del.click();
  for (let i = 0; i < 6; i++) await tick();
  assert.deepEqual(posts(calls)[1], ["/_hg/report/api/reports/delete", { id: "r1" }, "application/json"]);
});

test("admins: every report with reporter, status choice, reply and Save", async () => {
  const calls = [];
  const reports = { admin: true, reports: [report("r1", { user: "bob" }), report("r2", { status: "progress" })] };
  const w = await page({ calls, reports, post: [200, report("r1", { status: "fixed", reply: "done" })] });
  assert.match($(w, "#list-title").textContent, /All reports/);
  const r1 = $(w, '[data-report="r1"]');
  assert.match(r1.textContent, /bob/);
  const sel = r1.querySelector("select.status");
  assert.deepEqual([...sel.options].map((o) => o.value), ["open", "progress", "fixed", "wontfix"]);
  assert.equal($(w, '[data-report="r2"] select.status').value, "progress");
  sel.value = "fixed";
  r1.querySelector("textarea.reply").value = "done";
  r1.querySelector("button.save").click();
  for (let i = 0; i < 6; i++) await tick();
  assert.deepEqual(posts(calls), [["/_hg/report/api/reports/status", { id: "r1", status: "fixed", reply: "done" }, "application/json"]]);
});

test("nginx: report API only to the importer's /reports, behind the ABR session, POST-only writes", () => {
  assert.match(CONF, /location = \/_hg\/report\/api\/reports \{[^}]*auth_request \/_hg\/bar\/_auth;[^}]*proxy_pass \$importer\/reports;/);
  assert.match(CONF, /location ~ "\^\/_hg\/report\/api\/reports\/\(edit\|delete\|status\)\$" \{[^}]*auth_request \/_hg\/bar\/_auth;[^}]*limit_except POST \{ deny all; \}[^}]*proxy_pass \$importer\/reports\/\$1;/);
});
