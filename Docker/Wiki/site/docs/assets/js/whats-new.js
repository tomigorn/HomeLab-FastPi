(function () {
  var KEY = "wn-tag";

  function stored() {
    try { return localStorage.getItem(KEY) || ""; } catch (e) { return ""; }
  }
  function store(tag) {
    try { localStorage.setItem(KEY, tag); } catch (e) {}
  }

  function apply(bar, tag) {
    var known = Array.prototype.some.call(bar.querySelectorAll("button"), function (b) { return b.dataset.tag === tag; });
    if (!known) tag = "";
    Array.prototype.forEach.call(bar.querySelectorAll("button"), function (b) {
      b.setAttribute("aria-pressed", b.dataset.tag === tag ? "true" : "false");
    });
    var article = bar.parentNode;
    var heading = null, shown = 0;
    function flush() { if (heading) heading.hidden = !!tag && shown === 0; }
    Array.prototype.forEach.call(article.children, function (el) {
      if (el.tagName === "H2") { flush(); heading = el; shown = 0; }
      else if (el.classList.contains("wn-entry")) {
        var match = !tag || el.dataset.tags.split(" ").indexOf(tag) >= 0;
        el.hidden = !match;
        if (match) shown++;
      }
    });
    flush();
    return tag;
  }

  function init() {
    var bar = document.querySelector(".wn-filter");
    if (!bar || bar.dataset.ready) return;
    bar.dataset.ready = "1";
    bar.hidden = false;
    var param = new URLSearchParams(location.search).get("tag");
    apply(bar, param !== null ? param : stored());
    bar.addEventListener("click", function (e) {
      var b = e.target.closest("button");
      if (!b) return;
      var tag = apply(bar, b.dataset.tag);
      store(tag);
      var url = location.pathname + (tag ? "?tag=" + encodeURIComponent(tag) : "") + location.hash;
      history.replaceState(null, "", url);
    });
  }

  if (window.document$) window.document$.subscribe(init);
  else document.addEventListener("DOMContentLoaded", init);
})();
