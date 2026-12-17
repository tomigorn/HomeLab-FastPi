import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import { load, NAVBAR, tick } from "./fixture.mjs";

// ABR's BookCard.jinja (search results, home page, recommendations), reduced to what owned.js looks at.
function card(asin, title, region = "us") {
  return `<div class="book-card flex flex-col"><div class="relative w-32 h-32"><img src="x.jpg" alt="${title}">
    <button class="absolute top-0 right-0 btn btn-info" hx-post="/request/hx-add/${asin}" hx-vals='{"region": "${region}"}' hx-target="closest .book-card" hx-swap="outerHTML"><span>+</span></button>
    </div><a class="text-sm text-primary font-bold">${title}</a><div class="text-xs font-semibold">Suzanne Collins</div></div>`;
}
const HG = "B07HHH7L77", DE = "B007JFJ24O";
const OWNED = { owned: true, id: "li_hg", title: "The Hunger Games", narrator: "Carolyn McCormick", language: "EN", library: "[EN] Audiobooks",
  link: "https://audiobookshelf.example.com/item/li_hg", abs: true, text: "Already in the library: The Hunger Games (EN), read by Carolyn McCormick." };
const DATA = { admin: false, books: { [HG]: OWNED, [DE]: { owned: false } } };

const open = [];
afterEach(() => { while (open.length) open.pop().close(); });

async function page({ data = DATA, status = 200, calls = [], cards = [card(HG, "The Hunger Games"), card(DE, "Tödliche Spiele", "de")], lang = "en-GB", confirm = true, ajax = [], fetchImpl = null, delays = [], warns = [] } = {}) {
  const w = load("owned.js", NAVBAR.replace("<main></main>", `<main>${cards.join("")}</main>`), (win) => {
    Object.defineProperty(win.navigator, "language", { value: lang });
    win.fetch = fetchImpl ? (u, o) => { calls.push([u, o]); return fetchImpl(calls.length, o); } : (u, o) => { calls.push([u, o]); return Promise.resolve({ ok: status === 200, status, json: () => Promise.resolve(data) }); };
    const st = win.setTimeout.bind(win);
    win.setTimeout = (f, ms, ...a) => { delays.push(ms); return st(f, Math.min(ms, 1000) / 1000, ...a); };
    win.console.warn = (...a) => warns.push(a.join(" "));
    win.confirm = () => confirm;
    win.htmx = { ajax: (...a) => { ajax.push(a); return Promise.resolve(); } };
  }, "https://books.example.com/search?q=hunger", "");
  open.push(w);
  for (let i = 0; i < 6; i++) await tick();
  if (fetchImpl) await new Promise((r) => setTimeout(r, 120));
  return w;
}
const okRes = (data = DATA) => Promise.resolve({ ok: true, status: 200, json: () => Promise.resolve(data) });
const hanging = (o) => new Promise((_, rej) => o.signal && o.signal.addEventListener("abort", () => rej(new Error("aborted"))));
const cardOf = (w, asin) => w.document.querySelector(`[hx-post="/request/hx-add/${asin}"]`).closest(".book-card");

test("owned book: badge with the Audiobookshelf link instead of the request button, the rest untouched", async () => {
  const calls = [];
  const w = await page({ calls });
  assert.equal(calls.length, 1);
  assert.equal(calls[0][0], `/_hg/owned.json?asin=${HG},${DE}`);
  assert.equal(calls[0][1].credentials, "same-origin");
  const c = cardOf(w, HG);
  assert.equal(c.querySelector("button[hx-post]").hidden, true);
  const badge = c.querySelector("a.hg-owned-badge");
  assert.equal(badge.getAttribute("href"), OWNED.link);
  assert.equal(badge.target, "_blank");
  assert.match(badge.textContent, /In library/);
  assert.equal(c.querySelector(".hg-owned-note").textContent, "Already in the library (EN), read by Carolyn McCormick · Open");
  assert.equal(c.querySelector(".hg-owned-note a").getAttribute("href"), OWNED.link);
  const other = cardOf(w, DE);
  assert.equal(other.querySelector("button[hx-post]").hidden, false);
  assert.equal(other.querySelector(".hg-owned-badge"), null);
  assert.equal(c.querySelector(".hg-owned-anyway"), null, "normal users cannot request it");
});

test("no Audiobookshelf access: our library page in the same tab", async () => {
  const lib = { ...OWNED, link: "/_hg/library/?q=The%20Hunger%20Games", abs: false };
  const w = await page({ data: { admin: false, books: { [HG]: lib } } });
  const badge = cardOf(w, HG).querySelector("a.hg-owned-badge");
  assert.equal(badge.getAttribute("href"), "/_hg/library/?q=The%20Hunger%20Games");
  assert.equal(badge.target, "");
});

test("German browser: German text", async () => {
  const w = await page({ lang: "de-CH" });
  const c = cardOf(w, HG);
  assert.match(c.querySelector("a.hg-owned-badge").textContent, /In der Bibliothek/);
  assert.equal(c.querySelector(".hg-owned-note").textContent, "Schon in der Bibliothek (EN), gelesen von Carolyn McCormick · Öffnen");
});

test("admin: request anyway after a confirmation, with the confirm flag and the card's region", async () => {
  const ajax = [];
  let w = await page({ data: { ...DATA, admin: true }, confirm: false, ajax });
  let c = cardOf(w, HG);
  c.querySelector("button.hg-owned-anyway").click();
  assert.equal(ajax.length, 0, "cancelled");
  w = await page({ data: { ...DATA, admin: true }, confirm: true, ajax });
  c = cardOf(w, HG);
  c.querySelector("button.hg-owned-anyway").click();
  assert.equal(ajax.length, 1);
  const [method, url, opts] = ajax[0];
  assert.equal(method, "POST");
  assert.equal(url, `/request/hx-add/${HG}?confirm_owned=1`);
  assert.deepEqual(JSON.parse(JSON.stringify(opts.values)), { region: "us" });
  assert.equal(opts.target, c);
  assert.equal(opts.swap, "outerHTML");
});

test("cards added later (htmx) are checked, known ones are not asked again", async () => {
  const calls = [];
  const w = await page({ calls, data: { admin: false, books: { [HG]: OWNED, [DE]: { owned: false }, B000000003: OWNED } } });
  const more = w.document.createElement("div");
  more.innerHTML = card("B000000003", "Later") + card(HG, "The Hunger Games");
  w.document.querySelector("main").appendChild(more);
  for (let i = 0; i < 6; i++) await tick();
  assert.equal(calls.length, 2);
  assert.equal(calls[1][0], "/_hg/owned.json?asin=B000000003");
  assert.equal(w.document.querySelectorAll("a.hg-owned-badge").length, 3);
});

test("no session or importer down: the page stays as ABR made it", async () => {
  const w = await page({ status: 401 });
  assert.equal(w.document.querySelectorAll(".hg-owned-badge").length, 0);
  assert.equal(cardOf(w, HG).querySelector("button[hx-post]").hidden, false);
});

test("text from the data is never HTML", async () => {
  const w = await page({ data: { admin: false, books: { [HG]: { ...OWNED, narrator: "<img src=x onerror=alert(1)>" } } } });
  assert.equal(w.document.querySelectorAll(".hg-owned-note img").length, 0);
});

test("no cards: nothing is fetched", async () => {
  const calls = [];
  await page({ calls, cards: [] });
  assert.equal(calls.length, 0);
});

test("slow importer: each request times out and is aborted, the retry marks the cards", async () => {
  const delays = [], warns = [];
  const w = await page({ delays, warns, fetchImpl: (n, o) => (n === 1 ? hanging(o) : okRes()) });
  assert.ok(delays.includes(8000), "per-request timeout 8 s");
  assert.equal(cardOf(w, HG).querySelectorAll("a.hg-owned-badge").length, 1);
  assert.equal(cardOf(w, DE).querySelector("button[hx-post]").hidden, false);
  assert.equal(warns.length, 0);
});

test("first answer fails, second is fine: card marked, backoff between tries", async () => {
  const calls = [], delays = [];
  const w = await page({ calls, delays, fetchImpl: (n) => (n === 1 ? Promise.reject(new Error("net")) : okRes()) });
  assert.equal(calls.length, 2);
  assert.equal(calls[1][0], calls[0][0]);
  assert.ok(delays.includes(1000));
  assert.equal(cardOf(w, HG).querySelectorAll("a.hg-owned-badge").length, 1);
});

test("all tries fail: 3 requests, one console warning, nothing hidden", async () => {
  const calls = [], warns = [];
  const w = await page({ calls, warns, fetchImpl: () => Promise.resolve({ ok: false, status: 502, json: () => Promise.resolve({}) }) });
  assert.equal(calls.length, 3);
  assert.equal(warns.length, 1);
  assert.equal(w.document.querySelectorAll(".hg-owned-badge").length, 0);
  assert.equal(cardOf(w, HG).querySelector("button[hx-post]").hidden, false);
});

test("cards inserted while a retry is pending are checked afterwards", async () => {
  const calls = [];
  const data = { admin: false, books: { [HG]: OWNED, [DE]: { owned: false }, B000000003: OWNED } };
  const w = await page({ calls, data, fetchImpl: (n) => (n === 1 ? Promise.reject(new Error("net")) : okRes(data)) });
  const more = w.document.createElement("div");
  more.innerHTML = card("B000000003", "Later");
  w.document.querySelector("main").appendChild(more);
  await new Promise((r) => setTimeout(r, 120));
  assert.equal(w.document.querySelectorAll("a.hg-owned-badge").length, 2);
});
