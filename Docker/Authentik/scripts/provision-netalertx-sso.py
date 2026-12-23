# Idempotent Authentik setup for NetAlertX (netalertx.holy-grail.ch, Docker/NetAlertX): forward auth, bound to the group homelab-admins only (LAN device inventory).
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-netalertx-sso.py
# Remove again: same command with REMOVE = True.
from authentik.core.models import Application, Group
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.proxy.models import ProxyMode, ProxyProvider

REMOVE = False
HOST = "https://netalertx.holy-grail.ch"
SLUG = "netalertx"
PROVIDER = "netalertx-proxy"
GROUP = "homelab-admins"

outpost = Outpost.objects.get(name="authentik Embedded Outpost")

if REMOVE:
    Application.objects.filter(slug=SLUG).delete()
    ProxyProvider.objects.filter(name=PROVIDER).delete()
    print("REMOVED")
else:
    src = ProxyProvider.objects.get(name="radarr-proxy")  # flows to copy
    p, _ = ProxyProvider.objects.update_or_create(name=PROVIDER, defaults={
        "mode": ProxyMode.FORWARD_SINGLE, "external_host": HOST, "access_token_validity": "hours=24",  # leak-check: ok
        "authorization_flow": src.authorization_flow,
        "invalidation_flow": src.invalidation_flow})
    # Derives the redirect URIs from external_host; a bare ORM save leaves them empty.
    p.set_oauth_defaults()
    p.save()
    print("PROVIDER ok")
    app, _ = Application.objects.update_or_create(slug=SLUG, defaults={
        "name": "NetAlertX", "provider": p, "meta_launch_url": HOST})
    print("APP ok")
    group = Group.objects.get(name=GROUP)
    # Exactly one binding: the group. Anything else on this app is removed, so the app never opens to everyone.
    PolicyBinding.objects.filter(target=app).exclude(group=group).delete()
    PolicyBinding.objects.get_or_create(target=app, group=group, defaults={"order": 0})
    print("BINDING ok:", list(PolicyBinding.objects.filter(target=app).values_list("user__username", "group__name", "policy__name")))
    outpost.providers.add(p)
    print("OUTPOST ok")
