(function () {
  "use strict";

  var DOMAIN = ".holy-grail.ch";
  var LOCAL_ONLY = ["adguard", "ai-api", "bazarr", "due-dates", "grafana", "ha", "netalertx", "portainer", "prowlarr", "prowlarr-audiobooks", "qbittorrent",
    "qbittorrent-audiobooks", "radarr", "sabnzbd", "sabnzbd-audiobooks", "sonarr", "stonks", "traefik",
    "vpn-status-beefy", "vpn-status-mouse", "wg-easy", "wiki-admin"];
  // Traefik answers 403 here from outside (router authentik-admin, local-networks@file).
  var PROBE = "/if/admin/";
  var PROBE_EVERY_MS = 30000;
  var SCAN_EVERY_MS = 1500;
  var NOTE_MS = 2500;
  var MARK = "data-hg-vpn";
  var NOTE = "Only works on the VPN or at home";
  var LINE = "linear-gradient(to top right,transparent calc(50% - 1px),#8592a8 calc(50% - 1px),#8592a8 calc(50% + 1px),transparent calc(50% + 1px))";
  var CSS = "[" + MARK + "],[" + MARK + "]:hover{box-shadow:none!important;border-color:#8592a8!important;cursor:not-allowed}" +
    "[" + MARK + "] a{cursor:not-allowed}" +
    "[part=\"row\"][" + MARK + "]{position:relative}" +
    ".hg-vpn-veil{position:absolute;inset:0;z-index:3;pointer-events:none;background-color:rgba(226,229,235,.8);background-image:" + LINE + "}" +
    ":host([theme=\"dark\"]) .hg-vpn-veil{background-color:rgba(13,21,36,.8)}" +
    "[" + MARK + "] [part=\"card-title\"],[" + MARK + "] [part=\"row-title\"]{position:relative;z-index:4;color:#4f596b!important}" +
    ":host([theme=\"dark\"]) [" + MARK + "] [part=\"card-title\"],:host([theme=\"dark\"]) [" + MARK + "] [part=\"row-title\"]{color:#b4bdcc!important}" +
    ".hg-vpn-badge{position:absolute;top:6px;left:6px;z-index:4;font-size:12px;font-weight:700;line-height:18px;padding:0 6px;color:#ffe7a3;background-color:#3a2d0c;border:1px solid #e9b949;border-radius:6px;pointer-events:none}" +
    "[part=\"row\"] .hg-vpn-badge{top:50%;left:auto;right:48px;transform:translateY(-50%)}" +
    ".hg-vpn-badge s{text-decoration-thickness:2px}" +
    ".hg-vpn-note{position:absolute;left:50%;top:50%;z-index:5;display:none;width:max-content;max-width:calc(100% - 16px);box-sizing:border-box;transform:translate(-50%,-50%);padding:6px 10px;font-size:13px;font-weight:600;line-height:18px;text-align:center;color:#ffe7a3;background-color:#3a2d0c;border:1px solid #e9b949;border-radius:6px;pointer-events:none}" +
    ".hg-vpn-note.hg-show{display:block}" +
    ".hg-vpn-note.hg-show~.hg-vpn-badge{visibility:hidden}";

  function isLocalOnly(href) {
    var host;
    try {
      host = new URL(href).hostname;
    } catch (e) {
      return false;
    }
    if (host.slice(-DOMAIN.length) !== DOMAIN) return false;
    return LOCAL_ONLY.indexOf(host.slice(0, -DOMAIN.length)) !== -1;
  }

  function networkFromStatus(status) {
    if (status === 403) return "outside";
    return status >= 200 && status < 400 ? "home" : "unknown";
  }

  if (typeof module !== "undefined") {
    module.exports = {
      isLocalOnly: isLocalOnly,
      networkFromStatus: networkFromStatus,
      localOnlyHosts: function () { return LOCAL_ONLY; },
    };
    return;
  }

  var network = "unknown";
  var libraryRoot = null;

  function findLibraryRoot(root) {
    if (root.querySelector('[part="app-list"]')) return root;
    var all = root.querySelectorAll("*");
    for (var i = 0; i < all.length; i++) {
      if (all[i].shadowRoot) {
        var found = findLibraryRoot(all[i].shadowRoot);
        if (found) return found;
      }
    }
    return null;
  }

  function addStyle(root) {
    if (root.querySelector("#hg-vpn-style")) return;
    var style = document.createElement("style");
    style.id = "hg-vpn-style";
    style.textContent = CSS;
    root.appendChild(style);
  }

  function markCard(card, off) {
    var link = card.querySelector("a[href]");
    if (off) {
      card.setAttribute(MARK, "");
      if (!card.querySelector(".hg-vpn-veil")) {
        var veil = document.createElement("span");
        veil.className = "hg-vpn-veil";
        var badge = document.createElement("span");
        badge.className = "hg-vpn-badge";
        badge.innerHTML = "<span aria-hidden=\"true\">⚠</span> <s>VPN</s>";
        var note = document.createElement("span");
        note.className = "hg-vpn-note";
        note.setAttribute("role", "status");
        card.appendChild(veil);
        card.appendChild(note);
        card.appendChild(badge);
      }
      if (link) {
        link.setAttribute("aria-disabled", "true");
        link.setAttribute("tabindex", "-1");
        link.setAttribute("title", NOTE);
      }
    } else if (card.hasAttribute(MARK)) {
      card.removeAttribute(MARK);
      var added = card.querySelectorAll(".hg-vpn-veil,.hg-vpn-badge,.hg-vpn-note");
      for (var i = 0; i < added.length; i++) added[i].remove();
      if (link) {
        link.removeAttribute("aria-disabled");
        link.setAttribute("tabindex", "0");
        link.removeAttribute("title");
      }
    }
  }

  function showNote(card) {
    var note = card.querySelector(".hg-vpn-note");
    if (!note) return;
    clearTimeout(note.hgTimer);
    note.textContent = NOTE;
    note.classList.add("hg-show");
    note.hgTimer = setTimeout(function () {
      note.classList.remove("hg-show");
      note.textContent = "";
    }, NOTE_MS);
  }

  function scan() {
    if (!libraryRoot || !libraryRoot.host || !libraryRoot.host.isConnected) libraryRoot = findLibraryRoot(document);
    if (!libraryRoot) return;
    var list = libraryRoot.querySelector('[part="app-list"]');
    if (!list) return;
    addStyle(libraryRoot);
    var cards = list.querySelectorAll('[part="card"],[part="row"]');
    for (var i = 0; i < cards.length; i++) {
      var link = cards[i].querySelector("a[href]");
      markCard(cards[i], network === "outside" && !!link && isLocalOnly(link.href));
    }
  }

  function probe() {
    fetch(PROBE, { method: "HEAD", cache: "no-store", redirect: "manual" }).then(function (r) {
      var next = r.type === "opaqueredirect" ? "home" : networkFromStatus(r.status);
      if (next !== "unknown") network = next;
      scan();
    }).catch(function () {});
  }

  document.addEventListener("click", function (event) {
    var path = event.composedPath();
    for (var i = 0; i < path.length; i++) {
      if (path[i].hasAttribute && path[i].hasAttribute(MARK)) {
        if (path.some(function (n) { return n.tagName === "A"; })) {
          event.preventDefault();
          event.stopImmediatePropagation();
        }
        showNote(path[i]);
        return;
      }
    }
  }, true);

  probe();
  setInterval(probe, PROBE_EVERY_MS);
  setInterval(scan, SCAN_EVERY_MS);
  window.addEventListener("focus", probe);
  window.addEventListener("online", probe);
})();
