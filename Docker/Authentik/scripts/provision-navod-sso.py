# Idempotent Authentik setup for Navod (navod.holy-grail.ch): forward auth, only for the group navod-users.
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-navod-sso.py
# Add a member: -e ADD_USER=<username>. Remove again: same command with REMOVE = True (group kept).
import os

from authentik.core.models import Application, Group, User
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.proxy.models import ProxyMode, ProxyProvider

REMOVE = False
HOST = "https://navod.holy-grail.ch"
GROUP = "navod-users"

outpost = Outpost.objects.get(name="authentik Embedded Outpost")

if REMOVE:
    Application.objects.filter(slug="navod").delete()
    ProxyProvider.objects.filter(name="navod-proxy").delete()
    print("REMOVED")
else:
    src = ProxyProvider.objects.get(name="radarr-proxy")  # flows to copy
    p, _ = ProxyProvider.objects.update_or_create(name="navod-proxy", defaults={
        "mode": ProxyMode.FORWARD_SINGLE, "external_host": HOST, "access_token_validity": "hours=24",
        "authorization_flow": src.authorization_flow,
        "invalidation_flow": src.invalidation_flow})
    # Derives the redirect URIs from external_host; a bare ORM save leaves them empty.
    p.set_oauth_defaults()
    p.save()
    print("PROVIDER ok")
    app, _ = Application.objects.update_or_create(slug="navod", defaults={
        "name": "Návody", "provider": p, "meta_launch_url": HOST})
    group, _ = Group.objects.get_or_create(name=GROUP)
    PolicyBinding.objects.update_or_create(target=app, group=group, defaults={"order": 0, "enabled": True, "negate": False})
    print("APP ok")
    if name := os.environ.get("ADD_USER"):
        group.users.add(User.objects.get(username=name))
        print("MEMBER added")
    outpost.providers.add(p)
    print("OUTPOST ok")
