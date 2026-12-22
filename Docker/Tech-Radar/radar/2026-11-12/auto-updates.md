---
title: "Auto-updates with rollback"
ring: production
quadrant: devops
tags: [fastpi, beefy, security]
---

Nightly image updates with rollback.
- **Stateless projects:** update after 24 h cool-down · post-update check · roll back if customization is gone/broken
- **Edge and stateful projects:** only a notice with the exact command
- **Local images:** rebuilt weekly on a fresh base · tests and rollback

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Cup](https://stack.holy-grail.ch/devops/cup) · [Docker](https://stack.holy-grail.ch/devops/docker)
