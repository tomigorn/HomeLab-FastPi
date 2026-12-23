// Problem reports (/_hg/report/): a listener reports a broken audiobook, admins set status and reply. Data: importer /reports through /_hg/report/api/.
(function () {
  "use strict";
  var API = "/_hg/report/api/reports";
  var de = /^de\b/i.test(navigator.language || "");
  var T = de ? {
    h1: "Problem melden", intro: "Ein Hörbuch in Audiobookshelf ist kaputt? Sag dem Admin, was nicht stimmt.", book: "Hörbuch", legend: "Was stimmt nicht?",
    note: "Notiz", position: "Wo (optional)", send: "Senden", save: "Speichern", cancel: "Abbrechen", pick: "Hörbuch wählen…",
    reasons: { chapters: "Kapitel falsch oder fehlen", audio: "Ton kaputt (Lücken, abgeschnitten, Rauschen)", "wrong-book": "Falsches Buch, Sprecher oder Sprache", metadata: "Falsche Angaben (Titel, Autor, Jahr…)", cover: "Falsches Cover", other: "Anderes" },
    status: { open: "Offen", progress: "In Arbeit", fixed: "Behoben", wontfix: "Wird nicht behoben" },
    mine: "Deine Meldungen", all: "Alle Meldungen", none: "Noch keine Meldungen.", edit: "Bearbeiten", del: "Löschen", again: "Nochmals tippen zum Löschen",
    sent: "Gesendet. Der Admin schaut es sich an.", saved: "Gespeichert.", deleted: "Gelöscht.", by: "von", reply: "Antwort",
    err: { "note-required": "Bei «Anderes» bitte eine Notiz schreiben.", limit: "5 Meldungen pro Tag erreicht. Morgen geht es wieder.", open: "Für dieses Hörbuch gibt es bereits eine offene Meldung", access: "Dieses Hörbuch kannst du in Audiobookshelf nicht öffnen.", locked: "Die Meldung ist schon in Arbeit und kann nicht mehr geändert werden.", reason: "Bitte wähle, was nicht stimmt.", item: "Bitte wähle ein Hörbuch.", "note-too-long": "Die Notiz ist zu lang (höchstens 1000 Zeichen).", "position-too-long": "«Wo» ist zu lang (höchstens 20 Zeichen).", "reply-too-long": "Die Antwort ist zu lang (höchstens 500 Zeichen).", other: "Fehler" },
    noabs: "Noch kein Audiobookshelf-Konto: Audiobookshelf einmal öffnen (Login with Holy Grail), dann diese Seite neu laden.", load: "Konnte nicht geladen werden", since: "seit"
  } : {
    h1: "Report a problem", intro: "A book in Audiobookshelf is broken? Tell the admin what is wrong.", book: "Book", legend: "What is wrong?",
    note: "Note", position: "Where (optional)", send: "Send", save: "Save", cancel: "Cancel", pick: "Pick a book…",
    reasons: { chapters: "Chapters wrong or missing", audio: "Audio broken (gaps, cut off, noise)", "wrong-book": "Wrong book, narrator or language", metadata: "Wrong details (title, author, year…)", cover: "Wrong cover", other: "Other" },
    status: { open: "Open", progress: "In progress", fixed: "Fixed", wontfix: "Won't fix" },
    mine: "Your reports", all: "All reports", none: "No reports yet.", edit: "Edit", del: "Delete", again: "Tap again to delete",
    sent: "Sent. The admin will have a look.", saved: "Saved.", deleted: "Deleted.", by: "by", reply: "Reply",
    err: { "note-required": "Please add a note for Other.", limit: "5 reports per day reached. Try again tomorrow.", open: "There is already an open report for this book", access: "You cannot open this book in Audiobookshelf.", locked: "This report is already being handled and can no longer be changed.", reason: "Please pick what is wrong.", item: "Please pick a book.", "note-too-long": "The note is too long (1000 characters at most).", "position-too-long": "\"Where\" is too long (20 characters at most).", "reply-too-long": "The reply is too long (500 characters at most).", other: "Error" },
    noabs: "No Audiobookshelf account yet: open Audiobookshelf once (Login with Holy Grail), then reload this page.", load: "Could not load", since: "since"
  };
  var REASONS = ["chapters", "audio", "wrong-book", "metadata", "cover", "other"];
  var STATUSES = ["open", "progress", "fixed", "wontfix"];
  var $ = function (id) { return document.getElementById(id); };
  var editing = null, books = [];

  function el(t, cls, text) {
    var n = document.createElement(t);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    return n;
  }
  function day(ts) { return ts ? new Date(ts * 1000).toLocaleDateString(de ? "de-CH" : "en-GB", { day: "numeric", month: "short", year: "numeric" }) : ""; }
  function msg(text) { $("msg").textContent = text; }
  function errText(status, body) {
    var code = body && body.error;
    var t = T.err[code] || T.err.other + " " + status;
    if (code === "open" && body.existing) t += " (" + (T.status[body.existing.status] || body.existing.status) + ", " + T.since + " " + day(body.existing.created) + ").";
    return t;
  }
  function post(path, data) {
    return fetch(API + path, { method: "POST", credentials: "same-origin", redirect: "manual", headers: { "Content-Type": "application/json" }, body: JSON.stringify(data) })
      .then(function (r) { return r.json().catch(function () { return {}; }).then(function (b) { return { ok: r.ok, status: r.status, body: b }; }); });
  }
  function reason() { var r = document.querySelector("input[name=reason]:checked"); return r ? r.value : ""; }
  function syncNote() { $("note").required = reason() === "other"; }

  function texts() {
    $("h1").textContent = T.h1; $("intro").textContent = T.intro; $("item-label").textContent = T.book; $("reason-legend").textContent = T.legend;
    $("note-label").textContent = T.note; $("position-label").textContent = T.position; $("send").textContent = T.send; $("cancel").textContent = T.cancel;
    document.title = T.h1;
    var fs = $("reasons");
    REASONS.forEach(function (r) {
      var lab = el("label"), inp = el("input", "radio radio-sm");
      inp.type = "radio"; inp.name = "reason"; inp.value = r; inp.id = "reason-" + r;
      lab.htmlFor = inp.id;
      lab.appendChild(inp);
      lab.appendChild(el("span", null, T.reasons[r]));
      fs.appendChild(lab);
    });
    fs.addEventListener("change", syncNote);
  }

  function fillBooks(data) {
    books = (data && data.items) || [];
    var s = $("item"), want = new URLSearchParams(location.search).get("item");
    var none = el("option", null, T.pick);
    none.value = "";
    s.appendChild(none);
    books.slice().sort(function (a, b) { return (a.title || "").localeCompare(b.title || ""); }).forEach(function (b) {
      var o = el("option", null, (b.title || "?") + (b.author ? " — " + b.author : ""));
      o.value = b.id;
      s.appendChild(o);
    });
    if (want && books.some(function (b) { return b.id === want; })) s.value = want;
    if (data && data.noAbsUser) msg(T.noabs);
  }

  function resetForm() {
    editing = null;
    $("form").reset();
    $("item").disabled = false;
    $("cancel").hidden = true;
    $("send").textContent = T.send;
    syncNote();
  }

  function startEdit(r) {
    editing = r.id;
    $("item").value = r.item;
    $("item").disabled = true;
    var radio = document.querySelector('input[name=reason][value="' + r.reason + '"]');
    if (radio) radio.checked = true;
    $("note").value = r.note || "";
    $("position").value = r.position || "";
    $("send").textContent = T.save;
    $("cancel").hidden = false;
    syncNote();
    if ($("form").scrollIntoView) $("form").scrollIntoView({ behavior: "smooth" });
  }

  function card(r, admin) {
    var c = el("article", "report");
    c.setAttribute("data-report", r.id);
    c.appendChild(el("div", "title", r.title || r.item));
    c.appendChild(el("div", "muted", [r.author, r.library, day(r.created), admin ? T.by + " " + r.user : null].filter(Boolean).join(" · ")));
    c.appendChild(el("div", null, (T.reasons[r.reason] || r.reason) + (r.position ? " · " + r.position : "")));
    if (r.note) c.appendChild(el("div", "note", r.note));
    c.appendChild(el("div", "badge-st", T.status[r.status] || r.status));
    if (r.reply && !admin) c.appendChild(el("div", "reply", T.reply + ": " + r.reply));
    var actions = el("div", "actions");
    if (admin) {
      var sel = el("select", "status select select-bordered select-sm");
      STATUSES.forEach(function (s) { var o = el("option", null, T.status[s]); o.value = s; sel.appendChild(o); });
      sel.value = r.status;
      var reply = el("textarea", "reply textarea textarea-bordered");
      reply.rows = 2; reply.maxLength = 500; reply.value = r.reply || ""; reply.placeholder = T.reply;
      var save = el("button", "save btn btn-sm btn-primary", T.save);
      save.type = "button";
      save.addEventListener("click", function () {
        post("/status", { id: r.id, status: sel.value, reply: reply.value }).then(function (res) { msg(res.ok ? T.saved : errText(res.status, res.body)); if (res.ok) loadList(); });
      });
      c.appendChild(reply);
      actions.appendChild(sel);
      actions.appendChild(save);
    }
    if (r.status === "open" && !admin) {
      var edit = el("button", "edit btn btn-sm", T.edit);
      edit.type = "button";
      edit.addEventListener("click", function () { startEdit(r); });
      var del = el("button", "delete btn btn-sm btn-ghost", T.del), armed = false;
      del.type = "button";
      del.addEventListener("click", function () {
        if (!armed) { armed = true; del.textContent = T.again; return; }
        post("/delete", { id: r.id }).then(function (res) { msg(res.ok ? T.deleted : errText(res.status, res.body)); if (res.ok) { if (editing === r.id) resetForm(); loadList(); } });
      });
      actions.appendChild(edit);
      actions.appendChild(del);
    }
    if (actions.firstChild) c.appendChild(actions);
    return c;
  }

  function showList(data) {
    var admin = !!data.admin, box = $("list");
    $("list-title").textContent = admin ? T.all : T.mine;
    box.textContent = "";
    var list = data.reports || [];
    if (!list.length) { box.appendChild(el("p", "muted", T.none)); return; }
    list.forEach(function (r) { box.appendChild(card(r, admin)); });
  }

  function loadList() {
    return fetch(API, { cache: "no-store", credentials: "same-origin", redirect: "manual" })
      .then(function (r) { if (!r.ok) throw new Error(r.status || "login"); return r.json(); })
      .then(showList)
      .catch(function (e) { $("list").textContent = T.load + " (" + e.message + ")."; });
  }

  $("form").addEventListener("submit", function (ev) {
    ev.preventDefault();
    var data = { reason: reason(), note: $("note").value.trim(), position: $("position").value.trim() };
    if (!editing && !$("item").value) { msg(T.err.item); return; }
    if (!data.reason) { msg(T.err.reason); return; }
    if (data.reason === "other" && !data.note) { msg(T.err["note-required"]); return; }
    var req = editing ? post("/edit", Object.assign({ id: editing }, data)) : post("", Object.assign({ item: $("item").value }, data));
    req.then(function (res) {
      if (!res.ok) { msg(errText(res.status, res.body)); return; }
      msg(editing ? T.saved : T.sent);
      resetForm();
      loadList();
    });
  });
  $("cancel").addEventListener("click", resetForm);

  texts();
  fetch("/_hg/library/data.json", { cache: "no-store", credentials: "same-origin", redirect: "manual" })
    .then(function (r) { if (!r.ok) throw new Error(r.status || "login"); return r.json(); })
    .then(fillBooks)
    .catch(function (e) { msg(T.load + " (" + e.message + ")."); });
  loadList();
})();
