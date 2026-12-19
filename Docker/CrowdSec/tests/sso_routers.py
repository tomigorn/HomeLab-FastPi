#!/usr/bin/env python3
# Prints the routers (sorted, space separated) that sit behind the Authentik forward auth, directly or through a middleware chain.
import glob, sys, yaml
mw, rt = {}, {}
for f in glob.glob(sys.argv[1] + "/*.yml"):
    h = (yaml.safe_load(open(f)) or {}).get("http", {})
    mw.update(h.get("middlewares") or {})
    rt.update(h.get("routers") or {})
def sso(name):
    n = name.split("@")[0]
    if n in ("authentik", "authentik-basic"):
        return True
    m = mw.get(n) or {}
    return any(sso(x) for x in (m.get("chain") or {}).get("middlewares", []))
print(" ".join(sorted(n for n, r in rt.items() if any(sso(x) for x in r.get("middlewares") or []))))
