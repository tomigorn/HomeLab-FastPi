# Sets or revokes a user's password on Authentik 2026.8 (on the user) and 2026.11+ (PasswordDevice; User.set_password raises there).
# Prepended to ak shell scripts, e.g.: cat scripts/password_compat.py scripts/provision-admin-account.py | docker compose exec -T server ak shell
import importlib


def password_device(import_module=importlib.import_module):
    try:
        module = import_module("authentik.stages.password.models")
    except ImportError:
        return None
    device = getattr(module, "PasswordDevice", None)
    return device if callable(getattr(device, "set_password", None)) else None


def set_user_password(user, raw, import_module=importlib.import_module):
    """raw None = no usable password. The user must be saved already. Returns where the password went."""
    device = password_device(import_module)
    if device is not None:
        if raw is None:
            device.set_unusable_password(user)
        else:
            device.set_password(user, raw)
        return "password-device"
    if raw is None:
        user.set_unusable_password()
    else:
        user.set_password(raw)
    user.save()
    return "user"
