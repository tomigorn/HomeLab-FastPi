# Idempotent Authentik setup for Open WebUI on ai-server (ai.holy-grail.ch, repo HomeLab-AI-Server): forward auth plus Open WebUI's OIDC login, groups ai-users and ai-admins (Open WebUI maps the groups claim to its user/admin roles).
# The client secret goes straight into a file, never to the terminal:
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-ai-sso.py 2>/dev/null | grep '^AI_OIDC ' | cut -d' ' -f2- > ~/HomeLab-AI-Server/Docker/Open-WebUI/secrets/oidc.json
# Add a user to ai-users with -e ADD_USER=<username>, an Open WebUI admin to ai-admins with -e ADD_ADMIN=<username>. Remove apps and providers: -e REMOVE=1 (groups kept).
import json
import os
import secrets

from authentik.core.models import Application, Group, User
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.oauth2.models import (
    ClientType, OAuth2Provider, RedirectURI, RedirectURIMatchingMode, RedirectURIType, ScopeMapping)
from authentik.providers.proxy.models import ProxyMode, ProxyProvider

HOST = "https://ai.holy-grail.ch"
GROUP = "ai-users"
ADMIN_GROUP = "ai-admins"
REMOVE = os.environ.get("REMOVE") == "1"
ADD_USER = os.environ.get("ADD_USER", "")
ADD_ADMIN = os.environ.get("ADD_ADMIN", "")

outpost = Outpost.objects.get(name="authentik Embedded Outpost")

if REMOVE:
    Application.objects.filter(slug__in=["ai", "ai-login"]).delete()
    ProxyProvider.objects.filter(name="ai-proxy").delete()
    OAuth2Provider.objects.filter(name="ai-login").delete()
    print("REMOVED (groups ai-users, ai-admins kept)")
else:
    group, _ = Group.objects.get_or_create(name=GROUP)
    if ADD_USER:
        group.users.add(User.objects.get(username=ADD_USER))
    admin_group, _ = Group.objects.get_or_create(name=ADMIN_GROUP)
    if ADD_ADMIN:
        admin_group.users.add(User.objects.get(username=ADD_ADMIN))
    print("GROUPS ok, users=%d admins=%d" % (group.users.count(), admin_group.users.count()))

    src = ProxyProvider.objects.get(name="radarr-proxy")  # flows to copy
    proxy, _ = ProxyProvider.objects.update_or_create(name="ai-proxy", defaults={
        "mode": ProxyMode.FORWARD_SINGLE, "external_host": HOST, "access_token_validity": "hours=24",
        "authorization_flow": src.authorization_flow,
        "invalidation_flow": src.invalidation_flow})
    proxy.set_oauth_defaults()
    proxy.save()
    outpost.providers.add(proxy)

    src_oidc = OAuth2Provider.objects.get(name="jellyfin-oidc")
    login, _ = OAuth2Provider.objects.get_or_create(name="ai-login", defaults={
        "client_id": secrets.token_urlsafe(30), "client_secret": secrets.token_urlsafe(60),
        "authorization_flow": src_oidc.authorization_flow,
        "invalidation_flow": src_oidc.invalidation_flow})
    login.authorization_flow = src_oidc.authorization_flow
    login.invalidation_flow = src_oidc.invalidation_flow
    login.signing_key = src_oidc.signing_key
    login.client_type = ClientType.CONFIDENTIAL
    login.grant_types = ["authorization_code", "refresh_token"]
    login.include_claims_in_id_token = True
    login.redirect_uris = [RedirectURI(RedirectURIMatchingMode.STRICT, u, RedirectURIType.AUTHORIZATION)
                           for u in (f"{HOST}/oauth/oidc/login/callback", f"{HOST}/oauth/oidc/callback")]
    login.save()
    login.property_mappings.set([ScopeMapping.objects.get(managed=f"goauthentik.io/providers/oauth2/scope-{s}")
                                 for s in ("openid", "email", "profile")])
    print("PROVIDERS ok")

    for slug, name, provider in (("ai", "AI chat", proxy), ("ai-login", "AI chat login", login)):
        app, _ = Application.objects.update_or_create(slug=slug, defaults={
            "name": name, "provider": provider, "meta_launch_url": HOST})
        PolicyBinding.objects.get_or_create(target=app, group=group, defaults={"order": 0})
        PolicyBinding.objects.get_or_create(target=app, group=admin_group, defaults={"order": 1})
    print("APPS ok")
    outpost.save()
    print("AI_OIDC " + json.dumps({"client_id": login.client_id, "client_secret": login.client_secret},
                                  separators=(",", ":")))
    print("OK provisioned")
