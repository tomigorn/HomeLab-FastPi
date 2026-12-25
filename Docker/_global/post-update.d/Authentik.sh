# Authentik customizations (Docker/CUSTOMIZATIONS.md "Authentik"): one read-only ak shell pass, then file and host checks.
AKD=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../Authentik" && pwd)
if want server worker; then
  AKSPEC=$(python3 - "$AKD/scripts/dashboard-look.py" <<'PY'
import ast, hashlib, json, sys
ns = {}
for n in ast.parse(open(sys.argv[1]).read()).body:
    if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", None) in {"BEEFY", "TOWER", "AI_SERVER", "APPS", "PAUSED", "HIDDEN", "CUSTOM_CSS"}:
        ns[n.targets[0].id] = eval(compile(ast.Expression(n.value), "x", "eval"), {"__builtins__": {}}, ns)
print(repr(json.dumps({"css": hashlib.md5(ns["CUSTOM_CSS"].encode()).hexdigest(), "apps": {k: v[:2] for k, v in ns["APPS"].items() if k not in ns["PAUSED"]}, "hidden": ns["HIDDEN"]})))
PY
)
  AK=$({ echo "SPEC = $AKSPEC"; cat <<'PY'; } | docker exec -i authentik-server ak shell 2>/dev/null | sed -n 's/^@//p'
import hashlib, json
from authentik.brands.models import Brand
from authentik.core.models import Application, Group, User
from authentik.events.models import NotificationRule
from authentik.flows.models import Flow, FlowStageBinding
from authentik.outposts.models import Outpost
from authentik.policies.models import PolicyBinding
from authentik.providers.oauth2.models import OAuth2Provider, ScopeMapping
from authentik.providers.proxy.models import ProxyProvider
from authentik.rbac.models import Role
from authentik.stages.user_login.models import UserLoginStage
from authentik.stages.user_write.models import UserWriteStage
try:
    from authentik.admin.models import SystemSettings
    tn = SystemSettings.objects.get()
except ImportError:  # before 2026.11 the settings lived on the tenant
    from authentik.tenants.models import Tenant
    tn = Tenant.objects.get(schema_name="public")
want = json.loads(SPEC)
def out(k, v): print(f"@{k}={v}")
b = Brand.objects.get(default=True)
out("brand", f"{b.branding_title}|logo={'holy-grail' in str(b.branding_logo)}|favicon={'holy-grail' in str(b.branding_favicon)}")
out("css", "match" if hashlib.md5((b.branding_custom_css or "").encode()).hexdigest() == want["css"] else "differs")
bad = [s for s, (g, d) in want["apps"].items() if not Application.objects.filter(slug=s, group=g, meta_description=d, meta_publisher="", meta_hide=False).exclude(meta_icon="").exists()]
out("apps", f"{len(want['apps']) - len(bad)}/{len(want['apps'])} {' '.join(bad)}")
bad = [s for s in want["hidden"] if not Application.objects.filter(slug=s, meta_hide=True).exists()]
out("hidden", f"{len(want['hidden']) - len(bad)}/{len(want['hidden'])} {' '.join(bad)}")
t = Flow.objects.filter(slug__in=["default-authentication-flow", "default-source-authentication", "default-source-enrollment", "initial-setup"])
out("flows", f"{t.count()} flows, authentik in title: {sum('authentik' in (f.title or '').lower() for f in t)}")
out("footer", any("holy-grail.ch" in (l.get("href") or "") for l in (tn.footer_links or [])))
from datetime import timedelta as _td
from django.db.models import F as _F
from authentik.events.models import Event as _Ev
out("event-retention", f"{tn.event_retention} beyond={_Ev.objects.filter(expires__gt=_F('created') + _td(days=90, minutes=5)).count()}")
from authentik.policies.password.models import PasswordPolicy
out("pw-min", " ".join(sorted({str(x.length_min) for x in PasswordPolicy.objects.all()})))
from authentik.core.models import User as _U
from authentik.stages.prompt.models import PromptStage as _PS
from authentik.policies.expression.models import ExpressionPolicy as _EP
from authentik.policies.types import PolicyRequest as _PR
_pw = [s for s in _PS.objects.all() if s.fields.filter(type="password").exists()]
from authentik.policies.password.models import PasswordPolicy as _PP
_ok = sum(s.validation_policies.filter(name="password-check-vault-hint").exists() and not any(isinstance(x, _PP) for x in s.validation_policies.all()) for s in _pw)
_hint = _EP.objects.filter(name="password-check-vault-hint").first()
_tip = "no policy"
if _hint:
    _r = _PR(_U.objects.get(username="tomigorn-admin")); _r.context["prompt_data"] = {"password": "short"}
    _res = _hint.passes(_r)
    _tip = "tip" if not _res.passing and any("KeePassXC" in str(m) for m in _res.messages) else "no tip"
out("pw-hint", f"{_ok}/{len(_pw)} {_tip}")
from authentik.stages.authenticator_validate.models import AuthenticatorValidateStage as _AV
from authentik.stages.email.models import EmailStage as _ES
_rm = _AV.objects.get(name="default-recovery-mfa")
_ue = _EP.objects.filter(name="unique-email").first()
_ue_res = "no policy"
if _ue:
    _r = _PR(_U.objects.get(username="tomigorn-admin")); _r.context["prompt_data"] = {"email": _U.objects.get(username="tomigorn").email.upper()}
    _a = _ue.passes(_r)
    _r2 = _PR(_U.objects.get(username="tomigorn-admin")); _r2.context["prompt_data"] = {"email": "nobody@example.com"}
    _ue_res = ("blocks" if not _a.passing else "lets through") + " " + ("free ok" if _ue.passes(_r2).passing else "free blocked")
_ue_on = sum(_PS.objects.get(name=n).validation_policies.filter(name="unique-email").exists() for n in ["invitation-enrollment-prompt-credentials-enrollment", "default-user-settings"])
if _ue:
    from django.core.cache import cache as _cache
    _adm = _U.objects.get(username="tomigorn-admin")
    _cache.delete(f"unique-email:u{_adm.pk}")
    _seq = []
    for _ in range(11):
        _r3 = _PR(_adm); _r3.context["prompt_data"] = {"email": "nobody@example.com"}
        _seq.append(_ue.passes(_r3).passing)
    _cache.delete(f"unique-email:u{_adm.pk}")
    _ue_res += " throttle " + ("ok" if all(_seq[:10]) and not _seq[10] else "missing")
out("unique-email", f"{_ue_on}/2 {_ue_res}")
out("flow-hardening", f"{_rm.not_configured_action} {','.join(sorted(_rm.device_classes))} {' '.join(sorted({s.token_expiry for s in _ES.objects.all()}))} reactivate={_ES.objects.get(name='default-recovery-email').activate_user_on_success}")
from authentik.stages.identification.models import IdentificationStage as _IS
_idst = _IS.objects.get(name="default-authentication-identification")
out("login-one-page", _idst.password_stage.name if _idst.password_stage else "none")
out("akadmin", _U.objects.filter(username="akadmin", is_active=True).count())
out("footer-help", any((l.get("href") or "") == "https://wiki.holy-grail.ch/getting-started/" for l in (tn.footer_links or [])))
out("avatars", tn.avatars)
G = ["authentik Admins", "homelab-admins", "streaming-users", "streaming-requesters", "streaming-admins", "cloud-users", "cloud-admins"]
out("groups", f"{Group.objects.filter(name__in=G).count()}/{len(G)}")
BIND = {"homelab-admins": ["traefik-dashboard", "grafana", "portainer", "adguard", "wg-easy", "home-assistant", "claude-mockups", "vpn-status-beefy", "vpn-status-mouse", "cup", "dt", "dt-login"],
        "streaming-admins": ["qbittorrent-audiobooks", "sabnzbd-audiobooks", "prowlarr-audiobooks", "radarr", "sonarr", "prowlarr", "sabnzbd", "qbittorrent", "bazarr", "report"],
        "streaming-requesters": ["books", "books-login", "requests", "requests-login"],
        "streaming-users": ["tracker", "tracker-login", "jellyfin", "report"]}
for g, slugs in BIND.items():
    miss = [s for s in slugs if not PolicyBinding.objects.filter(target__in=Application.objects.filter(slug=s).values("pk"), group__name=g, enabled=True).exists()]
    out("bind-" + g, f"{len(slugs) - len(miss)}/{len(slugs)} {' '.join(miss)}")
def mapped(prov, name): return OAuth2Provider.objects.filter(name=prov, property_mappings__name=name).exists()
m = ScopeMapping.objects.filter(name="AudioBookRequest groups").first()
out("abr-groups", f"attached={mapped('books-login', 'AudioBookRequest groups')} claim={bool(m) and 'abr_groups' in m.expression and 'streaming-admins' in m.expression}")
out("wg-email", f"attached={mapped('wg-easy', 'wg-easy email (verified)')}")
a = Application.objects.filter(slug="audiobookshelf").first()
out("abs", f"profile={ScopeMapping.objects.filter(name='Audiobookshelf Profile').exists()} bound={bool(a) and PolicyBinding.objects.filter(target=a.pk, enabled=True).exists()}")
s = UserLoginStage.objects.get(name="default-authentication-login")
out("session", f"{s.session_duration} {s.remember_me_offset}")
rest = ProxyProvider.objects.exclude(name__in=["music-proxy", "ai-proxy"])
short = sorted(p.name for p in rest.exclude(access_token_validity="hours=24"))
music = ProxyProvider.objects.filter(name="music-proxy").values_list("access_token_validity", flat=True).first()
ai = ProxyProvider.objects.filter(name="ai-proxy").values_list("access_token_validity", flat=True).first()
out("proxy-ttl", f"{rest.count() - len(short)}/{rest.count()} at 24h music={music} ai={ai} {' '.join(short)}")
w = UserWriteStage.objects.filter(name="invitation-enrollment-user-write-enrollment").first()
out("enroll", w.create_users_group.name if w and w.create_users_group else None)
out("notify", NotificationRule.objects.filter(name="notify-admins-user-created").exists())
f = FlowStageBinding.objects.filter(target__slug="enrollment", stage__name="enrollment-invite-warning").first()
out("invite", f"order={f.order if f else None}")
from authentik.stages.redirect.models import RedirectStage
last = FlowStageBinding.objects.filter(target__slug="enrollment").order_by("-order").first()
rs = RedirectStage.objects.filter(pk=last.stage_id).first() if last else None
out("enroll-redirect", f"{rs.name} {rs.mode} {rs.target_static}" if rs else (last.stage.name if last else None))
op = Outpost.objects.get(name="authentik Embedded Outpost")
miss = [p.name for p in ProxyProvider.objects.exclude(pk__in=op.providers.values("pk"))]
out("outpost", f"missing={len(miss)} {' '.join(miss)}")
out("music-basic", ",".join(str(p.intercept_header_auth) for p in ProxyProvider.objects.filter(name="music-proxy")) or "none")
u = User.objects.filter(username="avatar-picker").first()
out("avatar-sa", bool(u) and Role.objects.filter(name="avatar-picker", users=u).exists())
out("admin", User.objects.filter(username="tomigorn-admin", is_active=True).exists())
out("canary", ",".join(f"{x.is_active}" for x in User.objects.filter(username="canary-test")) or "none")
_geo = [FlowStageBinding.objects.filter(target__slug=f, stage__name="sso-impossible-travel-deny", policy_engine_mode="all", re_evaluate_policies=True).first() for f in ("default-authentication-flow", "ai-authentication", "ai-authorization")]
_rb = FlowStageBinding.objects.filter(target__slug="ai-authorization", stage__name="ai-reputation-restore").first()
_rp = PolicyBinding.objects.filter(target=_rb).first() if _rb else None
out("ai-reputation-restore", f"order={_rb.order} plan={_rb.evaluate_on_plan} reeval={_rb.re_evaluate_policies} expr={'update_score' in _rp.policy.expressionpolicy.expression and 'return False' in _rp.policy.expressionpolicy.expression}" if _rb and _rp else "missing")
out("sso-geo", f"{sum(1 for x in _geo if x and PolicyBinding.objects.filter(target=x, negate=True).count() == 2)}/3 rule={NotificationRule.objects.filter(name='sso-login-new-country', transports__name='sso-alertmanager').exists()}")
from authentik.blueprints.models import BlueprintInstance as _BI
from authentik.blueprints.v1.tasks import blueprints_find as _bf
_bpf = [f for f in _bf() if f.path.startswith("custom/")]
_bpok = sum(_BI.objects.filter(path=f.path, enabled=True, status="successful", last_applied_hash=f.hash).exists() for f in _bpf)
out("blueprints", f"{_bpok}/{len(_bpf)}")
PY
)
  akv() { sed -n "s/^$1=//p" <<<"$AK" | head -1; }
  check authentik.image-pin '/server:2026\.[0-9]+\.[0-9]+$' "$(docker inspect -f '{{.Config.Image}}' authentik-server)"
  check authentik.brand '^Holy Grail\|logo=True\|favicon=True$' "$(akv brand)"
  check authentik.dashboard-css '^match$' "$(akv css)"
  check authentik.dashboard-apps '^([0-9]+)/\1 $' "$(akv apps)"
  check authentik.dashboard-hidden '^([0-9]+)/\1 $' "$(akv hidden)"
  # every blueprints/custom file has an enabled instance applied at its current hash (README "Blueprints")
  _bpn=$(find "$AKD/blueprints/custom" -maxdepth 1 -name '*.yaml' | wc -l)
  check authentik.blueprints "^$_bpn/$_bpn$" "$(akv blueprints)"
  check authentik.flow-titles '^[1-9] flows, authentik in title: 0$' "$(akv flows)"
  check authentik.footer '^True$' "$(akv footer)"
  check authentik.footer-help '^True$' "$(akv footer-help)"
  check authentik.password-min '^15$' "$(akv pw-min)"
  check authentik.password-vault-hint '^([1-9][0-9]*)/\1 tip$' "$(akv pw-hint)"
  check authentik.flow-hardening '^deny static,totp,webauthn minutes=10 reactivate=False$' "$(akv flow-hardening)"
  # owner 2026-11-15: username and password on one page, then 2FA (scripts/login-one-page.py)
  check authentik.login-one-page '^default-authentication-password$' "$(akv login-one-page)"
  check authentik.unique-email '^2/2 blocks free ok throttle ok$' "$(akv unique-email)"
  check authentik.akadmin-off '^0$' "$(akv akadmin)"
  check authentik.avatar-source '^attributes\.avatar,initials$' "$(akv avatars)"
  check authentik.groups '^7/7$' "$(akv groups)"
  check authentik.bind-homelab-admins '^([0-9]+)/\1 $' "$(akv bind-homelab-admins)"
  check authentik.bind-streaming-admins '^([0-9]+)/\1 $' "$(akv bind-streaming-admins)"
  check authentik.bind-streaming-requesters '^([0-9]+)/\1 $' "$(akv bind-streaming-requesters)"
  check authentik.bind-streaming-users '^([0-9]+)/\1 $' "$(akv bind-streaming-users)"
  check authentik.abr-groups '^attached=True claim=True$' "$(akv abr-groups)"
  check authentik.wg-easy-email '^attached=True$' "$(akv wg-email)"
  check authentik.abs-oidc '^profile=True bound=True$' "$(akv abs)"
  check authentik.event-retention '^days=90 beyond=0$' "$(akv event-retention)"
  check authentik.session-ttl '^days=1 days=29$' "$(akv session)"
  check authentik.proxy-ttl '^([0-9]+)/\1 at 24h music=hours=1 ai=days=14 $' "$(akv proxy-ttl)"
  check authentik.enroll-group '^streaming-users$' "$(akv enroll)"
  check authentik.notify-new-user '^True$' "$(akv notify)"
  check authentik.invite-warning '^order=1$' "$(akv invite)"
  check authentik.enroll-redirect '^enrollment-redirect-avatars static https://avatars\.holy-grail\.ch/$' "$(akv enroll-redirect)"
  check authentik.outpost-providers '^missing=0 $' "$(akv outpost)"
  check authentik.music-no-basic-auth '^False$' "$(akv music-basic)"
  check authentik.avatar-picker-sa '^True$' "$(akv avatar-sa)"
  check authentik.admin-account '^True$' "$(akv admin)"
  check authentik.canary-off '^False$' "$(akv canary)"
  check authentik.ai-reputation-restore '^order=20 plan=False reeval=True expr=True$' "$(akv ai-reputation-restore)"
  check authentik.sso-geo '^3/3 rule=True$' "$(akv sso-geo)"
  check authentik.alert-ingest '^200$' "$(docker exec authentik-worker python3 -c "import urllib.request; print(urllib.request.urlopen('http://alertmanager:9093/-/ready', timeout=5).status)" 2>&1 | tail -1)"
  check authentik.trusted-proxy '^127\.0\.0\.0/8,::1/128,10\.24\.15\.3/32$' "$(docker exec authentik-server printenv AUTHENTIK_LISTEN__TRUSTED_PROXY_CIDRS)"
  check authentik.email-templates '^ok$' "$(docker exec authentik-server sh -c 'test -s /templates/email/base.html && test -s /templates/email/new_account.html && test -s /templates/email/password_reset.html && grep -q wiki.holy-grail.ch/getting-started/ /templates/email/account_confirmation.html' && echo ok)"
  check authentik.brand-mounts '^ok ok$' "$(for c in authentik-server authentik-worker; do docker exec $c sh -c 'test -s /web/icons/icon_left_brand.png && test -n "$(ls /home/pi/Projects/HolyGrail-Branding/icons)"' && echo ok; done | xargs)"
  check authentik.app-icons '^[1-9][0-9]+$' "$(ls "$AKD/data/media/public/apps" 2>/dev/null | grep -c '\.svg$')"
  check authentik.login-page '^200$' "$(curl -s -m 10 -o /dev/null -w '%{http_code}' https://sso.holy-grail.ch/if/flow/default-authentication-flow/)"
  check authentik.vpn-tiles '^[1-9]' "$(curl -s -m 10 https://sso.holy-grail.ch/if/user/ | grep -c hg-vpn-badge)"
  check authentik.vpn-tiles-hosts '^OK$' "$(python3 "$AKD/scripts/test_vpn_tiles.py" Hosts 2>&1 | tail -1)"
fi
check authentik.app-cache-timer '^active$' "$(systemctl is-active authentik-app-cache.timer)"
check authentik.account-expiry-timer '^active$' "$(systemctl is-active authentik-account-expiry.timer)"
if want server; then
  check authentik.account-expiry '^0$' "$("$AKD/scripts/account-expiry.sh" status >/dev/null 2>&1; echo $?)"
fi
