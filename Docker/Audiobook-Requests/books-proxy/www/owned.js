// ABR's book cards (search, home, recommendations): a book we already have in that language gets an "In library" badge with a link instead of the request button. Data: /_hg/owned.json (importer /owned, the same check that blocks the request). Admins may request anyway after a confirmation.
(function () {
  "use strict";
  var de = /^de/i.test(navigator.language || "");
  var T = de
    ? { badge: "In der Bibliothek", have: "Schon in der Bibliothek", read: "gelesen von", open: "Öffnen", anyway: "Trotzdem anfragen", sure: "Dieses Hörbuch ist schon in der Bibliothek. Trotzdem anfragen (z. B. um eine schlechte Kopie zu ersetzen)?" }
    : { badge: "In library", have: "Already in the library", read: "read by", open: "Open", anyway: "Request anyway", sure: "This audiobook is already in the library. Request it anyway (e.g. to replace a bad copy)?" };
  var RE = /\/request\/hx-add\/([A-Za-z0-9]{10})$/;
  var known = {}, asked = {}, admin = false, busy = false;
  var BADGE = "position:absolute;top:0;right:0;display:flex;align-items:center;gap:.25rem;padding:.2rem .45rem;border-bottom-left-radius:.375rem;background:#15803d;color:#fff;font-size:.7rem;font-weight:700;line-height:1.1;text-decoration:none;z-index:1";

  function cards() {
    var out = [];
    document.querySelectorAll(".book-card button[hx-post]").forEach(function (b) {
      var m = RE.exec(b.getAttribute("hx-post") || "");
      var card = b.closest(".book-card");
      if (m && card && !card.hasAttribute("data-hg-owned")) out.push({ card: card, button: b, asin: m[1] });
    });
    return out;
  }

  function link(e, text) {
    var a = document.createElement("a");
    a.href = e.link;
    if (e.abs) { a.target = "_blank"; a.rel = "noopener"; }
    a.textContent = text;
    return a;
  }

  function anyway(c) {
    if (!window.confirm(T.sure)) return;
    var vals = {};
    try { vals = JSON.parse(c.button.getAttribute("hx-vals") || "{}"); } catch (e) {}
    if (window.htmx) window.htmx.ajax("POST", c.button.getAttribute("hx-post") + "?confirm_owned=1", { source: c.button, target: c.card, swap: "outerHTML", values: vals });
  }

  function mark(c, e) {
    c.card.setAttribute("data-hg-owned", e && e.owned ? "1" : "0");
    if (!e || !e.owned) return;
    c.button.hidden = true;
    c.button.disabled = true;
    var badge = link(e, "✓ " + T.badge);
    badge.className = "hg-owned-badge";
    badge.style.cssText = BADGE;
    badge.title = e.text || T.have;
    c.button.parentNode.appendChild(badge);
    var note = document.createElement("div");
    note.className = "hg-owned-note text-xs";
    note.style.cssText = "color:#16a34a;font-weight:600;margin-top:.15rem";
    note.appendChild(document.createTextNode(T.have + " (" + e.language + ")" + (e.narrator ? ", " + T.read + " " + e.narrator : "") + " · "));
    var open = link(e, T.open);
    open.style.textDecoration = "underline";
    note.appendChild(open);
    c.card.appendChild(note);
    if (admin) {
      var b = document.createElement("button");
      b.type = "button";
      b.className = "hg-owned-anyway btn btn-xs btn-ghost";
      b.style.cssText = "margin-top:.15rem;align-self:flex-start;font-size:.7rem;text-decoration:underline";
      b.textContent = T.anyway;
      b.addEventListener("click", function () { anyway(c); });
      c.card.appendChild(b);
    }
  }

  function apply() {
    var list = cards();
    var ask = [];
    list.forEach(function (c) {
      if (c.asin in known) mark(c, known[c.asin]);
      else if (!asked[c.asin] && ask.indexOf(c.asin) < 0) ask.push(c.asin);
    });
    if (!ask.length || busy) return;
    busy = true;
    ask.forEach(function (a) { asked[a] = true; });
    fetch("/_hg/owned.json?asin=" + ask.slice(0, 60).join(","), { cache: "no-store", credentials: "same-origin", redirect: "manual" })
      .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })
      .then(function (d) {
        admin = !!d.admin;
        ask.forEach(function (a) { known[a] = (d.books || {})[a] || { owned: false }; });
      })
      .catch(function () {})
      .then(function () { busy = false; cards().forEach(function (c) { if (c.asin in known) mark(c, known[c.asin]); }); if (cards().some(function (c) { return !asked[c.asin]; })) apply(); });
  }

  function start() {
    try { apply(); } catch (e) {}
    new MutationObserver(function () { try { apply(); } catch (e) {} }).observe(document.body, { childList: true, subtree: true });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start); else start();
})();
