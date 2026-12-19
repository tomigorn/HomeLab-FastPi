"""Tests for the customization scripts an Authentik upgrade resets (flow-titles, password-policies, password-vault-hint, unique-email). Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import importlib.util
import subprocess
import unittest
from pathlib import Path

HERE = Path(__file__).parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ft = load("flow-titles")
pp = load("password-policies")
vh = load("password-vault-hint")
ue = load("unique-email")


class DryRunTest(unittest.TestCase):
    def test_every_script_reads_dry_run_from_the_environment(self):
        for mod in (ft, pp, vh, ue):
            with self.subTest(mod=mod.__name__):
                self.assertTrue(mod.dry_run({"DRY_RUN": "1"}))
                self.assertFalse(mod.dry_run({}))
                self.assertFalse(mod.dry_run({"DRY_RUN": "0"}))


class FlowTitlesTest(unittest.TestCase):
    def test_reset_title_is_changed_others_stay(self):
        current = {"default-authentication-flow": "Welcome to authentik!", "default-source-authentication": "Sign in"}
        plan = ft.title_plan(current, {"default-authentication-flow": "Sign in", "default-source-authentication": "Sign in", "gone": "x"})
        self.assertEqual(plan, [("default-authentication-flow", "change", "Welcome to authentik!", "Sign in"),
                                ("default-source-authentication", "same", "Sign in", "Sign in"),
                                ("gone", "missing", None, "x")])


class PasswordPoliciesTest(unittest.TestCase):
    def test_stock_min_8_policy_gets_the_owner_rules(self):
        current = dict(pp.RULES, length_min=8, check_have_i_been_pwned=False)
        self.assertEqual(pp.rule_plan(current, pp.RULES), ({"length_min": 15, "check_have_i_been_pwned": True}, []))

    def test_matching_policy_has_no_changes(self):
        self.assertEqual(pp.rule_plan(dict(pp.RULES), pp.RULES), ({}, []))

    def test_field_a_version_dropped_is_reported_not_written(self):
        current = {k: v for k, v in pp.RULES.items() if k != "hibp_allowed_count"}
        self.assertEqual(pp.rule_plan(current, pp.RULES), ({}, ["hibp_allowed_count"]))


class VaultHintTest(unittest.TestCase):
    def test_stock_password_policy_bound_by_the_upgrade_is_swapped_for_the_hint(self):
        bound = [("default-password-change-password-policy", True)]
        self.assertEqual(vh.stage_plan(bound, vh.NAME), (["default-password-change-password-policy"], True))

    def test_hint_already_bound_and_no_password_policy_is_ok(self):
        self.assertEqual(vh.stage_plan([(vh.NAME, False), ("other", False)], vh.NAME), ([], False))

    def test_expression_plan(self):
        self.assertEqual(vh.expression_plan(None, "x"), "create")
        self.assertEqual(vh.expression_plan("y", "x"), "update")
        self.assertEqual(vh.expression_plan("x", "x"), "ok")


class UniqueEmailTest(unittest.TestCase):
    def test_binding_lost_on_upgrade_is_added(self):
        self.assertEqual(ue.binding_plan(True, ["other"], ue.NAME), "add")

    def test_bound_is_ok(self):
        self.assertEqual(ue.binding_plan(True, [ue.NAME], ue.NAME), "ok")

    def test_missing_stage_is_reported(self):
        self.assertEqual(ue.binding_plan(False, [], ue.NAME), "missing-stage")

    def test_expression_plan(self):
        self.assertEqual(ue.expression_plan(None, ue.EXPRESSION), "create")
        self.assertEqual(ue.expression_plan("old", ue.EXPRESSION), "update")
        self.assertEqual(ue.expression_plan(ue.EXPRESSION, ue.EXPRESSION), "ok")


class UpgradeScriptTest(unittest.TestCase):
    def test_node_is_on_path_under_systemd_for_the_vpn_tiles_check(self):
        env = {"PATH": "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "HOME": "/home/pi"}
        out = subprocess.run(["bash", str(HERE / "upgrade-2026.11.sh"), "--print-path"], capture_output=True, text=True, env=env).stdout
        self.assertIn("/home/pi/.local/share/fnm/aliases/default/bin", out.split(":"))

    def test_migrations_are_checked_with_migration_state_not_a_log_phrase(self):
        text = (HERE / "upgrade-2026.11.sh").read_text()
        self.assertIn("migration-state.py", text)
        self.assertNotIn("migrations completed", text)


if __name__ == "__main__":
    unittest.main()
