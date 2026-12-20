# CI: ci.yml green

Every job of `.github/workflows/ci.yml` passes, checked locally at the CI's tool versions (`.github/scripts/install-tools.sh -d <dir>`, then `lint.py`, `actionlint`, `run-tests.sh`, `policy_check.py --offline` in a clean `git archive` copy, `gitleaks git`).

## Done-list
- [x] shellcheck 0.11.0: 0 to fix (3× `ls | grep` → `compgen -G`, `UP=''`, 3 targeted disables with reason)
- [x] hadolint 2.15.1: 0 to fix (11 findings baselined with reasons: unpinned apk/apt, named build context)
- [x] actionlint, gitleaks, compose policy: green
- [x] `test_recovery.py` "temp name unique per thread": root cause found, fixed
- [x] `test_entrypoint_git.sh`: fixture independent of git's auto-maintenance
- [x] `test_appsec.sh`, `test_embedded_cover.py` in `ci-skip.txt` (live host / ffmpeg)
- [x] `test_root_units.sh`: CVE-Techstack's unit reads a root-owned config copy (`/etc/fastpi/techstack-resources.conf`); the test also accepts a libexec file a tracked project `install.sh` installs with `sudo install` (a commented-out line does not count)
- [x] `test_update_project.sh` stable across midnight
- [ ] Green run on GitHub after the next push (the git 2.56 fixture fix can only be confirmed there)

## Decisions
- 2026-12-20: `test_recovery.py` flake: `threading.get_ident()` is recycled once a thread exits, so when the first writer finished before the second started both got the same temp name. The code is fine (no overlap, no clash); the test now holds both threads at a barrier in the patched `os.replace`. 0/2000 fails, still fails against a fixed temp name.
- 2026-12-20: `test_entrypoint_git.sh` failed only in CI: runners have git 2.56.1, and since git 2.54 `git maintenance` runs the geometric strategy by default, which merged the fixture's six packs after a commit. The fixture now commits with `maintenance.auto=false gc.auto=0`. fastpi has git 2.47, so the fix is confirmed only by the next CI run.
- 2026-12-21 (owner): `test_root_units` option ⭐: config copy under `/etc/fastpi` written by `resources/install.sh`, test accepts project installers. Live unit unchanged while CVE-Techstack is paused; re-enable step 4 (Miniflux README) runs `install.sh`.
- 2026-12-21 (owner: fix now): `test_update_project.sh` failed when a run crossed midnight (`TODAY` taken at test start, `update-project.sh` reads the date at run time: 10 checks failed in the repro). A fake `date` in the test's `bin` answers `+%F` with `TODAY` for the whole run, everything else goes to the real `date`.
- 2026-12-20: tests that need the live host or a tool fastpi lacks go to `ci-skip.txt`, not into CI's install step.
