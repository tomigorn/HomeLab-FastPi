#!/usr/bin/env bash
# fastpi, ~/Projects/Docker/grafana: bash ai-stats/install.sh   (tests, release build, user service)
set -euo pipefail
cd "$(dirname "$0")"
cargo=${CARGO:-$HOME/.cargo/bin/cargo}
"$cargo" test --offline
"$cargo" build --offline --release
install -D -m 755 target/release/ai-stats "$HOME/.local/bin/ai-stats"
install -D -m 644 systemd/ai-stats.service "$HOME/.config/systemd/user/ai-stats.service"
systemctl --user daemon-reload
systemctl --user enable ai-stats.service
systemctl --user restart ai-stats.service
echo "installed. Next: ai-stats --once | head; journalctl --user -u ai-stats -n 5"
