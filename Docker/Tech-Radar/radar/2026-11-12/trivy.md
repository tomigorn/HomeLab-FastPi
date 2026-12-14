---
title: "Trivy"
ring: production
quadrant: devops
tags: [security, fastpi, beefy, tower]
---

Scans our container images for known vulnerabilities every day.
- **Scope:** every running image on fastpi, beefy and tower · plus the images named in the repos
- **Schedule:** daily
- **Report:** new fixable critical and high findings go into the daily digest
- **False alarms:** reviewed ones are listed and counted separately

**Links:** [Dependency-Track](https://stack.holy-grail.ch/devops/dependency-track) · [Security monitoring](https://stack.holy-grail.ch/devops/security-monitoring) · [ClamAV](https://stack.holy-grail.ch/devops/clamav)
