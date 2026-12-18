# Idempotent: every form with a password field (sign-up, change, forgot, first setup) checks the password through one expression policy that runs the password policy and adds a password-manager tip to every failure.
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/password-vault-hint.py
# Dry run (prints WOULD lines, writes nothing): add -e DRY_RUN=1 after exec -T. An upgrade rebinds the stock password policy (2026.11).
import os

NAME = "password-check-vault-hint"
EXPRESSION = '''from authentik.policies.password.models import PasswordPolicy

result = PasswordPolicy.objects.get(name="enrollment-password-policy").passes(request)
if result.passing:
    return True
for message in result.messages:
    ak_message(message)
ak_message("Tip: use a password manager like KeePassXC or Bitwarden. It creates a long random password and remembers it for you.")
return False
'''


def dry_run(env=os.environ):
    return env.get("DRY_RUN", "") not in ("", "0")


def expression_plan(have, want):
    return "create" if have is None else ("ok" if have == want else "update")


def stage_plan(bound, hint):
    """bound: (policy name, is a password policy) bound to the stage. Returns (names to unbind, hint to add)."""
    return [n for n, is_pw in bound if is_pw], hint not in [n for n, _ in bound]


def main():
    from authentik.policies.expression.models import ExpressionPolicy
    from authentik.policies.password.models import PasswordPolicy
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

    for stage in PromptStage.objects.all():
        if not stage.fields.filter(type="password").exists():
            continue
        bound = list(stage.validation_policies.all())
        remove, add = stage_plan([(p.name, isinstance(p, PasswordPolicy)) for p in bound], NAME)
        if not remove and not add:
            print(f"STAGE {stage.name}: ok")
            continue
        what = f"{'unbind ' + ','.join(remove) + ' ' if remove else ''}{'bind ' + NAME if add else ''}".strip()
        if dry:
            print(f"WOULD STAGE {stage.name}: {what}")
            continue
        stage.validation_policies.remove(*[p for p in bound if p.name in remove])
        if add:
            stage.validation_policies.add(policy)
        print(f"CHANGE STAGE {stage.name}: {what}")


try:
    import authentik  # noqa: F401  (absent in the unit tests)
except ImportError:
    pass
else:
    main()
