"""Tests for migration-state.py (the upgrade's "migrations applied" check). Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("migration_state", Path(__file__).parent / "migration-state.py")
ms = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ms)

BOOT = '{"event": "Starting authentik bootstrap", "level": "info", "logger": "authentik.lib.config"}\n'
APPLIED = BOOT + "Planned operations:\n  No planned migration operations.\n"
PENDING = BOOT + """Planned operations:
authentik_admin.0001_initial
    Create model VersionHistory
authentik_core.0066_user_authentik_core_user_email_idx
    Create index authentik_core_user_email_idx on Upper(F(email)) on model user
"""
DB_DOWN = BOOT + """Traceback (most recent call last):
  File "/manage.py", line 1, in <module>
psycopg.OperationalError: connection failed: Connection refused
"""


class ClassifyTest(unittest.TestCase):
    def test_no_planned_operations_and_rc_0_is_applied(self):
        self.assertEqual(ms.classify(0, APPLIED), ("applied", []))

    def test_planned_migrations_and_rc_1_is_pending_with_their_names(self):
        self.assertEqual(ms.classify(1, PENDING), ("pending", ["authentik_admin.0001_initial", "authentik_core.0066_user_authentik_core_user_email_idx"]))

    def test_traceback_is_error_not_pending(self):
        self.assertEqual(ms.classify(1, DB_DOWN)[0], "error")

    def test_rc_0_without_the_no_operations_line_is_error(self):
        self.assertEqual(ms.classify(0, BOOT)[0], "error")

    def test_rc_1_without_a_plan_is_error(self):
        self.assertEqual(ms.classify(1, "Error response from daemon: No such container: authentik-worker\n")[0], "error")

    def test_other_rc_is_error(self):
        self.assertEqual(ms.classify(137, APPLIED)[0], "error")

    def test_exit_codes(self):
        self.assertEqual([ms.EXIT[s] for s in ("applied", "pending", "error")], [0, 1, 2])


if __name__ == "__main__":
    unittest.main()
