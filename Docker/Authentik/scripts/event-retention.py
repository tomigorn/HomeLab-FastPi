# Event retention 90 days (review 2026-12-14 #9): tenant setting for new events, and existing events shortened to created + 90 days (Authentik stores each event's expiry at creation).
# docker compose exec -T -e MODE=status|apply|rollback server ak shell < scripts/event-retention.py
import os
from datetime import timedelta

from django.db.models import ExpressionWrapper, F, DateTimeField
from django.utils.timezone import now

from authentik.events.models import Event
from authentik.tenants.models import Tenant

DAYS = {"apply": 90, "rollback": 365}
mode = os.environ.get("MODE", "status")
t = Tenant.objects.get(schema_name="public")

if mode in DAYS:
    days = DAYS[mode]
    t.event_retention = f"days={days}"
    t.save(update_fields=["event_retention"])
    if mode == "apply":
        n = Event.objects.filter(expires__gt=F("created") + timedelta(days=days)).update(
            expires=ExpressionWrapper(F("created") + timedelta(days=days), output_field=DateTimeField())
        )
        print(f"APPLIED {t.event_retention} shortened={n}")
    else:
        print(f"ROLLED_BACK {t.event_retention} (existing events keep their expiry; old ones: DB dump)")

longer = Event.objects.filter(expires__gt=F("created") + timedelta(days=90, minutes=5)).count()
print(
    f"STATUS {t.event_retention} events={Event.objects.count()} "
    f"older_than_90d={Event.objects.filter(created__lt=now() - timedelta(days=90)).count()} expires_beyond_90d={longer}"
)
