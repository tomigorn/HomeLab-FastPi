"""Tests for password_compat.py. Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import contextlib
import importlib.util
import io
import types
import unittest
from pathlib import Path

HERE = Path(__file__).parent
_spec = importlib.util.spec_from_file_location("password_compat", HERE / "password_compat.py")
pc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pc)


class NewUser:
    """2026.11: the user model refuses password writes."""
    saved = 0

    def set_password(self, raw):
        raise NotImplementedError("Use PasswordDevice.set_password()")

    def set_unusable_password(self):
        raise NotImplementedError("Use PasswordDevice.set_unusable_password()")

    def save(self):
        self.saved += 1


class OldUser:
    """2026.8: the password lives on the user."""
    def __init__(self):
        self.password, self.saved = "old", 0

    def set_password(self, raw):
        self.password = f"hash({raw})"

    def set_unusable_password(self):
        self.password = "!unusable"

    def save(self):
        self.saved += 1


class PasswordDevice:
    store = {}

    @classmethod
    def set_password(cls, user, raw):
        cls.store[id(user)] = f"hash({raw})"

    @classmethod
    def set_unusable_password(cls, user):
        if id(user) in cls.store:
            cls.store[id(user)] = "!unusable"


def importer(module):
    def imp(name):
        if module is None:
            raise ImportError(name)
        return module
    return imp


NEW = importer(types.SimpleNamespace(PasswordDevice=PasswordDevice))
OLD_NO_MODEL = importer(types.SimpleNamespace())
OLD_NO_MODULE = importer(None)


class SetPasswordTest(unittest.TestCase):
    def setUp(self):
        PasswordDevice.store = {}

    def test_2026_11_stores_the_password_on_the_device(self):
        user = NewUser()
        self.assertEqual(pc.set_user_password(user, "s3cret", NEW), "password-device")
        self.assertEqual(PasswordDevice.store[id(user)], "hash(s3cret)")

    def test_2026_11_no_password_never_touches_the_user_model(self):
        user = NewUser()
        PasswordDevice.store[id(user)] = "hash(x)"
        self.assertEqual(pc.set_user_password(user, None, NEW), "password-device")
        self.assertEqual(PasswordDevice.store[id(user)], "!unusable")

    def test_2026_8_module_without_the_model_uses_the_user(self):
        user = OldUser()
        self.assertEqual(pc.set_user_password(user, "s3cret", OLD_NO_MODEL), "user")
        self.assertEqual((user.password, user.saved), ("hash(s3cret)", 1))

    def test_2026_8_missing_module_uses_the_user(self):
        user = OldUser()
        self.assertEqual(pc.set_user_password(user, None, OLD_NO_MODULE), "user")
        self.assertEqual((user.password, user.saved), ("!unusable", 1))

    def test_never_prints_the_password(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            pc.set_user_password(NewUser(), "s3cret", NEW)
            pc.set_user_password(OldUser(), "s3cret", OLD_NO_MODEL)
        self.assertNotIn("s3cret", out.getvalue())


if __name__ == "__main__":
    unittest.main()
