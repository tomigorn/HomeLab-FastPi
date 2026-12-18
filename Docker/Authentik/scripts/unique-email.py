# Idempotent (review 2026-11-14): sign-up and the user settings refuse an email address another account already uses (any case); max 10 checks per hour per account or client IP.
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/unique-email.py
# Dry run (prints WOULD lines, writes nothing): add -e DRY_RUN=1 after exec -T. An upgrade drops the default-user-settings binding (2026.11).
import os

NAME = "unique-email"
STAGES = ["invitation-enrollment-prompt-credentials-enrollment", "default-user-settings"]
EXPRESSION = '''from django.core.cache import cache

from authentik.core.models import User

email = str((request.context.get("prompt_data") or {}).get("email") or "").strip()
if not email:
    return True
if request.user.is_authenticated and email.lower() == (request.user.email or "").lower():
    return True
# At most 10 checks per hour per account (or per client IP during sign-up); after that every address is refused, so guessing reveals nothing.
key = f"unique-email:u{request.user.pk}" if request.user.is_authenticated else f"unique-email:ip{ak_client_ip}"
cache.add(key, 0, 3600)
tries = cache.incr(key)
others = User.objects.filter(email__iexact=email)
if request.user.is_authenticated:
    others = others.exclude(pk=request.user.pk)
if tries > 10 or others.exists():
    ak_message("This email address can't be used. Use a different one, or ask the admin.")
    return False
return True
'''


def dry_run(env=os.environ):
    return env.get("DRY_RUN", "") not in ("", "0")


def expression_plan(have, want):
    return "create" if have is None else ("ok" if have == want else "update")


def binding_plan(stage_exists, bound, name):
    if not stage_exists:
        return "missing-stage"
    return "ok" if name in bound else "add"


def main():
    from authentik.policies.expression.models import ExpressionPolicy
    from authentik.stages.prompt.models import PromptStage

    dry = dry_run()
    policy = ExpressionPolicy.objects.filter(name=NAME).first()
    action = expression_plan(policy.expression if policy else None, EXPRESSION)
    if action == "ok":
        print(f"POLICY {NAME}: ok")
    elif dry:
        print(f"WOULD POLICY {NAME}: {action}")
    else:
        policy, _ = ExpressionPolicy.objects.update_or_create(name=NAME, defaults={"expression": EXPRESSION})
        print(f"CHANGE POLICY {NAME}: {action}")

    for name in STAGES:
        stage = PromptStage.objects.filter(name=name).first()
        bound = [p.name for p in stage.validation_policies.all()] if stage else []
        action = binding_plan(stage is not None, bound, NAME)
        if action == "missing-stage":
            print(f"FAIL STAGE {name}: not found")
        elif action == "ok":
            print(f"STAGE {name}: ok")
        elif dry:
            print(f"WOULD STAGE {name}: bind {NAME}")
        else:
            stage.validation_policies.add(policy)
            print(f"CHANGE STAGE {name}: bind {NAME}")


try:
    import authentik  # noqa: F401  (absent in the unit tests)
except ImportError:
    pass
else:
    main()
