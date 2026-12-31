# 14 - Host config (fastpi)

| File | Installed to | What |
|---|---|---|
| `sshd-10-hardening.conf` | `/etc/ssh/sshd_config.d/10-hardening.conf` | `PermitRootLogin no` |
| `80-forwarding.conf` | `/etc/sysctl.d/80-forwarding.conf` | `ip_forward` and `src_valid_mark` for Docker and the WireGuard VPN (Trixie no longer reads `/etc/sysctl.conf`) |

```bash
Server/14-Host-Config/install.sh     # install / update, reloads sshd or sysctl only when a file changed
sudo sshd -T | grep -i permitrootlogin; sysctl net.ipv4.ip_forward net.ipv4.conf.all.src_valid_mark   # check
```

More host settings: `../7-Host-Tuning.md`.

| `50-watchdog.conf` | `/etc/systemd/system.conf.d/50-watchdog.conf` | hardware watchdog 14 s (BCM2835 max 15 s), named `50-` so it beats the rpi package's `40-rpi-enable-watchdog.conf` (1 min); applied with `systemctl daemon-reexec`, check `systemctl show -p RuntimeWatchdogUSec` → 14s (FB-26, 2026-12-31) |
