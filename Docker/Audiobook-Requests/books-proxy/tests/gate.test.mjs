import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// njs/gate.js as nginx loads it (js_import), with a fake njs request object.
const SRC = readFileSync(new URL("../njs/gate.js", import.meta.url), "utf8");
const gate = new Function(SRC.replace(/export default/, "return"))();
const CONF = readFileSync(new URL("../nginx.conf", import.meta.url), "utf8");

function request({ method = "POST", uri = "/api/requests/manual", body = '{"title":"The Hunger Games","author":"Suzanne Collins"}', reply = { status: 204, headersOut: {} } } = {}) {
  const r = { method, uri, requestText: body, headersOut: {}, subrequests: [], redirect: null, returned: null };
  r.subrequest = (loc, opts) => { r.subrequests.push([loc, opts]); return Promise.resolve(reply); };
  r.internalRedirect = (to) => { r.redirect = to; };
  r.return = (status, text) => { r.returned = [status, text]; };
  return r;
}
const TEXT = '"Already in the library: The Hunger Games (EN), read by Carolyn McCormick."';
const OWNED = { status: 401, headersOut: { "X-Owned-Json": TEXT } };

test("allowed: the body goes to the importer, then the request to ABR", async () => {
  const r = request();
  await gate.manual(r);
  assert.deepEqual(r.subrequests, [["/_gate_body", { method: "POST", body: '{"title":"The Hunger Games","author":"Suzanne Collins"}' }]]);
  assert.equal(r.redirect, "@abr");
  assert.equal(r.returned, null);
});

test("reads pass without asking", async () => {
  const r = request({ method: "GET", body: "" });
  await gate.manual(r);
  assert.equal(r.subrequests.length, 0);
  assert.equal(r.redirect, "@abr");
});

test("owned, API: 409 with the importer's text, ABR never sees it", async () => {
  const r = request({ reply: OWNED });
  await gate.manual(r);
  assert.equal(r.redirect, null);
  assert.equal(r.returned[0], 409);
  assert.deepEqual(JSON.parse(r.returned[1]), { detail: JSON.parse(TEXT) });
  assert.equal(r.headersOut["Content-Type"], "application/json");
});

test("owned, htmx form: ABR's error toast", async () => {
  const r = request({ uri: "/search/manual/hx-add", body: "title=The+Hunger+Games&author=Suzanne+Collins", reply: OWNED });
  await gate.manual(r);
  assert.equal(r.returned[0], 200);
  assert.equal(r.headersOut["HX-Retarget"], "#toast-block");
  assert.equal(r.returned[1], `<div class="hidden" id="toast-block"><script>toast(${TEXT}, "error");</script></div>`);
});

test("limit reached: the same answers as the ASIN routes", async () => {
  let r = request({ reply: { status: 403, headersOut: {} } });
  await gate.manual(r);
  assert.deepEqual(r.returned, [429, '{"detail":"Limit reached: 5 audiobooks per 7 days"}']);
  r = request({ uri: "/search/manual/hx-add", reply: { status: 403, headersOut: {} } });
  await gate.manual(r);
  assert.match(r.returned[1], /toast\("Limit reached: 5 audiobooks per 7 days\. Please try again later\.", "error"\)/);
});

test("importer down: refused, never passed on", async () => {
  const r = request({ reply: { status: 502, headersOut: {} } });
  await gate.manual(r);
  assert.equal(r.redirect, null);
  assert.equal(r.returned[0], 502);
});

test("nginx: every request route asks the gate before ABR", () => {
  assert.match(CONF, /load_module modules\/ngx_http_js_module\.so;/);
  assert.match(CONF, /js_import gate from \/etc\/nginx\/njs\/gate\.js;/);
  for (const loc of ["location ~ ^/request/hx-add/ {", "location ~ ^/api/requests/[^/]+$ {"]) {
    const block = CONF.slice(CONF.indexOf(loc), CONF.indexOf("}", CONF.indexOf(loc)));
    assert.match(block, /auth_request \/_gate;/, loc);
    assert.match(block, /error_page 401 = @owned_/, loc);
    assert.match(block, /error_page 403 = @quota_/, loc);
  }
  for (const loc of ["location = /api/requests/manual {", "location = /search/manual/hx-add {"]) {
    const block = CONF.slice(CONF.indexOf(loc), CONF.indexOf("}", CONF.indexOf(loc)));
    assert.match(block, /js_content gate\.manual;/, loc);
  }
  assert.match(CONF, /return 409 '\{"detail":\$owned_json\}';/);
  assert.match(CONF, /location = \/_hg\/owned\.json \{\s*auth_request \/_hg\/bar\/_auth;\s*proxy_pass \$importer\/owned\$is_args\$args;/);
  assert.match(CONF, /<script src="\/_hg\/owned\.js" defer><\/script>/);
  assert.doesNotMatch(CONF, /\$importer\/quota/, "the gate does the quota too");
});
