# Titles of the sign-in flows (browser tab = "<title> - Holy Grail"). Idempotent; an upgrade resets them (2026.11).
# Run: docker exec -i authentik-server ak shell < scripts/flow-titles.py
# Dry run (prints WOULD lines, writes nothing): docker exec -i -e DRY_RUN=1 authentik-server ak shell < scripts/flow-titles.py
import os

TITLES = {
    "default-authentication-flow": "Sign in",
    "default-source-authentication": "Sign in",
    "default-source-enrollment": "Pick a username",
}


def dry_run(env=os.environ):
    return env.get("DRY_RUN", "") not in ("", "0")


def title_plan(current, wanted):
    """current: slug -> title of the flows that exist. Returns (slug, same|change|missing, old, new)."""
    plan = []
    for slug, title in wanted.items():
        if slug not in current:
            plan.append((slug, "missing", None, title))
        else:
            plan.append((slug, "same" if current[slug] == title else "change", current[slug], title))
    return plan


def main():
    from authentik.flows.models import Flow

    dry = dry_run()
    current = dict(Flow.objects.filter(slug__in=TITLES).values_list("slug", "title"))
    for slug, action, old, new in title_plan(current, TITLES):
        if action == "missing":
            print(f"WARN flow {slug} not found")
        elif action == "same":
            print(f"same {slug}: {new}")
        elif dry:
            print(f"WOULD {slug}: {old!r} -> {new!r}")
        else:
            Flow.objects.filter(slug=slug).update(title=new)
            print(f"CHANGE {slug}: {old!r} -> {new!r}")


try:
    import authentik  # noqa: F401  (absent in the unit tests)
except ImportError:
    pass
else:
    main()
