#!/usr/bin/env bash
# Prove the lockout actually engages: drive 5 failed-login reputation hits for a
# TEST IP (203.0.113.66, a reserved documentation range — never a real client),
# confirm that IP is then DENIED on every flow the policy is bound to (the normal login and the AI chat's ai-authentication; not ai-authorization since 2026-12-16) while a different IP still PASSES,
# then delete the test reputation rows. No real account is touched.
set -euo pipefail
cd /home/pi/Projects/Docker/Authentik
sudo docker compose exec -T server ak shell <<'PY' 2>/dev/null
from django.test import RequestFactory
from django.contrib.auth.models import AnonymousUser
from authentik.policies.engine import PolicyEngine
from authentik.policies.reputation.signals import update_score
from authentik.policies.reputation.models import Reputation

TEST_IP = "203.0.113.66"
TEST_USER = "lockout-engage-test"
rf = RequestFactory()
from authentik.policies.models import PolicyBinding
flows = [b.target.flow for b in PolicyBinding.objects.filter(policy__reputationpolicy__name="homelab-brute-force-lockout").select_related("target__flow")]

bad = rf.get("/"); bad.META["REMOTE_ADDR"] = TEST_IP
for _ in range(5):
    update_score(bad, TEST_USER, -1)

for flow in sorted(flows, key=lambda f: f.slug):
    e = PolicyEngine(flow, AnonymousUser(), bad); e.use_cache = False; e.build()
    good = rf.get("/"); good.META["REMOTE_ADDR"] = "203.0.113.9"
    e2 = PolicyEngine(flow, AnonymousUser(), good); e2.use_cache = False; e2.build()
    print("%s BAD_IP_PASSING=%s (expect False) GOOD_IP_PASSING=%s (expect True)" % (flow.slug, e.passing, e2.passing))

n, _ = Reputation.objects.filter(identifier=TEST_USER, ip=TEST_IP).delete()
print("CLEANUP deleted=%s reputation row(s)" % n)
PY
