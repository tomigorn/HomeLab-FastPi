# Idempotent Authentik setup for the due dates page (due-dates.holy-grail.ch, Docker/Due-Dates): forward auth, bound to one user only (no group). Takes over the former "MAM points" app and provider (renamed, new host).
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-due-dates-sso.py
# Remove again: same command with REMOVE = True.
from authentik.core.models import Application, User
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.proxy.models import ProxyMode, ProxyProvider

REMOVE = False
HOST = "https://due-dates.holy-grail.ch"
SLUG = "due-dates"
PROVIDER = "due-dates-proxy"
USER = "tomigorn"

outpost = Outpost.objects.get(name="authentik Embedded Outpost")

if REMOVE:
    Application.objects.filter(slug=SLUG).delete()
    ProxyProvider.objects.filter(name=PROVIDER).delete()
    print("REMOVED")
else:
    ProxyProvider.objects.filter(name="mam-points-proxy").update(name=PROVIDER)
    Application.objects.filter(slug="mam-points").update(slug=SLUG)
    src = ProxyProvider.objects.get(name="radarr-proxy")  # flows to copy
    p, _ = ProxyProvider.objects.update_or_create(name=PROVIDER, defaults={
        "mode": ProxyMode.FORWARD_SINGLE, "external_host": HOST, "access_token_validity": "hours=24",
        "authorization_flow": src.authorization_flow,
        "invalidation_flow": src.invalidation_flow})
    # Derives the redirect URIs from external_host; a bare ORM save leaves them empty.
    p.set_oauth_defaults()
    p.save()
    print("PROVIDER ok")
    app, _ = Application.objects.update_or_create(slug=SLUG, defaults={
        "name": "Due dates", "provider": p, "meta_launch_url": HOST})
    print("APP ok")
    user = User.objects.get(username=USER)
    # Exactly one binding: the user. Anything else on this app is removed, so the app never opens to a group or everyone.
    PolicyBinding.objects.filter(target=app).exclude(user=user).delete()
    PolicyBinding.objects.get_or_create(target=app, user=user, defaults={"order": 0})
    print("BINDING ok:", list(PolicyBinding.objects.filter(target=app).values_list("user__username", "group__name", "policy__name")))
    outpost.providers.add(p)
    print("OUTPOST ok")
