# Titles of the sign-in flows (browser tab = "<title> - Holy Grail"). Idempotent.
# Run: docker exec -i authentik-server ak shell < scripts/flow-titles.py
from authentik.flows.models import Flow

TITLES = {
    "default-authentication-flow": "Sign in",
    "default-source-authentication": "Sign in",
    "default-source-enrollment": "Pick a username",
}

for slug, title in TITLES.items():
    n = Flow.objects.filter(slug=slug).exclude(title=title).update(title=title)
    print(f"{'ok  ' if n else 'same'} {slug}: {title}" if Flow.objects.filter(slug=slug).exists() else f"WARN flow {slug} not found")
