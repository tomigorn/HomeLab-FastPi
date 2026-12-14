#!/usr/bin/env bash
# Points the AI routers (ai.yml, ai-direct.yml) at the AI's own Authentik outpost (login on auth.holy-grail.ch) or back at the embedded one (sso.holy-grail.ch). Hot reload, no restart.
# Usage: ai-direct-auth-switch.sh apply|rollback|status   (spec docs/specs/ai-direct-https.md)
set -euo pipefail
D=/home/pi/Projects/Docker/Traefik/traefik/dynamic
FILES=("$D/ai.yml" "$D/ai-direct.yml")
case "${1:-status}" in
  apply)
    sed -i -e 's/service: authentik@file$/service: authentik-outpost-ai@file/' -e 's/- authentik@file$/- authentik-ai@file/' "${FILES[@]}" ;;
  rollback)
    sed -i -e 's/service: authentik-outpost-ai@file$/service: authentik@file/' -e 's/- authentik-ai@file$/- authentik@file/' "${FILES[@]}" ;;
  status) ;;
  *) echo "usage: $0 apply|rollback|status" >&2; exit 2 ;;
esac
echo "embedded outpost refs: $(cat "${FILES[@]}" | grep -cE '(service: |- )authentik@file$')  ai outpost refs: $(cat "${FILES[@]}" | grep -cE '(service: |- )authentik(-outpost)?-ai@file$')"
[[ ${1:-status} == status ]] || echo "next: docker logs --since 1m traefik | grep -E 'ERR|WRN'; curl -s -o /dev/null -w '%{redirect_url}\n' https://ai.holy-grail.ch/"
