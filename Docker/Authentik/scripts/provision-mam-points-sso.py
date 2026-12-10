# Idempotent Authentik setup for MAM points (mam-points.holy-grail.ch, Docker/MAM-Points): forward auth, bound to one user only (no group).
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-mam-points-sso.py
# Remove again: same command with REMOVE = True.
from authentik.core.models import Application, User
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.proxy.models import ProxyMode, ProxyProvider

REMOVE = False
HOST = "https://mam-points.holy-grail.ch"
SLUG = "mam-points"
USER = "tomigorn"

outpost = Outpost.objects.get(name="authentik Embedded Outpost")

if REMOVE:
    Application.objects.filter(slug=SLUG).delete()
    ProxyProvider.objects.filter(name="mam-points-proxy").delete()
    print("REMOVED")
else:
    src = ProxyProvider.objects.get(name="radarr-proxy")  # flows to copy
    p, _ = ProxyProvider.objects.update_or_create(name="mam-points-proxy", defaults={
        "mode": ProxyMode.FORWARD_SINGLE, "external_host": HOST, "access_token_validity": "hours=24",
        "authorization_flow": src.authorization_flow,
        "invalidation_flow": src.invalidation_flow})
    # Derives the redirect URIs from external_host; a bare ORM save leaves them empty.
    p.set_oauth_defaults()
    p.save()
    print("PROVIDER ok")
    app, _ = Application.objects.update_or_create(slug=SLUG, defaults={
        "name": "MAM points", "provider": p, "meta_launch_url": HOST})
    print("APP ok")
    user = User.objects.get(username=USER)
    # Exactly one binding: the user. Anything else on this app is removed, so the app never opens to a group or everyone.
    PolicyBinding.objects.filter(target=app).exclude(user=user).delete()
    PolicyBinding.objects.get_or_create(target=app, user=user, defaults={"order": 0})
    print("BINDING ok:", list(PolicyBinding.objects.filter(target=app).values_list("user__username", "group__name", "policy__name")))
    outpost.providers.add(p)
    print("OUTPOST ok")
