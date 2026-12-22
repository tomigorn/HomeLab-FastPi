// Canary login for browser tests: login(ctx) signs a Playwright context in at the SSO. The caller enables and disables the canary.
const crypto = require("crypto"), fs = require("fs"), path = require("path");
const SSO = "https://sso.holy-grail.ch";
const env = Object.fromEntries(fs.readFileSync(path.join(__dirname, "..", "secrets", "canary.env"), "utf8").split("\n")
  .filter((l) => l.includes("=") && !l.startsWith("#")).map((l) => { const i = l.indexOf("="); return [l.slice(0, i), l.slice(i + 1)]; }));

function b32(s) {
  let bits = "", out = [];
  for (const c of s.replace(/=+$/, "")) bits += "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".indexOf(c).toString(2).padStart(5, "0");
  for (let i = 0; i + 8 <= bits.length; i += 8) out.push(parseInt(bits.slice(i, i + 8), 2));
  return Buffer.from(out);
}
function totp(step) {
  const c = Buffer.alloc(8); c.writeBigUInt64BE(BigInt(step));
  const m = crypto.createHmac("sha1", b32(env.CANARY_TOTP_B32)).update(c).digest();
  return String((m.readUInt32BE(m[19] & 15) & 0x7fffffff) % 1e6).padStart(6, "0");
}
let lastStep = 0;
async function freshCode() {
  while (Math.floor(Date.now() / 30000) === lastStep) await new Promise((r) => setTimeout(r, 1000));
  lastStep = Math.floor(Date.now() / 30000);
  return totp(lastStep);
}
async function login(ctx) {
  const url = SSO + "/api/v3/flows/executor/default-authentication-flow/?query=";
  const post = async (data) => {
    const csrf = (await ctx.cookies()).find((c) => c.name === "authentik_csrf" || c.name === "csrftoken");
    return (await ctx.request.post(url, { data, headers: { "X-authentik-CSRF": csrf ? csrf.value : "" } })).json();
  };
  let d = await (await ctx.request.get(url)).json();
  for (let i = 0; i < 10; i++) {
    const c = d.component;
    if (c === "ak-stage-identification") d = await post(d.password_fields ? { uid_field: env.CANARY_USERNAME, password: env.CANARY_PASSWORD } : { uid_field: env.CANARY_USERNAME });
    else if (c === "ak-stage-password") d = await post({ password: env.CANARY_PASSWORD });
    else if (c === "ak-stage-authenticator-validate") d = await post({ component: c, selected_challenge: d.device_challenges.find((x) => x.device_class === "totp"), code: await freshCode() });
    else if (c === "ak-stage-user-login") d = await post({ component: c, remember_me: true });
    else if (c === "xak-flow-redirect" || d.type === "redirect") return;
    else throw new Error("login stopped at " + c + " " + JSON.stringify(d.response_errors || ""));
  }
  throw new Error("login did not finish");
}

module.exports = { SSO, login };
