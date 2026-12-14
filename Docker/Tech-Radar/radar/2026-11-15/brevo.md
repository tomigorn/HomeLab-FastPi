---
title: "Brevo mail"
ring: production
quadrant: services
tags: [sso, monitoring]
---

Outbound mail relay for our services.
- **Sends:** sign-up, recovery and admin mails from Authentik · email alerts from Alertmanager
- **Inbound:** none
- **Trust:** the domain is authenticated with DKIM and DMARC

**Links:** [Authentik](https://stack.holy-grail.ch/services/authentik) · [Alertmanager and Telegram](https://stack.holy-grail.ch/devops/alertmanager)
