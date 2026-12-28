#!/usr/bin/env bash
# One-time setup of the backup repos on tower's HDD (docs/specs/backups-on-tower.md): TLS cert for tower's REST server, logins for fastpi and beefy, SFTP maintenance key for fastpi's retention, data dir. Idempotent, never prints a secret.
# Run as pi with tower and beefy awake: ./setup-tower-repos.sh   Then on tower: bash /boot/config/scripts/stacks/backup-rest/up.sh
set -euo pipefail
CONF=/root/.config/restic
TCONF=/boot/config/backup-rest
TOWER=${TOWER:-tower-direct}
BEEFY=${BEEFY:-beefy-direct}
T() { ssh -o BatchMode=yes "$TOWER" "$@"; }
B() { ssh -o BatchMode=yes "$BEEFY" "$@"; }
to_beefy() { B "sudo install -d -m 0700 $CONF && sudo install -D -m 0600 -o root -g root /dev/stdin $CONF/$1"; }
sudo install -d -m 0700 "$CONF"
T "mkdir -p $TCONF /mnt/disk1/restic && mountpoint -q /mnt/disk1"

# TLS: made here, key only on tower, cert pinned by both clients
if ! T "test -s $TCONF/tls.crt && test -s $TCONF/tls.key"; then
    tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 -subj /CN=tower-backup \
        -addext subjectAltName=IP:192.168.1.101,DNS:tower.homelab -keyout "$tmp/tls.key" -out "$tmp/tls.crt" 2>/dev/null
    T "cat > $TCONF/tls.key" < "$tmp/tls.key"; T "cat > $TCONF/tls.crt" < "$tmp/tls.crt"
    rm -rf "$tmp"; trap - EXIT
fi
T "cat $TCONF/tls.crt" | sudo install -m 0644 /dev/stdin "$CONF/tower-rest.crt"
T "cat $TCONF/tls.crt" | to_beefy tower-rest.crt

# Logins: fastpi's password stays on fastpi, beefy's on beefy, tower only gets the bcrypt hashes
if ! sudo test -s "$CONF/tower-rest-fastpi.pass" || ! B "sudo test -s $CONF/tower-rest.pass" || ! T "test -s $TCONF/htpasswd"; then
    pf=$(openssl rand -base64 33 | tr -d '\n/+='); pb=$(openssl rand -base64 33 | tr -d '\n/+=')
    printf '%s' "$pf" | sudo install -m 0600 /dev/stdin "$CONF/tower-rest-fastpi.pass"
    printf '%s' "$pb" | to_beefy tower-rest.pass
    { printf '%s\n' "$pf" | htpasswd -niB fastpi; printf '%s\n' "$pb" | htpasswd -niB beefy; } 2>/dev/null | grep -v '^$' | T "cat > $TCONF/htpasswd"
    unset pf pb
fi

# Maintenance key (fastpi root, SFTP only, from fastpi only) for forget / prune / check
if ! sudo test -s "$CONF/tower_ed25519"; then
    sudo ssh-keygen -q -t ed25519 -N '' -C '|| root @ fastpi -> tower (restic maintenance)' -f "$CONF/tower_ed25519"
fi
if ! sudo test -s "$CONF/tower_known_hosts"; then
    ssh-keygen -F 192.168.1.101 -f ~/.ssh/known_hosts | grep -v '^#' | sudo install -m 0644 /dev/stdin "$CONF/tower_known_hosts"
fi
echo "maintenance key line for HomeLab-Unraid-Tower boot/config/ssh/root/authorized_keys:"
echo "restrict,from=\"192.168.1.2\",command=\"internal-sftp -d /mnt/disk1/restic\" $(sudo cat "$CONF/tower_ed25519.pub")"
echo "done: cert, logins, key. Next: deploy the authorized_keys line, then on tower bash /boot/config/scripts/stacks/backup-rest/up.sh"
