---
title: "Beefy and Tower wakers"
ring: production
quadrant: services
tags: [fastpi, beefy, tower]
---

Small services that wake beefy or tower when someone needs them.
- **Runs on:** fastpi · written in Rust
- **How:** Traefik asks the waker before routing to a sleeping host · the waker sends the wake packet
- **Tests:** the Tower waker has a 34-test black-box suite

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Waiting page](https://wiki.holy-grail.ch/apps/waiting/) · [Wake-on-LAN](https://stack.holy-grail.ch/devops/wake-on-lan) · [Traefik](https://stack.holy-grail.ch/services/traefik)
