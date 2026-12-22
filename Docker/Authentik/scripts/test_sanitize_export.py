"""Tests for sanitize-export.py: no people in the public config export. Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

AK = Path(__file__).resolve().parent.parent


def entry(model, pk, **attrs):
    return {"model": model, "identifiers": {"pk": pk}, "attrs": attrs, "state": "present"}


def sanitise(*entries):
    with tempfile.NamedTemporaryFile("w", suffix=".yaml") as raw:
        yaml.safe_dump({"version": 1, "entries": list(entries)}, raw)
        raw.flush()
        out = subprocess.run([sys.executable, str(AK / "sanitize-export.py"), raw.name], capture_output=True, text=True, check=True).stdout
    return out, yaml.safe_load(out)["entries"]


class PeopleTest(unittest.TestCase):
    def test_accounts_of_people_are_dropped(self):
        for kind in ("internal", "external"):
            text, kept = sanitise(entry("authentik_core.user", 90, username="jdoe", name="Jane Doe", type=kind, email="jane@example.com"))
            self.assertEqual(kept, [])
            self.assertNotIn("jdoe", text)

    def test_an_account_without_a_type_is_dropped(self):
        self.assertEqual(sanitise(entry("authentik_core.user", 90, username="jdoe"))[1], [])

    def test_service_accounts_and_groups_stay(self):
        _, kept = sanitise(
            entry("authentik_core.user", 22, username="svc", type="internal_service_account"),
            entry("authentik_core.user", 23, username="svc2", type="service_account"),
            entry("authentik_core.group", "g1", name="some-users"),
        )
        self.assertEqual(len(kept), 3)

    def test_entries_that_belong_to_a_person_are_dropped(self):
        _, kept = sanitise(
            entry("authentik_core.user", 90, username="jdoe", type="internal"),
            entry("authentik_stages_authenticator_totp.totpdevice", 1, user=90, name="phone"),
            entry("authentik_policies.policybinding", 2, user=None, order=0),
        )
        self.assertEqual([e["identifiers"]["pk"] for e in kept], [2])

    def test_an_app_binding_to_a_person_stays_without_the_person(self):
        _, kept = sanitise(
            entry("authentik_core.user", 90, username="jdoe", type="internal"),
            entry("authentik_policies.policybinding", 2, user=90, order=0),
        )
        self.assertEqual(kept[0]["attrs"]["user"], "<redacted-by-sanitize-export>")

    def test_new_format_devices_member_lists_and_references(self):
        raw = """
version: 1
entries:
- {model: authentik_core.user, id: user-jdoe, identifiers: {username: jdoe}, attrs: {name: Jane Doe, type: internal, groups: [!KeyOf group-a]}}
- {model: authentik_stages_authenticator_totp.totpdevice, identifiers: {pk: 1}, attrs: {name: Janes phone}}
- {model: authentik_core.group, id: group-a, identifiers: {name: some-users}, attrs: {users: [90, 91]}}
- {model: authentik_policies.policybinding, identifiers: {target: !KeyOf app-x, user: !KeyOf user-jdoe}, attrs: {}}
- {model: authentik_core.application, id: app-x, identifiers: {slug: x}, attrs: {provider: !KeyOf provider-x}}
"""
        with tempfile.NamedTemporaryFile("w", suffix=".yaml") as f:
            f.write(raw)
            f.flush()
            out = subprocess.run([sys.executable, str(AK / "sanitize-export.py"), f.name], capture_output=True, text=True, check=True).stdout
        for private in ("jdoe", "Jane", "90", "totpdevice"):
            self.assertNotIn(private, out)
        self.assertIn("provider: !KeyOf 'provider-x'" if "'provider-x'" in out else "provider: !KeyOf provider-x", out)
        self.assertIn("some-users", out)


if __name__ == "__main__":
    unittest.main()
