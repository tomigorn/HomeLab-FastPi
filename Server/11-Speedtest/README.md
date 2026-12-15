# Speedtest

fastpi's internet upload for the Activity headroom line ("direct plays: ↑ X of Y Mbit/s", `Docker/Activity/README.md` "Headroom").

| Part | What |
|---|---|
| Tool | Ookla Speedtest CLI 1.3.0, official arm64 download (speedtest.net/apps/cli) in `/usr/local/bin/speedtest`; license and GDPR accepted per run (`--accept-license --accept-gdpr`) |
| When | `fastpi-speedtest.timer` every night 04:55 Europe/Zurich (after beefy's 03:58-04:45 window, before apt 05:15); measures only if the last result is ≥ 6 days old and the Waker says beefy is asleep and idle (nobody can be watching, never wakes beefy); otherwise skipped, tried the next night |
| Result | `/var/lib/fastpi-speedtest/fastpi_upload.prom` (`fastpi_speedtest_upload_kbps`, `fastpi_speedtest_timestamp_seconds`), written atomically; a failed run keeps the last result; mounted read-only into Activity at `/speedtest` |
| Cost | one run moves a few hundred MB of internet traffic (download and upload test) |

| Task | Command (fastpi, `~/Projects`) |
|---|---|
| Install / update | `bash Server/11-Speedtest/install.sh` |
| Tests | `bash Server/11-Speedtest/test_fastpi_speedtest.sh` |
| Run by hand (check first that nobody is watching) | `ST_FORCE=1 Server/11-Speedtest/fastpi-speedtest.sh` |
| Log | `journalctl -u fastpi-speedtest.service` |
