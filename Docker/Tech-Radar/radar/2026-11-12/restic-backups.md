---
title: "Restic backups"
ring: production
quadrant: devops
tags: [fastpi, beefy, security]
---

Encrypted, deduplicated backups between our servers.
- **Direction:** fastpi to beefy, and beefy to fastpi
- **beefy to fastpi:** over an append-only server
- **Check:** a monthly restore test proves the backup can be read back

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Machines](https://specs.holy-grail.ch/#beefy)
