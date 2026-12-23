#!/usr/bin/env bash
# host-input-guard.sh — limit what containers and VPN peers may reach on the host itself.
#
# Traffic that enters from a Docker bridge (docker0, br-*) and is addressed to the host hits INPUT: DNS to AdGuard, Traefik → host-network services, docker-proxy hairpins (VPN peers → 192.168.1.2:443), cloudflared → sshd. Without this guard every container and VPN peer reaches every host listener (sshd, samba, AdGuard admin, HA, go2rtc, wakers).
# Only the flows below are allowed from bridges, by source and port; everything else from a bridge is dropped.
# VPN peers reach only SSH, SMB 445 (Samba share `navod`, owner OK 2026-12-05), DNS, the web apps (80/443 via Traefik + SSO) and ping: the owner rarely uses the VPN, ask before opening more. LAN (eth0/wlan0) gets HOST-LAN-GUARD: only the LAN_TCP/LAN_UDP lists, multicast, ping, beefy → 8009 and ai-server → 7500 (Tang, owner OK 2026-12-14); loopback is not matched; OUTPUT to beefy is host-output-guard.sh.
# IPv6: no Docker network has IPv6; bridges get established + ICMPv6 only, eth0 accepts NEW only from link-local/ULA and only on the LAN_TCP/LAN_UDP lists (plus multicast and DHCPv6 replies), so IPv6 is no way around HOST-LAN-GUARD (no exposure if the ISP ever enables global IPv6).
#
# Idempotent: rebuilds HOST-GUARD / HOST-GUARD6 and their INPUT hooks on every run. The hooks never reference Docker's chains, so rules.v4/v6 restore at boot before Docker starts.
# Persist: `host-input-guard.sh --persist` (calls iptables-persist.sh: rules.v4/v6 get only our own chains). Never `netfilter-persistent save`.
set -euo pipefail

TRAEFIK=172.24.255.3/32     # Traefik (pinned) — proxies the host-network services
VPN_NAT=10.24.5.5/32        # wg-easy SNAT source on traefik_wg — the owner's remote devices
CLOUDFLARED=172.20.0.0/16   # infra__cloudflare_default — tunnel route terminal.holy-grail.ch → ssh://192.168.1.2:22

DNS=53
TRAEFIK_EP=80,443,8443                          # Traefik's published entrypoints (docker-proxy hairpin from traefik_proxy)
TRAEFIK_BACKENDS=3000,8123,9001,9002,9003,20211 # AdGuard admin, Home Assistant, beefy/tower/ai-server wakers, NetAlertX UI (host network)
PROMETHEUS=192.168.208.9/32  # pinned (grafana compose); scrapes NetAlertX /metrics on the host network
NETALERTX_API=20212

LAN=192.168.1.0/24
BEEFY=192.168.1.102/32
AI_SERVER=192.168.1.196/32   # Tang (Docker/Tang): unlocks its Open WebUI volume at boot
TANG=7500
LAN_TCP=22,53,80,139,443,445,3702,5355,8123,8443,9001,9002   # D-02: AdGuard UI 3000 and go2rtc 18555 stay Traefik/host-only
LAN_UDP=53,137,138,3702,5353,5355,51820

v4() {
  iptables -N HOST-GUARD 2>/dev/null || true
  iptables -F HOST-GUARD
  iptables -A HOST-GUARD -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
  iptables -A HOST-GUARD -p icmp -j RETURN
  iptables -A HOST-GUARD -p udp --dport $DNS -j RETURN
  iptables -A HOST-GUARD -p tcp --dport $DNS -j RETURN
  iptables -A HOST-GUARD -p tcp -m multiport --dports $TRAEFIK_EP -j RETURN
  iptables -A HOST-GUARD -s "$TRAEFIK" -p tcp -m multiport --dports $TRAEFIK_BACKENDS -j RETURN
  iptables -A HOST-GUARD -s "$PROMETHEUS" -p tcp --dport $NETALERTX_API -j RETURN
  iptables -A HOST-GUARD -s "$CLOUDFLARED" -p tcp --dport 22 -j RETURN
  iptables -A HOST-GUARD -s "$VPN_NAT" -p tcp -m multiport --dports 22,445 -j RETURN
  iptables -A HOST-GUARD -m limit --limit 6/min --limit-burst 20 -j LOG --log-prefix "host-guard drop: " --log-level 6
  iptables -A HOST-GUARD -j DROP
  for i in docker0 br-+; do
    iptables -C INPUT -i "$i" -j HOST-GUARD 2>/dev/null || iptables -I INPUT -i "$i" -j HOST-GUARD
  done
}

v6() {
  ip6tables -N HOST-GUARD6 2>/dev/null || true
  ip6tables -F HOST-GUARD6
  ip6tables -A HOST-GUARD6 -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
  ip6tables -A HOST-GUARD6 -p ipv6-icmp -j RETURN
  ip6tables -A HOST-GUARD6 -i eth0 -d ff00::/8 -j RETURN
  for src in fe80::/10 fc00::/7; do
    ip6tables -A HOST-GUARD6 -i eth0 -s "$src" -p tcp -m multiport --dports $LAN_TCP -j RETURN
    ip6tables -A HOST-GUARD6 -i eth0 -s "$src" -p udp -m multiport --dports $LAN_UDP -j RETURN
  done
  ip6tables -A HOST-GUARD6 -i eth0 -s fe80::/10 -p udp --dport 546 -j RETURN
  ip6tables -A HOST-GUARD6 -m limit --limit 6/min --limit-burst 20 -j LOG --log-prefix "host-guard6 drop: " --log-level 6
  ip6tables -A HOST-GUARD6 -j DROP
  for i in docker0 br-+ eth0; do
    ip6tables -C INPUT -i "$i" -j HOST-GUARD6 2>/dev/null || ip6tables -I INPUT -i "$i" -j HOST-GUARD6
  done
}

lan() {
  iptables -N HOST-LAN-GUARD 2>/dev/null || true
  iptables -F HOST-LAN-GUARD
  iptables -A HOST-LAN-GUARD -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
  iptables -A HOST-LAN-GUARD -p icmp -j RETURN
  iptables -A HOST-LAN-GUARD -s "$LAN" -m pkttype --pkt-type multicast -j RETURN
  iptables -A HOST-LAN-GUARD -s "$LAN" -m pkttype --pkt-type broadcast -j RETURN
  iptables -A HOST-LAN-GUARD -s "$LAN" -p tcp -m multiport --dports $LAN_TCP -j RETURN
  iptables -A HOST-LAN-GUARD -s "$LAN" -p udp -m multiport --dports $LAN_UDP -j RETURN
  iptables -A HOST-LAN-GUARD -s "$BEEFY" -p tcp --dport 8009 -j RETURN
  iptables -A HOST-LAN-GUARD -s "$AI_SERVER" -p tcp --dport $TANG -j RETURN
  iptables -A HOST-LAN-GUARD -m limit --limit 6/min --limit-burst 20 -j LOG --log-prefix "host-lan-guard drop: " --log-level 6
  iptables -A HOST-LAN-GUARD -j DROP
  for i in eth0 wlan0; do
    iptables -C INPUT -i "$i" -j HOST-LAN-GUARD 2>/dev/null || iptables -I INPUT -i "$i" -j HOST-LAN-GUARD
  done
}

v4
lan
v6
echo "HOST-GUARD rules applied:"
iptables -L HOST-GUARD -n -v --line-numbers
iptables -L HOST-LAN-GUARD -n -v --line-numbers
ip6tables -L HOST-GUARD6 -n -v --line-numbers

if [ "${1:-}" = --persist ]; then
  "$(dirname "$0")/iptables-persist.sh"
fi
