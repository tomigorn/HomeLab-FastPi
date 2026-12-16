// Manual requests carry the book in the body (title, author), which auth_request cannot see: ask the importer's /gate with the body, then pass the request to ABR.
// Same answers as the ASIN routes in nginx.conf: already in the library = 409 / error toast, limit reached = 429 / error toast.
var LIMIT = "Limit reached: 5 audiobooks per 7 days";

function toast(r, json) {
  r.headersOut["Content-Type"] = "text/html";
  r.headersOut["HX-Retarget"] = "#toast-block";
  r.return(200, '<div class="hidden" id="toast-block"><script>toast(' + json + ', "error");</script></div>');
}

function api(r, status, json) {
  r.headersOut["Content-Type"] = "application/json";
  r.return(status, '{"detail":' + json + "}");
}

async function manual(r) {
  if (r.method !== "POST") {
    r.internalRedirect("@abr");
    return;
  }
  var reply = await r.subrequest("/_gate_body", { method: "POST", body: r.requestText || "" });
  if (reply.status === 204) {
    r.internalRedirect("@abr");
    return;
  }
  var htmx = r.uri.indexOf("/search/") === 0;
  if (reply.status === 401) {
    var owned = reply.headersOut["X-Owned-Json"] || '"Already in the library"';
    if (htmx) toast(r, owned); else api(r, 409, owned);
  } else if (reply.status === 403) {
    if (htmx) toast(r, JSON.stringify(LIMIT + ". Please try again later.")); else api(r, 429, JSON.stringify(LIMIT));
  } else {
    r.return(502, "request check not available");
  }
}

export default { manual };
