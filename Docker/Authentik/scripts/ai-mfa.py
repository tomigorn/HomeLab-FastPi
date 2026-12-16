# AI chat (apps ai + ai-login) gets its own login and a second-factor check, other apps keep theirs (spec docs/specs/ai-mfa-sessions.md).
# Flow ai-authentication: same identification + password stages, second factor by stage ai-mfa-validation, login stage ai-authentication-login (7 days, no "stay signed in").
# Flow ai-authorization: stage ai-mfa-validation again; it is skipped for 7 days after a code in that browser (signed cookie), so a login from another app costs one code on the first AI visit and again every 7 days (owner 2026-12-16; was 12 h).
# Enrolment for users without a device: authenticator app only (kept from the auth.holy-grail.ch time; AI logins are on sso.holy-grail.ch since 2026-12-14).
#   cd Docker/Authentik && docker compose exec -T -e MODE=status server ak shell < scripts/ai-mfa.py
#   MODE=backup prints one "BACKUP {json}" line (provider values before apply); MODE=apply; MODE=rollback needs -e BACKUP='<json>' (wrapper: scripts/ai-mfa.sh).
import json
import os

from authentik.core.models import User
from authentik.flows.models import Flow, FlowDesignation, FlowStageBinding, FlowAuthenticationRequirement
from authentik.policies.models import PolicyBinding
from authentik.policies.reputation.models import ReputationPolicy
from authentik.providers.oauth2.models import OAuth2Provider
from authentik.providers.proxy.models import ProxyProvider
from authentik.stages.authenticator_totp.models import AuthenticatorTOTPStage, TOTPDevice
from authentik.stages.authenticator_validate.models import AuthenticatorValidateStage
from authentik.stages.authenticator_webauthn.models import WebAuthnDevice
from authentik.stages.user_login.models import UserLoginStage

MODE = os.environ.get("MODE", "status")
AUTHN, AUTHZ, MFA, LOGIN = "ai-authentication", "ai-authorization", "ai-mfa-validation", "ai-authentication-login"
TTL = "days=7"
WANT_MFA = {"device_classes": ["static", "totp", "webauthn"], "not_configured_action": "configure",
            "last_auth_threshold": TTL}
WANT_LOGIN = {"session_duration": TTL, "remember_me_offset": "seconds=0"}


def providers():
    return ProxyProvider.objects.get(name="ai-proxy"), OAuth2Provider.objects.get(name="ai-login")


def bind(flow, order, stage, policy=None):
    fsb, _ = FlowStageBinding.objects.update_or_create(target=flow, order=order, defaults={"stage": stage})
    if policy:
        PolicyBinding.objects.update_or_create(target=fsb, policy=policy, defaults={"order": 10, "negate": False, "enabled": True})


if MODE == "backup":
    proxy, oidc = providers()
    print("BACKUP " + json.dumps({
        "proxy": {"authentication_flow": proxy.authentication_flow_id and proxy.authentication_flow.slug,
                  "authorization_flow": proxy.authorization_flow.slug, "access_token_validity": proxy.access_token_validity},
        "oidc": {"authentication_flow": oidc.authentication_flow_id and oidc.authentication_flow.slug,
                 "authorization_flow": oidc.authorization_flow.slug, "refresh_token_validity": oidc.refresh_token_validity}}))

elif MODE == "apply":
    default = Flow.objects.get(slug="default-authentication-flow")
    stage, _ = AuthenticatorValidateStage.objects.get_or_create(name=MFA)
    for k, v in WANT_MFA.items():
        setattr(stage, k, v)
    stage.save()
    stage.configuration_stages.set([AuthenticatorTOTPStage.objects.get(name="default-authenticator-totp-setup")])
    login, _ = UserLoginStage.objects.get_or_create(name=LOGIN)
    for k, v in WANT_LOGIN.items():
        setattr(login, k, v)
    login.save()

    authn, _ = Flow.objects.update_or_create(slug=AUTHN, defaults={
        "name": "AI chat sign-in", "title": default.title, "designation": FlowDesignation.AUTHENTICATION,
        "authentication": default.authentication, "layout": default.layout, "denied_action": default.denied_action,
        "policy_engine_mode": default.policy_engine_mode})
    for b in FlowStageBinding.objects.filter(target=default, order__in=(10, 20)):
        pb = PolicyBinding.objects.filter(target=b).first()
        bind(authn, b.order, b.stage, pb.policy if pb else None)
    bind(authn, 30, stage)
    bind(authn, 100, login)
    FlowStageBinding.objects.filter(target=authn).exclude(order__in=(10, 20, 30, 100)).delete()

    authz, _ = Flow.objects.update_or_create(slug=AUTHZ, defaults={
        "name": "AI chat: confirm it's you", "title": "Confirm it's you", "designation": FlowDesignation.AUTHORIZATION,
        "authentication": FlowAuthenticationRequirement.REQUIRE_AUTHENTICATED, "layout": default.layout,
        "denied_action": default.denied_action})
    bind(authz, 10, stage)
    FlowStageBinding.objects.filter(target=authz).exclude(order=10).exclude(stage__name="sso-impossible-travel-deny").delete()

    lockout = ReputationPolicy.objects.get(name="homelab-brute-force-lockout")
    PolicyBinding.objects.update_or_create(policy=lockout, target=authn, defaults={"negate": True, "enabled": True, "order": 10})
    # not on authz: the user is known there, so the score sums the username over all IPs and each code re-check costs a point with no login to give it back (README "Lockout note", 2026-12-16)
    PolicyBinding.objects.filter(policy=lockout, target=authz).delete()

    proxy, oidc = providers()
    proxy.authentication_flow, proxy.authorization_flow, proxy.access_token_validity = authn, authz, TTL
    proxy.save()
    oidc.authentication_flow, oidc.authorization_flow, oidc.refresh_token_validity = authn, authz, TTL
    oidc.save()
    print("APPLIED")

elif MODE == "rollback":
    st = json.loads(os.environ["BACKUP"])
    proxy, oidc = providers()
    for p, s in ((proxy, st["proxy"]), (oidc, st["oidc"])):
        p.authentication_flow = Flow.objects.get(slug=s["authentication_flow"]) if s["authentication_flow"] else None
        p.authorization_flow = Flow.objects.get(slug=s["authorization_flow"])
        for k in ("access_token_validity", "refresh_token_validity"):
            if k in s:
                setattr(p, k, s[k])
        p.save()
    Flow.objects.filter(slug__in=[AUTHN, AUTHZ]).delete()
    AuthenticatorValidateStage.objects.filter(name=MFA).delete()
    UserLoginStage.objects.filter(name=LOGIN).delete()
    print("ROLLED_BACK")

proxy, oidc = providers()
for p in (proxy, oidc):
    print("STATUS %s authn=%s authz=%s access=%s refresh=%s" % (
        p.name, p.authentication_flow and p.authentication_flow.slug, p.authorization_flow.slug,
        p.access_token_validity, getattr(p, "refresh_token_validity", "-")))
for f in Flow.objects.filter(slug__in=[AUTHN, AUTHZ]):
    print("STATUS flow %s stages=%s policies=%s" % (f.slug, [(b.order, b.stage.name) for b in FlowStageBinding.objects.filter(target=f).order_by("order")],
                                                   [(str(b.policy), b.negate) for b in PolicyBinding.objects.filter(target=f)]))
s = AuthenticatorValidateStage.objects.filter(name=MFA).first()
if s:
    print("STATUS stage %s classes=%s action=%s threshold=%s enrol=%s" % (s.name, s.device_classes, s.not_configured_action, s.last_auth_threshold,
                                                                        [c.name for c in s.configuration_stages.all()]))
for u in User.objects.filter(groups__name="ai-users").order_by("username"):
    print("STATUS user %s active=%s totp=%d webauthn=%d" % (u.username, u.is_active, TOTPDevice.objects.filter(user=u, confirmed=True).count(),
                                                          WebAuthnDevice.objects.filter(user=u).count()))
