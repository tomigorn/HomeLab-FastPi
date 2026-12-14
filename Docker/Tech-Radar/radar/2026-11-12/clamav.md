---
title: "ClamAV"
ring: production
quadrant: devops
tags: [security, fastpi, beefy, tower]
---

Virus scanning on all three hosts.
- **Daily:** scan of new files on every host
- **Weekly:** whole-host pass over about 289,000 files on fastpi
- **Downloads on beefy:** scanned by a hook and quarantined before they reach the library
- **Second opinion:** VirusTotal, by hand

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Security monitoring](https://stack.holy-grail.ch/devops/security-monitoring) · [Trivy](https://stack.holy-grail.ch/devops/trivy)
