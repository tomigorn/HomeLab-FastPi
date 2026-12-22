# Runs inside `ak shell`, called by account-expiry.sh. The end date is the user attribute `expires_on` (YYYY-MM-DD).
import os
from datetime import date, datetime, time
from zoneinfo import ZoneInfo

ATTR = "expires_on"
ZONE = ZoneInfo("Europe/Zurich")
DUE_FROM = time(22, 0)
PROTECTED = {"tomigorn", "akadmin"}


def parse_date(value):
    if not isinstance(value, str):
        raise ValueError(f"not a date: {value!r}")
    return date.fromisoformat(value)


def is_due(value, now):
    return now >= datetime.combine(parse_date(value), DUE_FROM, ZONE)


def is_protected(username, superuser):
    return superuser or username in PROTECTED


def out(*fields):
    print("@" + "\t".join(str(f) for f in fields))


def run(dry_run):
    from authentik.core.models import User

    now = datetime.now(ZONE)
    for user in User.objects.filter(attributes__has_key=ATTR, is_active=True):
        value = user.attributes[ATTR]
        try:
            if not is_due(value, now):
                continue
            if is_protected(user.username, user.is_superuser):
                out("error", user.username, "protected account has an end date")
                continue
            if not dry_run:
                user.is_active = False
                user.save()
            out("would-disable" if dry_run else "disabled", user.username, value)
        except Exception as exc:
            out("error", user.username, exc)


def status():
    from authentik.core.models import User
    from authentik.stages.invitation.models import Invitation

    for user in User.objects.filter(attributes__has_key=ATTR).order_by("username"):
        out("account", user.username, user.attributes[ATTR], "active" if user.is_active else "disabled")
    for invite in Invitation.objects.filter(fixed_data__has_key=f"attributes.{ATTR}").order_by("name"):
        out("invite", invite.name, invite.fixed_data[f"attributes.{ATTR}"], "unused")


def set_date(kind, name, value):
    from authentik.core.models import User
    from authentik.stages.invitation.models import Invitation

    if value != "none":
        parse_date(value)
    if kind == "set":
        obj = User.objects.filter(username=name).first()
        data, key = (obj.attributes, ATTR) if obj else (None, None)
        if obj and value != "none" and is_protected(obj.username, obj.is_superuser):
            return out("error", name, "protected account, no end date allowed")
    else:
        obj = Invitation.objects.filter(name=name).first()
        data, key = (obj.fixed_data, f"attributes.{ATTR}") if obj else (None, None)
    if not obj:
        return out("error", name, "not found")
    if value == "none":
        data.pop(key, None)
    else:
        data[key] = value
    obj.save()
    out("set", name, value)


def main():
    action = os.environ["EXPIRY_ACTION"]
    if action == "run":
        run(os.environ.get("EXPIRY_DRY_RUN") == "1")
    elif action == "status":
        status()
    else:
        try:
            set_date(action, os.environ["EXPIRY_NAME"], os.environ["EXPIRY_DATE"])
        except ValueError as exc:
            out("error", os.environ["EXPIRY_NAME"], exc)
    out("done")


if "EXPIRY_ACTION" in os.environ:
    main()
