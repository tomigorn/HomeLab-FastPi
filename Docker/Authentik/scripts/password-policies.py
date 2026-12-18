# Idempotent: every password policy requires the same rules as the invite sign-up (15+ characters, HIBP, zxcvbn >= 2, static rules).
#   cd Docker/Authentik && docker compose exec -T server ak shell < scripts/password-policies.py
# Dry run (prints WOULD lines, writes nothing): add -e DRY_RUN=1 after exec -T.
import os

RULES = {"length_min": 15, "check_have_i_been_pwned": True, "hibp_allowed_count": 0,
         "check_zxcvbn": True, "zxcvbn_score_threshold": 2, "check_static_rules": True,
         "error_message": "Password must be ≥ 15 chars with upper, lower, a digit and a symbol"}


def dry_run(env=os.environ):
    return env.get("DRY_RUN", "") not in ("", "0")


def rule_plan(current, rules):
    """current: field -> value of one policy. Returns ({field: new value}, [fields this version lacks])."""
    changes = {k: v for k, v in rules.items() if k in current and current[k] != v}
    return changes, [k for k in rules if k not in current]


def main():
    from authentik.policies.password.models import PasswordPolicy

    dry = dry_run()
    fields = {f.name for f in PasswordPolicy._meta.get_fields()}
    for p in PasswordPolicy.objects.all():
        changes, unknown = rule_plan({k: getattr(p, k) for k in RULES if k in fields}, RULES)
        if unknown:
            print(f"WARN POLICY {p.name}: fields unknown in this version: {','.join(unknown)}")
        if not changes:
            print(f"POLICY {p.name}: ok")
        elif dry:
            print(f"WOULD POLICY {p.name}: update {','.join(changes)}")
        else:
            for k, v in changes.items():
                setattr(p, k, v)
            p.save()
            print(f"CHANGE POLICY {p.name}: updated {','.join(changes)}")


try:
    import authentik  # noqa: F401  (absent in the unit tests)
except ImportError:
    pass
else:
    main()
