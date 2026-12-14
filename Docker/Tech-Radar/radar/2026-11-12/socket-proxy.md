---
title: "Docker socket proxies"
ring: production
quadrant: devops
tags: [fastpi, security]
---

Keeps the Docker control socket away from containers: each one gets a proxy that allows only what it needs.
- **Runs on:** fastpi
- **Rule:** no container mounts the Docker socket directly, only the proxies
- **Access:** one proxy per consumer · only the calls it needs
- **Portainer:** read-only, it can view everything and start nothing

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Container hardening](https://stack.holy-grail.ch/devops/container-hardening) · [Portainer](https://stack.holy-grail.ch/devops/portainer)
