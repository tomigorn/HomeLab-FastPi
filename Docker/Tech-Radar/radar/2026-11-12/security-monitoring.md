---
title: "Security monitoring"
ring: production
quadrant: devops
tags: [security, monitoring, fastpi, beefy, tower]
---

Scheduled security checks on all three hosts.
- **Checks:** leaked secrets · OS patches · malware · rootkits · container CVEs · SSH logins · config changes
- **LAN inventory:** NetAlertX flags new devices · nightly nmap flags new open ports
- **Findings:** every finding becomes a metric
- **Alerts:** urgent ones go to Telegram at once, the rest into the daily digest
- **Weekly digest:** sums up updates and CVEs; sleeping hosts are never woken for it

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Machines](https://specs.holy-grail.ch/#beefy) · [Machines](https://specs.holy-grail.ch/#tower) · [ClamAV](https://stack.holy-grail.ch/devops/clamav) · [Trivy](https://stack.holy-grail.ch/devops/trivy) · [gitleaks](https://stack.holy-grail.ch/devops/gitleaks)
