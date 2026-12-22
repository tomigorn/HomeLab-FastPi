"""Tests for the custom blueprints (blueprints/custom, spec docs/specs/authentik-blueprints.md): mount, file shape, the values the fallback scripts apply. Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import importlib.util
import os
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

HERE = Path(__file__).parent
AK = HERE.parent
CUSTOM = AK / "blueprints" / "custom"
SCHEMA = "# yaml-language-server: $schema=https://goauthentik.io/blueprints/schema.json"


class Tag:
    def __init__(self, tag, value):
        self.tag, self.value = tag, value

    def __eq__(self, other):
        return isinstance(other, Tag) and (self.tag, self.value) == (other.tag, other.value)

    def __repr__(self):
        return f"{self.tag} {self.value}"


class Loader(yaml.SafeLoader):
    pass


Loader.add_multi_constructor("!", lambda loader, suffix, node: Tag("!" + suffix, loader.construct_sequence(node, deep=True) if isinstance(node, yaml.SequenceNode) else loader.construct_scalar(node)))


def find(model, name, key="name"):
    return Tag("!Find", [model, [key, name]])


def load_script(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def blueprint(name):
    text = (CUSTOM / name).read_text(encoding="utf-8")
    return text, yaml.load(text, Loader)


def entries(doc):
    """(model, identifiers, attrs) per entry, all state present."""
    out = []
    for e in doc["entries"]:
        assert e.get("state", "present") == "present", e
        out.append((e["model"], e["identifiers"], e.get("attrs", {})))
    return out


class BlueprintShape:
    """Mixin: FILE, NAME; the common rules of every custom blueprint."""

    def test_common_shape(self):
        text, doc = blueprint(self.FILE)
        self.assertEqual(text.splitlines()[0], SCHEMA)
        self.assertEqual(doc["version"], 1)
        self.assertEqual(doc["metadata"]["name"], self.NAME)
        self.assertTrue(doc["metadata"]["labels"]["blueprints.goauthentik.io/description"])
        self.assertNotIn("!Env", text)
        self.assertNotIn("!File", text)
        self.assertNotIn("context", doc)


class MountTest(unittest.TestCase):
    def test_custom_dir_is_mounted_read_only_on_server_and_worker(self):
        compose = yaml.safe_load((AK / "docker-compose.yaml").read_text())
        for svc in ("server", "worker"):
            with self.subTest(svc=svc):
                self.assertIn("./blueprints/custom:/blueprints/custom:ro", compose["services"][svc]["volumes"])

    def test_only_custom_is_mounted(self):
        compose = yaml.safe_load((AK / "docker-compose.yaml").read_text())
        for svc in ("server", "worker"):
            mounts = [v for v in compose["services"][svc]["volumes"] if ":/blueprints" in v]
            self.assertEqual(mounts, ["./blueprints/custom:/blueprints/custom:ro"])

    def test_files_are_numbered_yaml(self):
        for p in CUSTOM.iterdir():
            with self.subTest(p=p.name):
                self.assertRegex(p.name, r"^[0-9]{2}-[a-z0-9-]+\.yaml$")


class FlowTitlesTest(BlueprintShape, unittest.TestCase):
    FILE, NAME = "10-flow-titles.yaml", "holy-grail-flow-titles"

    def test_titles_are_the_ones_flow_titles_py_applies(self):
        want = load_script("flow-titles").TITLES
        got = {i["slug"]: a for m, i, a in entries(blueprint(self.FILE)[1]) if m == "authentik_flows.flow"}
        self.assertEqual(got, {slug: {"title": t} for slug, t in want.items()})
        self.assertEqual(len(entries(blueprint(self.FILE)[1])), len(want))


class PasswordPoliciesTest(BlueprintShape, unittest.TestCase):
    FILE, NAME = "20-password-policies.yaml", "holy-grail-password-policies"

    def test_both_policies_get_the_rules_password_policies_py_applies(self):
        rules = load_script("password-policies").RULES
        got = {(m, i["name"]): a for m, i, a in entries(blueprint(self.FILE)[1])}
        self.assertEqual(got, {("authentik_policies_password.passwordpolicy", n): rules for n in ("enrollment-password-policy", "default-password-change-password-policy")})


class PromptValidationTest(BlueprintShape, unittest.TestCase):
    """The file owns both expression policies; the scripts keep the same text (no trailing newline, as the importer stores it) as fallback."""
    FILE, NAME = "30-prompt-validation.yaml", "holy-grail-prompt-validation"
    EP = "authentik_policies_expression.expressionpolicy"

    def test_expression_policies_carry_the_script_text_without_trailing_newline(self):
        got = {i["name"]: a for m, i, a in entries(blueprint(self.FILE)[1]) if m == self.EP}
        for script in ("password-vault-hint", "unique-email"):
            mod = load_script(script)
            self.assertFalse(mod.EXPRESSION.endswith("\n"), script)
            self.assertEqual(got[mod.NAME], {"expression": mod.EXPRESSION}, script)

    def test_policies_come_before_the_stage_lists(self):
        models = [m for m, i, a in entries(blueprint(self.FILE)[1])]
        self.assertEqual(models, [self.EP] * 2 + ["authentik_stages_prompt.promptstage"] * 5)

    def test_every_prompt_stage_list_is_complete(self):
        hint, unique = find(self.EP, "password-check-vault-hint"), find(self.EP, "unique-email")
        got = {i["name"]: a for m, i, a in entries(blueprint(self.FILE)[1]) if m == "authentik_stages_prompt.promptstage"}
        want = {
            "stage-default-oobe-password": [hint],
            "Change your password": [hint],
            "default-password-change-prompt": [hint],
            "invitation-enrollment-prompt-credentials-enrollment": [hint, unique],
            "default-user-settings": [find(self.EP, "default-user-settings-authorization"), unique],
        }
        self.assertEqual(got, {k: {"validation_policies": v} for k, v in want.items()})
        self.assertEqual(len(got), len(want))

    def test_policy_names_match_the_scripts(self):
        self.assertEqual(load_script("password-vault-hint").NAME, "password-check-vault-hint")
        self.assertEqual(load_script("unique-email").NAME, "unique-email")


class FlowHardeningTest(BlueprintShape, unittest.TestCase):
    FILE, NAME = "50-flow-hardening.yaml", "holy-grail-flow-hardening"

    def test_recovery_mfa_and_email_links(self):
        got = {(m, i["name"]): a for m, i, a in entries(blueprint(self.FILE)[1])}
        email = "authentik_stages_email.emailstage"
        self.assertEqual(got, {
            ("authentik_stages_authenticator_validate.authenticatorvalidatestage", "default-recovery-mfa"): {"not_configured_action": "deny", "device_classes": ["static", "totp", "webauthn"]},
            (email, "enrollment-email-verify"): {"token_expiry": "minutes=10"},
            (email, "default-recovery-email"): {"token_expiry": "minutes=10", "activate_user_on_success": False},
        })


class LoginOnePageTest(BlueprintShape, unittest.TestCase):
    FILE, NAME = "60-login-one-page.yaml", "holy-grail-login-one-page"

    def test_identification_stage_shows_the_password_field(self):
        got = {(m, i["name"]): a for m, i, a in entries(blueprint(self.FILE)[1])}
        self.assertEqual(got, {("authentik_stages_identification.identificationstage", "default-authentication-identification"):
                               {"password_stage": find("authentik_stages_password.passwordstage", "default-authentication-password"),
                                "user_fields": ["email", "username"]}})


class SessionTtlTest(BlueprintShape, unittest.TestCase):
    FILE, NAME = "70-session-ttl.yaml", "holy-grail-session-ttl"

    def test_login_stage_lifetime_is_the_one_session_ttl_sh_applies(self):
        text = (HERE / "session-ttl.sh").read_text()
        self.assertIn('s.session_duration = "days=1"', text)
        self.assertIn('s.remember_me_offset = "days=29"', text)
        got = {(m, i["name"]): a for m, i, a in entries(blueprint(self.FILE)[1])}
        self.assertEqual(got, {("authentik_stages_user_login.userloginstage", "default-authentication-login"): {"session_duration": "days=1", "remember_me_offset": "days=29"}})


class PostUpdateCheckTest(unittest.TestCase):
    def test_blueprints_check_counts_the_host_files(self):
        text = (AK.parent / "_global" / "post-update.d" / "Authentik.sh").read_text()
        self.assertIn('out("blueprints", f"{_bpok}/{len(_bpf)}")', text)
        self.assertIn('check authentik.blueprints "^$_bpn/$_bpn$" "$(akv blueprints)"', text)


FAKE_DOCKER = """#!/bin/bash
# fake docker: logs apply calls, answers the ak shell probes from env
if [[ $1 == exec ]]; then
  body=$(cat)
  if grep -q SETTLE_PROBE <<<"$body"; then echo "${FAKE_SETTLE:-@settled}"; else echo "@ok 6/6 "; fi
  exit 0
fi
if [[ $1 == compose ]]; then
  echo "${@: -2}" >> "$FAKE_LOG"
  [[ -n ${FAKE_FAIL:-} && ${@: -1} == custom/$FAKE_FAIL ]] && exit 1
  exit 0
fi
exit 3
"""


class ApplyBlueprintsTest(unittest.TestCase):
    """scripts/apply-blueprints.sh, the fixed step after every upgrade (spec Q5)."""

    def run_apply(self, *args, **env):
        with tempfile.TemporaryDirectory() as d:
            fake = Path(d) / "docker"
            fake.write_text(FAKE_DOCKER)
            fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
            log = Path(d) / "log"
            log.touch()
            e = dict(os.environ, PATH=f"{d}:{os.environ['PATH']}", FAKE_LOG=str(log), SETTLE_TRIES="2", SETTLE_SLEEP="0", **env)
            r = subprocess.run(["bash", str(HERE / "apply-blueprints.sh"), *args], capture_output=True, text=True, env=e, timeout=60)
            return r, log.read_text().split("\n")[:-1]

    def files(self):
        return [f"custom/{p.name}" for p in sorted(CUSTOM.glob("*.yaml"))]

    def test_applies_every_custom_file_in_name_order_after_discovery_settled(self):
        r, calls = self.run_apply()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(calls, [f"apply_blueprint {f}" for f in self.files()])
        self.assertIn("@ok 6/6", r.stdout)

    def test_dry_run_passes_dry_run(self):
        r, calls = self.run_apply("--dry-run")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(calls, [f"--dry-run {f}" for f in self.files()])

    def test_stops_at_the_first_failing_file(self):
        second = self.files()[1].split("/")[1]
        r, calls = self.run_apply(FAKE_FAIL=second)
        self.assertEqual(r.returncode, 1)
        self.assertEqual(calls, [f"apply_blueprint {f}" for f in self.files()[:2]])
        self.assertIn(f"FAIL custom/{second}", r.stdout)

    def test_nothing_applied_while_discovery_is_still_running(self):
        r, calls = self.run_apply(FAKE_SETTLE="@pending 2 default/flow-password-change.yaml")
        self.assertEqual(r.returncode, 2)
        self.assertEqual(calls, [])


def live():
    return subprocess.run(["docker", "exec", "authentik-server", "true"], capture_output=True).returncode == 0


@unittest.skipUnless(live(), "authentik-server not running")
class ValidateLiveTest(unittest.TestCase):
    """Done-list 2: every custom file is valid on the running Authentik; a broken file is invalid and writes nothing."""

    def run_validate(self, *files):
        return subprocess.run(["bash", str(HERE / "blueprints-validate.sh"), *map(str, files)], capture_output=True, text=True, timeout=300)

    def test_every_custom_file_is_valid(self):
        files = sorted(CUSTOM.glob("*.yaml"))
        self.assertTrue(files)
        r = self.run_validate(*files)
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertEqual(r.stdout.count("\nvalid ") + r.stdout.startswith("valid "), len(files), r.stdout)

    def test_broken_file_is_invalid_and_writes_nothing(self):
        probe = "bp-validate-probe"
        broken = f"""version: 1
metadata:
  name: probe
entries:
  - model: authentik_flows.flow
    identifiers:
      slug: {probe}
    attrs:
      name: {probe}
      title: {probe}
      designation: authentication
  - model: authentik_flows.nosuchmodel
    identifiers:
      name: x
"""
        with tempfile.NamedTemporaryFile("w", suffix=".yaml") as f:
            f.write(broken)
            f.flush()
            r = self.run_validate(f.name)
        self.assertEqual(r.returncode, 1, r.stdout)
        self.assertTrue(r.stdout.startswith("invalid "), r.stdout)
        q = subprocess.run(["docker", "exec", "-i", "authentik-server", "ak", "shell"], input=f"from authentik.flows.models import Flow\nprint('@', Flow.objects.filter(slug='{probe}').count())\n", capture_output=True, text=True, timeout=120)
        self.assertIn("@ 0", q.stdout)


if __name__ == "__main__":
    unittest.main()
