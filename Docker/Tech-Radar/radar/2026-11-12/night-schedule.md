---
title: "Night schedule"
ring: production
quadrant: devops
tags: [fastpi, beefy]
---

When recurring jobs run.
- **Window:** every recurring job runs 22:00 to 06:00, in the low-tariff window
- **Gap:** nothing runs 02:00 to 03:00, so the clock change cannot bite
- **beefy wake:** one maintenance wake per night covers its nightly jobs
- **Second wake:** at 22:05, only when downloads are waiting for the night

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Machines](https://specs.holy-grail.ch/#beefy) · [Beefy and Tower wakers](https://stack.holy-grail.ch/services/waker) · [Linux and systemd timers](https://stack.holy-grail.ch/devops/linux-systemd)
