# AI chat (apps ai + ai-login) gets its own login and a second-factor check, other apps keep theirs (spec docs/specs/ai-mfa-sessions.md).
# Flow ai-authentication: same identification + password stages, second factor by stage ai-mfa-validation, login stage ai-authentication-login (14 days, no "stay signed in").
# Flow ai-authorization: stage ai-mfa-validation again; it is skipped for 14 days after a code in that browser (signed cookie), so a login from another app costs one code on the first AI visit and again every 14 days (owner 2026-12-25; was 7 days, before 12 h).
# Flow ai-authorization order 20: policy ai-reputation-restore gives back the point the code page takes (picking a method = "Empty response", -1) once a code was accepted, never above 0; bound to deny stage ai-reputation-restore and always false, so the stage never runs (README "Lockout note", 2026-12-16).
# Enrolment for users without a device: authenticator app only (kept from the auth.holy-grail.ch time; AI logins are on sso.holy-grail.ch since 2026-12-14).
#   cd Docker/Authentik && docker compose exec -T -e MODE=status server ak shell < scripts/ai-mfa.py
#   MODE=backup prints one "BACKUP {json}" line (provider values before apply); MODE=apply; MODE=rollback needs -e BACKUP='<json>' (wrapper: scripts/ai-mfa.sh).
import json
import os

from authentik.core.models import User
from authentik.flows.models import Flow, FlowDesignation, FlowStageBinding, FlowAuthenticationRequirement
from authentik.policies.expression.models import ExpressionPolicy
from authentik.policies.models import PolicyBinding
from authentik.policies.reputation.models import ReputationPolicy
from authentik.providers.oauth2.models import OAuth2Provider
from authentik.providers.proxy.models import ProxyProvider
from authentik.stages.authenticator_totp.models import AuthenticatorTOTPStage, TOTPDevice
from authentik.stages.authenticator_validate.models import AuthenticatorValidateStage
from authentik.stages.authenticator_webauthn.models import WebAuthnDevice
from authentik.stages.deny.models import DenyStage
from authentik.stages.user_login.models import UserLoginStage

MODE = os.environ.get("MODE", "status")
AUTHN, AUTHZ, MFA, LOGIN = "ai-authentication", "ai-authorization", "ai-mfa-validation", "ai-authentication-login"
RESTORE = "ai-reputation-restore"
RESTORE_EXPR = """# After an accepted code in ai-authorization: +1 for this IP + user while that row is below 0 (scripts/ai-mfa.py). Always false: the deny stage it guards never runs.
from authentik.policies.reputation.models import Reputation
from authentik.policies.reputation.signals import update_score
from authentik.root.middleware import ClientIPMiddleware
args = request.context.get("auth_method_args") or {}
if args.get("mfa_devices") and request.http_request and request.user.username:
    ip = ClientIPMiddleware.get_client_ip(request.http_request)
    if Reputation.objects.filter(ip=ip, identifier=request.user.username, score__lt=0).exists():
        update_score(request.http_request, request.user.username, 1)
return False
"""
TTL = "days=14"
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
    FlowStageBinding.objects.filter(target=authn).exclude(order__in=(10, 20, 30, 100)).exclude(stage__name="sso-impossible-travel-deny").delete()

    authz, _ = Flow.objects.update_or_create(slug=AUTHZ, defaults={
        "name": "AI chat: confirm it's you", "title": "Confirm it's you", "designation": FlowDesignation.AUTHORIZATION,
        "authentication": FlowAuthenticationRequirement.REQUIRE_AUTHENTICATED, "layout": default.layout,
        "denied_action": default.denied_action})
    bind(authz, 10, stage)
    restore_stage, _ = DenyStage.objects.update_or_create(name=RESTORE, defaults={"deny_message": "Permission denied."})
    restore, _ = ExpressionPolicy.objects.update_or_create(name=RESTORE, defaults={"expression": RESTORE_EXPR})
    rb, _ = FlowStageBinding.objects.update_or_create(target=authz, order=20, defaults={
        "stage": restore_stage, "evaluate_on_plan": False, "re_evaluate_policies": True})
    PolicyBinding.objects.filter(target=rb).exclude(policy=restore).delete()
    PolicyBinding.objects.update_or_create(target=rb, policy=restore, defaults={"order": 10, "negate": False, "enabled": True})
    FlowStageBinding.objects.filter(target=authz).exclude(order__in=(10, 20)).exclude(stage__name="sso-impossible-travel-deny").delete()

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
    DenyStage.objects.filter(name=RESTORE).delete()
    ExpressionPolicy.objects.filter(name=RESTORE).delete()
    print("ROLLED_BACK")

proxy, oidc = providers()
for p in (proxy, oidc):
    print("STATUS %s authn=%s authz=%s access=%s refresh=%s" % (
        p.name, p.authentication_flow and p.authentication_flow.slug, p.authorization_flow.slug,
        p.access_token_validity, getattr(p, "refresh_token_validity", "-")))
rb = FlowStageBinding.objects.filter(target__slug=AUTHZ, stage__name=RESTORE).first()
print("STATUS restore %s" % ("order=%s plan=%s reeval=%s policy=%s" % (rb.order, rb.evaluate_on_plan, rb.re_evaluate_policies,
      [p.policy.name for p in PolicyBinding.objects.filter(target=rb)]) if rb else None))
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
