# Worldwide login with an impossible-travel check and a new-country alert (spec docs/specs/sso-direct.md, README "Impossible travel").
# Deny stage sso-impossible-travel-deny after the password (default-authentication-flow, ai-authentication: order 25) and before the AI code (ai-authorization: order 5); it runs only when GeoIP policy sso-impossible-travel fails AND sso-impossible-travel-skip fails (both bound negated, mode all).
# Notification rule sso-login-new-country: a login from a country the user never logged in from before -> one alert to Alertmanager (network alertmanager-ingest) -> Telegram + email.
# Notification rule sso-login-blocked-travel: the deny stage does not log an event, so policy sso-impossible-travel-notify (bound to the deny stage, always passes) writes the event custom_sso_login_blocked_travel when the check would deny -> Alertmanager SsoLoginBlockedTravel.
#   cd Docker/Authentik && docker compose exec -T -e MODE=status server ak shell < scripts/sso-geo-policy.py
#   MODE=status | apply | rollback (wrapper with DB dump, canary check and auto-rollback: scripts/sso-geo-policy.sh)
import os

from authentik.core.models import Group
from authentik.events.models import NotificationRule, NotificationTransport, NotificationWebhookMapping, TransportMode
from authentik.flows.models import Flow, FlowStageBinding
from authentik.policies.expression.models import ExpressionPolicy
from authentik.policies.geoip.models import GeoIPPolicy
from authentik.policies.models import PolicyBinding, PolicyEngineMode
from authentik.stages.deny.models import DenyStage

MODE = os.environ.get("MODE", "status")
GEO, SKIP, DENY = "sso-impossible-travel", "sso-impossible-travel-skip", "sso-impossible-travel-deny"
NEW, MAPPING, TRANSPORT = "sso-login-new-country", "sso-login-new-country-alert", "sso-alertmanager"
BLOCKED, NOTIFY, BLOCKED_ACTION = "sso-login-blocked-travel", "sso-impossible-travel-notify", "custom_sso_login_blocked_travel"
EXEMPT = "sso-travel-exempt"
HISTORY = 5
TOLERANCE_KM = 200
FLOWS = {"default-authentication-flow": 25, "ai-authentication": 25, "ai-authorization": 5}
ALERTMANAGER = "http://alertmanager:9093/api/v2/alerts"

# authentik's own field names; impossible_tolerance_km is not read by 2026.8 (distance_tolerance_km is used for both checks), set anyway.
WANT_GEO = {"check_impossible_travel": True, "check_history_distance": False, "history_login_count": HISTORY,
            "distance_tolerance_km": TOLERANCE_KM, "impossible_tolerance_km": TOLERANCE_KM, "execution_logging": False}

# The GeoIP policy fails when the client IP has no GeoIP entry (LAN, VPN) and when none of the last logins has one: both are not travel. Members of sso-travel-exempt (set by the admin for a trip) are skipped too.
SKIP_EXPR = f"""from authentik.events.models import Event, EventAction
if not request.context.get("geoip"):
    return True
if not request.user or not request.user.pk:
    return True
if ak_is_group_member(request.user, name="{EXEMPT}"):
    return True
recent = Event.objects.filter(action=EventAction.LOGIN, user__pk=request.user.pk).order_by("-created")[:{HISTORY}]
return not any("geo" in e.context for e in recent)
"""

NEW_EXPR = """from authentik.events.models import Event, EventAction
event = request.context.get("event")
if not event or event.action != EventAction.LOGIN:
    return False
country = (event.context.get("geo") or {}).get("country")
pk = (event.user or {}).get("pk")
if not country or pk is None:
    return False
before = Event.objects.filter(action=EventAction.LOGIN, user__pk=pk, created__lt=event.created)
return before.exists() and not before.filter(context__geo__country=country).exists()
"""

# Runs with the deny stage's policies (evaluated even when SKIP lets the login through): writes the event only where the stage will deny, so it repeats every SKIP condition, incl. "no recent login has a location" (false alerts 2026-12-22/23), always passes.
NOTIFY_EXPR = f"""from authentik.events.models import Event, EventAction
from authentik.policies.geoip.models import GeoIPPolicy
try:
    geo = request.context.get("geoip")
    user = request.user
    recent = Event.objects.filter(action=EventAction.LOGIN, user__pk=user.pk).order_by("-created")[:{HISTORY}] if user and user.pk else []
    if geo and user and user.pk and not ak_is_group_member(user, name="{EXEMPT}") and any("geo" in e.context for e in recent):
        policy = GeoIPPolicy.objects.filter(name="{GEO}").first()
        if policy is not None and not policy.passes(request).passing:
            event = Event.new("sso_login_blocked_travel", app="authentik.events", message="Sign-in blocked by the impossible-travel check", geo=geo, asn=request.context.get("asn"))
            event.set_user(user)
            event.save()
except Exception:
    pass
return True
"""

BLOCKED_EXPR = f"""from authentik.events.models import EventAction
event = request.context.get("event")
return bool(event) and event.action == "{BLOCKED_ACTION}"
"""

MAPPING_EXPR = """from datetime import timedelta
from html import escape
from django.utils.timezone import now
event = notification.event
geo = (event.context.get("geo") or {}) if event else {}
who = (event.user or {}).get("username", "?") if event else "?"
country = geo.get("country") or "?"
place = ", ".join(x for x in (geo.get("city"), country) if x)
ip = event.client_ip if event else "?"
blocked = bool(event) and event.action == "custom_sso_login_blocked_travel"
labels = {"alertname": "SsoLoginNewCountry", "severity": "warning", "host": "fastpi", "user": who, "country": country}
if blocked:
    labels["alertname"], labels["severity"] = "SsoLoginBlockedTravel", "high"
if who == "canary-test":
    labels["test"] = "canary"
start = now()
if blocked:
    summary = f"SSO sign-in blocked (impossible travel): {who} in {place}"
    description = f"{who} typed the right password from {country}, too far from the last login to be a real trip; stopped before the code. The password may be stolen: Authentik admin > Directory > Users > {who}: reset password and MFA. A trip you know about: add {who} to group sso-travel-exempt."
else:
    summary = f"SSO login from a new country: {who} in {place}"
    description = f"First sign-in of {who} from {country} (IP {ip}). A trip you know about: nothing to do. Otherwise: Authentik admin > Directory > Users > {who}: deactivate, end sessions, reset password and MFA."
return [{
    "labels": labels,
    "annotations": {
        "summary": escape(summary),
        "description": escape(description),
    },
    "startsAt": start.isoformat(),
    "endsAt": (start + timedelta(hours=1)).isoformat(),
}]
"""

DENY_MESSAGE = ("Sign-in blocked: this sign-in comes from too far away from your last one to be a real trip. "
                "Travelling? Connect to the Holy Grail VPN and sign in again, or ask the admin to let you in.")


def status():
    geo = GeoIPPolicy.objects.filter(name=GEO).first()
    print("STATUS geoip", bool(geo) and {k: getattr(geo, k) for k in WANT_GEO})
    print("STATUS skip", ExpressionPolicy.objects.filter(name=SKIP).exists())
    deny = DenyStage.objects.filter(name=DENY).first()
    print("STATUS deny_stage", bool(deny))
    exempt = Group.objects.filter(name=EXEMPT).first()
    print("STATUS exempt_group", exempt and list(exempt.users.values_list("username", flat=True)))
    for slug, order in FLOWS.items():
        b = FlowStageBinding.objects.filter(target__slug=slug, stage__name=DENY).first()
        pbs = sorted((p.policy.name, p.negate) for p in PolicyBinding.objects.filter(target=b)) if b else []
        print("STATUS binding", slug, b and (b.order, b.evaluate_on_plan, b.re_evaluate_policies, b.policy_engine_mode), pbs)
    rule = NotificationRule.objects.filter(name=NEW).first()
    print("STATUS rule", bool(rule) and (rule.severity, str(rule.destination_group), [t.name for t in rule.transports.all()],
                                         [p.policy.name for p in PolicyBinding.objects.filter(target=rule)]))
    rule2 = NotificationRule.objects.filter(name=BLOCKED).first()
    print("STATUS rule_blocked", bool(rule2) and (rule2.severity, [t.name for t in rule2.transports.all()],
                                                  [p.policy.name for p in PolicyBinding.objects.filter(target=rule2)]))
    t = NotificationTransport.objects.filter(name=TRANSPORT).first()
    print("STATUS transport", bool(t) and (t.mode, t.webhook_url, t.send_once, t.webhook_mapping_body and t.webhook_mapping_body.name))


def apply():
    geo, _ = GeoIPPolicy.objects.update_or_create(name=GEO, defaults=WANT_GEO)
    skip, _ = ExpressionPolicy.objects.update_or_create(name=SKIP, defaults={"expression": SKIP_EXPR, "execution_logging": False})
    notify, _ = ExpressionPolicy.objects.update_or_create(name=NOTIFY, defaults={"expression": NOTIFY_EXPR, "execution_logging": False})
    deny, _ = DenyStage.objects.update_or_create(name=DENY, defaults={"deny_message": DENY_MESSAGE})
    Group.objects.get_or_create(name=EXEMPT)
    for slug, order in FLOWS.items():
        flow = Flow.objects.get(slug=slug)
        taken = FlowStageBinding.objects.filter(target=flow, order=order).exclude(stage=deny)
        if taken.exists():
            raise SystemExit(f"ORDER_TAKEN {slug} {order}")
        fsb, _ = FlowStageBinding.objects.update_or_create(target=flow, stage=deny, defaults={
            "order": order, "evaluate_on_plan": False, "re_evaluate_policies": True, "policy_engine_mode": PolicyEngineMode.MODE_ALL})
        for i, pol in enumerate((geo, skip)):
            PolicyBinding.objects.update_or_create(target=fsb, policy=pol, defaults={"negate": True, "enabled": True, "order": 10 + 10 * i})
        PolicyBinding.objects.update_or_create(target=fsb, policy=notify, defaults={"negate": False, "enabled": True, "order": 30})
        PolicyBinding.objects.filter(target=fsb).exclude(policy__in=(geo, skip, notify)).delete()

    new, _ = ExpressionPolicy.objects.update_or_create(name=NEW, defaults={"expression": NEW_EXPR, "execution_logging": False})
    mapping, _ = NotificationWebhookMapping.objects.update_or_create(name=MAPPING, defaults={"expression": MAPPING_EXPR})
    transport, _ = NotificationTransport.objects.update_or_create(name=TRANSPORT, defaults={
        "mode": TransportMode.WEBHOOK, "webhook_url": ALERTMANAGER, "webhook_mapping_body": mapping, "send_once": True})
    rule, _ = NotificationRule.objects.update_or_create(name=NEW, defaults={
        "severity": "warning", "destination_group": Group.objects.get(name="authentik Admins"), "destination_event_user": False})
    rule.transports.set([transport])
    PolicyBinding.objects.update_or_create(target=rule, policy=new, defaults={"negate": False, "enabled": True, "order": 10})
    blocked, _ = ExpressionPolicy.objects.update_or_create(name=BLOCKED, defaults={"expression": BLOCKED_EXPR, "execution_logging": False})
    rule2, _ = NotificationRule.objects.update_or_create(name=BLOCKED, defaults={
        "severity": "alert", "destination_group": Group.objects.get(name="authentik Admins"), "destination_event_user": False})
    rule2.transports.set([transport])
    PolicyBinding.objects.update_or_create(target=rule2, policy=blocked, defaults={"negate": False, "enabled": True, "order": 10})
    print("APPLIED")


def rollback():
    NotificationRule.objects.filter(name__in=(NEW, BLOCKED)).delete()
    NotificationTransport.objects.filter(name=TRANSPORT).delete()
    NotificationWebhookMapping.objects.filter(name=MAPPING).delete()
    ExpressionPolicy.objects.filter(name__in=(NEW, SKIP, NOTIFY, BLOCKED)).delete()
    DenyStage.objects.filter(name=DENY).delete()
    GeoIPPolicy.objects.filter(name=GEO).delete()
    Group.objects.filter(name=EXEMPT).delete()
    print("ROLLED_BACK")


{"status": status, "apply": apply, "rollback": rollback}[MODE]()
if MODE != "status":
    status()
