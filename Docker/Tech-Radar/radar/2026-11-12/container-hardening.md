---
title: "Container hardening"
ring: production
quadrant: devops
tags: [fastpi, beefy, security]
---

Every container runs with the least rights it needs.
- **Rights:** all capabilities dropped (only needed ones added back) · no-new-privileges
- **User:** own non-root uid with a documented uid map · a few documented exceptions
- **Limits:** memory cap on every container · many with a read-only filesystem
- **Exception:** one parked project

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Docker socket proxies](https://stack.holy-grail.ch/devops/socket-proxy) · [Docker](https://stack.holy-grail.ch/devops/docker)
