# AI login without Cloudflare (spec docs/specs/ai-direct-https.md): gives the ai-proxy provider its own proxy outpost "ai-direct" (container authentik-outpost-ai, browser host auth.holy-grail.ch). It stays on the embedded outpost (browser host sso.holy-grail.ch) too, so ai keeps working whichever outpost Traefik asks (Traefik/scripts/ai-direct-auth-switch.sh).
# The ai-login OIDC provider needs no change: its issuer follows the request host and its redirect URIs stay on ai.holy-grail.ch.
#   cd Docker/Authentik && docker compose exec -T -e MODE=apply server ak shell < scripts/ai-direct-outpost.py 2>/dev/null | sed -n 's/^AI_OUTPOST_TOKEN /AUTHENTIK_TOKEN=/p' > secrets/outpost-ai.env
#   MODE=status: where ai-proxy is assigned.  MODE=rollback: outpost ai-direct deleted (ai-proxy stays on the embedded one).
import os

from authentik.outposts.models import Outpost, OutpostType
from authentik.providers.proxy.models import ProxyProvider

MODE = os.environ.get("MODE", "status")
NAME = "ai-direct"
BROWSER = "https://auth.holy-grail.ch"

embedded = Outpost.objects.get(name="authentik Embedded Outpost")
proxy = ProxyProvider.objects.get(name="ai-proxy")

if MODE == "apply":
    outpost, _ = Outpost.objects.get_or_create(name=NAME, defaults={"type": OutpostType.PROXY})
    config = dict(embedded._config)
    config["authentik_host"] = BROWSER
    config["authentik_host_browser"] = BROWSER
    outpost.type = OutpostType.PROXY
    outpost.service_connection = None
    outpost._config = config
    outpost.save()
    outpost.providers.set([proxy])
    print("AI_OUTPOST_TOKEN " + outpost.token.key)
elif MODE == "rollback":
    embedded.providers.add(proxy)
    embedded.save()
    Outpost.objects.filter(name=NAME).delete()
    print("ROLLED BACK")

for o in Outpost.objects.filter(providers=proxy):
    print("STATUS ai-proxy on outpost %r" % o.name)
print("STATUS outpost %s exists: %s" % (NAME, Outpost.objects.filter(name=NAME).exists()))
