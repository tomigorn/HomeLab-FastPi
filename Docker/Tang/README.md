# Tang

Network-bound disk encryption key server ([latchset/tang](https://github.com/latchset/tang)). Unlocks ai-server's encrypted Open WebUI volume at boot through Clevis (repo HomeLab-AI-Server, `Docker/Open-WebUI/luks/`): works only inside the home LAN. Runs on fastpi, host network **`:7500`**.

| Part | What |
|---|---|
| Image | `tang:local`: `debian:trixie-slim` (digest pinned) + `apt-get upgrade` + Debian's `tang` 15-2, rebuilt weekly (Sun, `rebuild-local.conf`); uid 65071, read-only, no caps |
| Command | `tangd -l -p 7500 /var/db/tang` (standalone mode, [tang(8)](https://github.com/latchset/tang/blob/master/doc/tang.8.adoc)) |
| Keys | `db/` → `/var/db/tang` read-only, gitignored, owner 65071, dir 700 |
| Firewall | `_global/scripts/host-input-guard.sh` HOST-LAN-GUARD: `:7500` only from ai-server `192.168.1.196` |
| Health | `GET /adv` = 200 (healthcheck, smoke test) |

## Keys

| Task | Command (`fastpi, ~/Projects/Docker/Tang:`) |
|---|---|
| Show the signing-key thumbprint | `sudo ls db/` (the signing key's file name is its thumbprint, used as `thp` in the Clevis binding) |
| Backup | `/root/tang-keys-backup-2026-12-14.tar` (root 600); keep a copy offline: without the keys only the recovery passphrase opens the volume |
| Restore | `sudo tar -C ~/Projects/Docker/Tang -xpf /root/tang-keys-backup-2026-12-14.tar`, then `docker compose up -d` |
| First keys (done 2026-12-14) | remove `:ro` from the `db` mount once, `docker compose run --rm --no-deps --entrypoint /usr/libexec/tangd-keygen tang /var/db/tang`, put `:ro` back |
| Rotate | upstream [README](https://github.com/latchset/tang#key-rotation): new keys, rename old ones to `.name.jwk`, then on ai-server `sudo clevis luks regen -d /srv/open-webui.luks -s 1`; delete old keys only after that |

## If Tang is down

ai-server boots, but Open WebUI stays stopped until the volume is unlocked; Clevis keeps retrying, so it should unlock by itself once Tang answers again (not yet tested). By hand on ai-server: `sudo systemd-tty-ask-password-agent` and the recovery passphrase.
