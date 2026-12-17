---
title: "Tang, Clevis and LUKS2"
ring: production
quadrant: devops
tags: [ai-server, ai, security, fastpi]
---

Disk encryption on ai-server that unlocks at boot only inside the home LAN.
- **Volumes:** chat data (LUKS2 file on the boot SSD) · the 2 TB WD bulk disk (LUKS2, whole partition)
- **Unlock:** Clevis on ai-server asks Tang on fastpi · each volume also has a recovery passphrase
- **Outside the LAN:** the box boots, the encrypted services stay stopped
- **Discard:** deleted chat blocks are trimmed away
- **Not covered:** the running box (root reads mounted data) · models and system are not encrypted
- **Status:** reboot test passed after a hard reset · a loop-device unit waits for the root file system to be writable

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Machines: fastpi](https://specs.holy-grail.ch/#fastpi) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [YaCy](https://stack.holy-grail.ch/services/yacy)
