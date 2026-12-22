#!/usr/bin/env python3
"""Strip secrets and personal data out of an `ak export_blueprint` dump.

Runs INSIDE the authentik container (export-config.sh passes it as `python3 -c`; the export arrives on /dev/stdin).
Reads a raw export, writes a sanitised one to stdout, and reports to stderr.

Why this exists: `ak export_blueprint` emits live OAuth2 client secrets and
invitation objects. An invitation's primary key IS its `itoken` -- see
InvitationStageView.get_invite(), which does Invitation.objects.filter(pk=token)
-- so exporting one publishes a working invite URL. Both were committed to a
PUBLIC repo before this existed (secrets since 2026-08-16); do not remove this
step without replacing it.

Accounts of people are dropped too, with their 2FA devices and every group's member list; service accounts stay.
"""
import re
import sys

import yaml

# Entire entries dropped.
#   invitation - the pk IS the redeemable ?itoken= value.
#   token      - FlowTokens (password reset, email verification) are transient
#                credentials, not configuration. authentik's exporter omits the
#                secret `key`, but the `identifier` embeds the user's uid hash,
#                which is a stable per-person identifier in a public repo. They
#                also expire within the hour, so exporting them is pure noise.
DROP_MODELS = {
    "authentik_stages_invitation.invitation",
    "authentik_core.token",
}

# Value replaced when the key matches and the value looks like real material.
SECRET_KEYS = re.compile(
    r"(client_secret|_secret$|^secret$|key_data|private_key|password|"
    r"^key$|api_key|smtp_pass)",
    re.IGNORECASE,
)
# Keys that merely *contain* a secret-ish word but hold config, not secrets.
SAFE_KEYS = {
    "token_expiry", "token_length", "token_count", "password_stage",
    "password_field", "passwordless_flow", "secret_key_field",
}
EMAIL_RE = re.compile(r"^[^@\s]+@[^@\s]+\.[^@\s]+$")
PLACEHOLDER = "<redacted-by-sanitize-export>"

USER_MODEL = "authentik_core.user"
BINDING_MODEL = "authentik_policies.policybinding"
SERVICE_TYPES = {"service_account", "internal_service_account"}
DEVICE_RE = re.compile(r"^authentik_stages_authenticator_\w+\.\w*device$")


class Tag:
    """A blueprint tag such as `!KeyOf some-id` (exports since 2026.11), kept as it is."""

    def __init__(self, tag, node):
        self.tag, self.node = tag, node

    @property
    def value(self):
        return self.node.value if isinstance(self.node, yaml.ScalarNode) else None


class Loader(yaml.SafeLoader):
    pass


class Dumper(yaml.SafeDumper):
    pass


Loader.add_multi_constructor("!", lambda loader, suffix, node: Tag("!" + suffix, node))
Dumper.add_representer(Tag, lambda dumper, tag: tag.node)


def person_refs(entries):
    """Everything another entry can use to point at a person: pk, username, entry id."""
    refs = set()
    for e in entries:
        if e.get("model") == USER_MODEL and (e.get("attrs") or {}).get("type") not in SERVICE_TYPES:
            ids, attrs = e.get("identifiers") or {}, e.get("attrs") or {}
            refs |= {ids.get("pk"), ids.get("username"), attrs.get("username"), e.get("id")}
    return refs - {None}


def is_person(value, people):
    return (value.value if isinstance(value, Tag) else value) in people


def without_people(entry, people):
    """The entry without any person in it, or None when it is a person's account, 2FA device or other property."""
    model, attrs, ids = entry.get("model", ""), entry.get("attrs") or {}, entry.get("identifiers") or {}
    if DEVICE_RE.match(model):
        return None
    if model == USER_MODEL:
        return None if attrs.get("type") not in SERVICE_TYPES else entry
    if "users" in attrs:
        attrs["users"] = []
    owned = [d for d in (attrs, ids) if is_person(d.get("user"), people)]
    if owned and model != BINDING_MODEL:
        return None
    for d in owned:
        d["user"] = PLACEHOLDER
    return entry


counts = {"entries_dropped": 0, "secrets_redacted": 0, "emails_redacted": 0}


def scrub(node):
    if isinstance(node, dict):
        out = {}
        for k, v in node.items():
            if k in SAFE_KEYS:
                out[k] = scrub(v)
            elif SECRET_KEYS.search(str(k)) and isinstance(v, str) and len(v) >= 8:
                out[k] = PLACEHOLDER
                counts["secrets_redacted"] += 1
            elif isinstance(v, str) and EMAIL_RE.match(v) and not v.endswith("@authentik.local"):
                out[k] = PLACEHOLDER
                counts["emails_redacted"] += 1
            else:
                out[k] = scrub(v)
        return out
    if isinstance(node, list):
        return [scrub(x) for x in node]
    return node


def main(path):
    with open(path) as fh:
        doc = yaml.load(fh, Loader)

    kept = []
    entries = doc.get("entries", [])
    people = person_refs(entries)
    for entry in entries:
        if entry.get("model") in DROP_MODELS or without_people(entry, people) is None:
            counts["entries_dropped"] += 1
            continue
        kept.append(scrub(entry))
    doc["entries"] = kept

    yaml.dump(doc, sys.stdout, Dumper=Dumper, default_flow_style=False, sort_keys=False, width=100)
    print(
        "sanitised: {entries_dropped} entries dropped, "
        "{secrets_redacted} secrets redacted, {emails_redacted} emails redacted".format(**counts),
        file=sys.stderr,
    )


if __name__ == "__main__":
    main(sys.argv[1])
