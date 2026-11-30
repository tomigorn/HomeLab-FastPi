#!/usr/bin/env python3
# Finamp's path end to end through Cloudflare: Quick Connect with the canary, approval in the web UI behind a real Holy Grail login, negative cases, downloads, revocation.
# Run through quickconnect-e2e.sh (grants and strips the canary); --no-login runs only the checks without a login. Prints PASS/FAIL/MEASURE lines; exit 0 only if every PASS check held.
import hashlib, http.cookiejar, json, os, secrets, socket, subprocess, sys, time, urllib.error, urllib.request
from pathlib import Path

AUTHENTIK = "/home/pi/Projects/Docker/Authentik/scripts"
sys.path.insert(0, AUTHENTIK)
import canary_login_test as canary  # noqa: E402

MUSIC = "https://music.holy-grail.ch"
JF = MUSIC + "/jellyfin"
LIBRARY = Path("/mnt/seagate-black/library/music")
ALBUMS = ("Peer Gynt", "Goldberg", "Symphony No. 40")
DEVICE = 'MediaBrowser Client="qc-e2e", Device="fastpi", DeviceId="qc-e2e-%s", Version="1"' % secrets.token_hex(4)
FAILED = []


def public_path(ip):
    """Resolve the holy-grail hosts to Cloudflare's address, so every request takes the internet path, not the LAN rewrite."""
    real = socket.getaddrinfo

    def resolve(host, *a, **kw):
        return real(ip if host.endswith("holy-grail.ch") else host, *a, **kw)
    socket.getaddrinfo = resolve


def result(ok, name, detail):
    print(("PASS " if ok else "FAIL ") + name + ": " + detail, flush=True)
    if not ok:
        FAILED.append(name)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **kw):
        return None


PLAIN = urllib.request.build_opener(NoRedirect)


def call(url, method="GET", body=None, headers=None, opener=None, raw=False):
    """(status, headers, body); never raises on an HTTP error."""
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(url, data=data, method=method)
    # Cloudflare refuses the default Python-urllib agent; Finamp is a Dart app
    r.add_header("User-Agent", "Dart/3.9 (dart:io) qc-e2e")
    for k, v in (headers or {}).items():
        r.add_header(k, v)
    if data is not None:
        r.add_header("Content-Type", "application/json")
    try:
        with (opener or PLAIN).open(r, timeout=120) as resp:
            b = resp.read()
            return resp.status, resp.headers, b if raw else b.decode(errors="replace")
    except urllib.error.HTTPError as e:
        b = e.read()
        return e.code, e.headers, b if raw else b.decode(errors="replace")


def jf(path, method="GET", body=None, token=None, raw=False):
    h = {"Authorization": DEVICE + (', Token="%s"' % token if token else "")}
    return call(JF + path, method, body, h, raw=raw)


def sso_login():
    """Real Holy Grail login + MFA as the canary; returns an opener carrying the session."""
    user, pw, b32 = canary.load_creds()
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))

    def step(payload=None):
        h = {"Accept": "application/json"}
        h.update({"X-authentik-CSRF": c.value for c in jar if c.name in ("authentik_csrf", "csrftoken")})
        s, _, b = call(canary.EXEC, "POST" if payload is not None else "GET", payload, h, opener)
        return json.loads(b)

    d = step()
    for _ in range(10):
        comp = d.get("component")
        if d.get("response_errors"):
            raise RuntimeError("login stage %s refused" % comp)
        if comp == "ak-stage-identification":
            d = step({"uid_field": user, "password": pw} if d.get("password_fields") else {"uid_field": user})
        elif comp == "ak-stage-password":
            d = step({"password": pw})
        elif comp == "ak-stage-authenticator-validate":
            dev = next(c for c in d.get("device_challenges", []) if c.get("device_class") == "totp")
            counter, wait = canary.fresh_counter()
            if wait:
                time.sleep(wait)
            d = step({"component": comp, "selected_challenge": dev, "code": canary.totp(b32, counter * 30)})
        elif comp == "ak-stage-user-login":
            d = step({"component": comp, "remember_me": True})
        elif comp == "xak-flow-redirect" or d.get("type") == "redirect":
            return opener
        else:
            raise RuntimeError("unexpected login stage %s" % comp)
    raise RuntimeError("login did not finish")


def web(opener, path, method="GET", body=None):
    """A request as the Navidrome web UI makes it (same origin, behind forward auth)."""
    h = {"Accept": "application/json", "Sec-Fetch-Site": "same-origin", "Origin": MUSIC}
    return call(MUSIC + path, method, body, h, opener)


def initiate():
    s, _, b = jf("/QuickConnect/Initiate", "POST")
    d = json.loads(b) if s == 200 else {}
    return s, d.get("Code", ""), d.get("Secret", "")


def redeem(secret):
    s, _, b = jf("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": secret})
    return s, (json.loads(b).get("AccessToken", "") if s == 200 else "")


def me(token):
    s, _, b = jf("/Users/Me", token=token)
    return s, (json.loads(b).get("Name", "") if s == 200 else "")


def security_checks():
    s, h, _ = jf("/System/Info/Public")
    # X-Robots-Tag comes only from music-secure-headers (Cloudflare rewrites HSTS)
    result(s == 200 and h.get("X-Robots-Tag") == "noindex, nofollow", "public-info", "%s X-Robots-Tag=%s" % (s, h.get("X-Robots-Tag")))
    for path in ("/Users/AuthenticateByName", "/users/authenticatebyname", "//Users//AuthenticateByName/"):
        s, _, b = jf(path, "POST", {"Username": "admin", "Pw": "x"})
        result(s == 403 and not b.startswith("error code"), "password-login-blocked", "%s -> %s %s" % (path, s, b[:20].strip()))
    for name in ("admin", "canary-test"):
        s, _, _ = call(JF + "/Users/Me", headers={"X-authentik-username": name, "Authorization": DEVICE})
        result(s == 401, "forged-header-jellyfin", "as %s -> %s" % (name, s))
    s, h, _ = call(MUSIC + "/api/user", headers={"X-authentik-username": "admin"})
    loc = h.get("Location", "")
    result(s in (302, 401) and (s == 401 or "sso.holy-grail.ch" in loc), "forged-header-web", "%s %s" % (s, loc[:50]))
    s, _, _ = call(JF + "/../api/user", headers={"X-authentik-username": "admin"})
    result(s != 200, "forged-header-dotdot", str(s))


def quick_connect(opener):
    s, code, secret = initiate()
    result(s == 200 and len(code) == 6 and code.isdigit() and secret, "initiate", "status %s code %s" % (s, "issued" if code else "none"))
    s, _, b = jf("/QuickConnect/Connect?Secret=" + secret)
    result(s == 200 and json.loads(b).get("Authenticated") is False, "connect-before-approval", "%s Authenticated=%s" % (s, json.loads(b).get("Authenticated") if s == 200 else "-"))
    s, token = redeem(secret)
    result(not token, "no-token-without-approval", "redeem -> %s" % s)
    s, _, b = web(opener, "/api/quickconnect?code=" + code)
    result(s == 200 and '"appName":"qc-e2e"' in b, "web-lookup", "%s %s" % (s, b[:80].strip()))
    s, _, b = web(opener, "/api/quickconnect/authorize", "POST", {"code": code})
    result(s == 200, "web-approve", "%s %s" % (s, b[:80].strip()))
    s, _, b = jf("/QuickConnect/Connect?Secret=" + secret)
    result(s == 200 and json.loads(b).get("Authenticated") is True, "connect-after-approval", str(s))
    s, token = redeem(secret)
    result(s == 200 and token, "token-issued", "redeem -> %s" % s)
    s2, again = redeem(secret)
    result(not again, "secret-single-use", "second redeem -> %s" % s2)
    s, name = me(token)
    result(s == 200 and name == "canary-test", "token-works", "Users/Me -> %s %s" % (s, name))
    return token


def library_checks(token):
    s, _, b = jf("/Items?IncludeItemTypes=MusicAlbum&Recursive=true", token=token)
    names = [i.get("Name", "") for i in json.loads(b).get("Items", [])] if s == 200 else []
    for a in ALBUMS:
        hit = next((n for n in names if a.lower() in n.lower()), None)
        result(bool(hit), "album-visible", "%s -> %s" % (a, hit))
        if hit:
            alb = next(i for i in json.loads(b)["Items"] if i["Name"] == hit)
            s2, _, img = jf("/Items/%s/Images/Primary" % alb["Id"], raw=True)
            result(s2 == 200 and len(img) > 1000, "cover-art", "%s -> %s %d bytes" % (hit, s2, len(img)))


def find_track(token, term, suffix):
    s, _, b = jf("/Items?IncludeItemTypes=Audio&Recursive=true&Fields=Path,MediaSources&SearchTerm=" + urllib.request.quote(term), token=token)
    for i in json.loads(b).get("Items", []) if s == 200 else []:
        if (i.get("Container") or "").lower() == suffix or (i.get("Path") or "").lower().endswith("." + suffix):
            return i
    return None


def sha256_of_library_size(size):
    for p in LIBRARY.rglob("*"):
        if p.is_file() and p.stat().st_size == size:
            yield p, hashlib.sha256(p.read_bytes()).hexdigest()


def opus_seconds(body):
    """Length of a streamed Ogg Opus file: last page's granule position minus pre-skip, at 48 kHz (a piped stream has no duration header)."""
    last, head = body.rfind(b"OggS"), body.find(b"OpusHead")
    if last < 0 or head < 0:
        return 0.0
    granule = int.from_bytes(body[last + 6:last + 14], "little")
    pre_skip = int.from_bytes(body[head + 10:head + 12], "little")
    return (granule - pre_skip) / 48000


def download_checks(token):
    t = find_track(token, "Morning", "flac")
    result(t is not None, "track-found", "FLAC Morning -> %s" % (t or {}).get("Id"))
    if not t:
        return
    s, h, body = jf("/Items/%s/Download" % t["Id"], token=token, raw=True)
    digest = hashlib.sha256(body).hexdigest()
    match = next((str(p) for p, d in sha256_of_library_size(len(body)) if d == digest), None)
    result(s == 200 and match and h.get("Content-Length") == str(len(body)), "download-original", "%s %d bytes, Content-Length %s, sha256 = %s" % (s, len(body), h.get("Content-Length"), match))
    q = "Container=opus&AudioCodec=opus&TranscodingContainer=ogg&TranscodingProtocol=http&MaxStreamingBitrate=128000&api_key=%s" % token
    s, h, body = jf("/Audio/%s/universal?%s" % (t["Id"], q), raw=True)
    probe = subprocess.run(["docker", "exec", "-i", "navidrome", "ffprobe", "-v", "error", "-show_entries", "stream=codec_name", "-of", "json", "-"], input=body, capture_output=True)
    codec = (json.loads(probe.stdout or b"{}").get("streams") or [{}])[0].get("codec_name")
    dur = opus_seconds(body)
    want = (t.get("RunTimeTicks") or 0) / 1e7
    length_ok = h.get("Content-Length") in (None, str(len(body)))
    result(s == 200 and body[:4] == b"OggS" and codec == "opus" and abs(dur - want) < 2 and length_ok, "download-opus", "%s %d bytes, codec %s, %.1fs of %.1fs, Content-Length %s" % (s, len(body), codec, dur, want, h.get("Content-Length")))


def revocation(opener, token):
    subprocess.run(["bash", AUTHENTIK + "/canary-groups.sh", "remove", "music-users"], check=True, capture_output=True)
    t0 = time.time()
    print("MEASURE group-removed: canary out of music-users", flush=True)
    web_s = tok_s = None
    for _ in range(9):
        time.sleep(15)
        web_s = web(opener, "/api/quickconnect?code=000000")[0]
        tok_s = me(token)[0]
        print("MEASURE after %3ds: web UI session -> %s, Jellyfin token -> %s" % (time.time() - t0, web_s, tok_s), flush=True)
    s, code, secret = initiate()
    s_appr = web(opener, "/api/quickconnect/authorize", "POST", {"code": code})[0]
    print("MEASURE new approval after removal -> %s" % s_appr, flush=True)
    pw = secrets.token_urlsafe(32)
    # the CLI reads the password from a terminal only; script(1) gives it one
    p = subprocess.run(["script", "-qec", "docker exec -it navidrome navidrome -n user edit -u canary-test --set-password", "/dev/null"], input=(pw + "\n" + pw + "\n").encode(), capture_output=True)
    print("MEASURE password reset via CLI -> exit %s" % p.returncode, flush=True)
    s, _ = me(token)
    result(s == 401, "revoked-by-password-change", "Users/Me with the old token -> %s" % s)


def main():
    public_path(os.environ["PUBLIC_IP"])
    security_checks()
    if "--no-login" in sys.argv:
        print("FAILED: " + " ".join(FAILED) if FAILED else "ALL PASS")
        return 1 if FAILED else 0
    opener = sso_login()
    print("PASS sso-login: canary signed in with MFA", flush=True)
    token = quick_connect(opener)
    if token:
        library_checks(token)
        download_checks(token)
        revocation(opener, token)
    print("FAILED: " + " ".join(FAILED) if FAILED else "ALL PASS")
    return 1 if FAILED else 0


if __name__ == "__main__":
    sys.exit(main())
