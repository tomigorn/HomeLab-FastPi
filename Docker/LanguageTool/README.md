# LanguageTool — self-hosted en-GB / de-CH, precision-first, no AI

A deterministic, pre-AI-era grammar and spell-checking stack. Every
finding traces to a named rule you can inspect and permanently disable.
No cloud, no LLM, no statistical "corpus-majority" suggestions.

```
Browser / VS Code / Obsidian / CLI ──HTTP──► LanguageTool (Docker)
                                              rule-based engine, picky per client
LibreOffice / LaTeX / Vale ──local──► Hunspell dicts (en_GB, de_CH_frami)
```

Two layers:

1. **LanguageTool 6.8** (`erikvl87/languagetool:6.8`) — the shared HTTP
   engine. Custom Swiss/British rules merged in at container start; a
   curated global `disabledRuleIds` kill-switch; **no n-grams, no
   word2vec, no remote/AI rules** (see `REVIEW.md`).
2. **Vale** — a second, fully hand-authored client-side layer for
   house-style rules that must fire deterministically. Style only;
   English spelling via the en_GB Hunspell dict; **German spelling
   deliberately off** (Vale's Go/Hunspell mishandles German compounds).

| Where | URL                                    | When used                    |
|-------|----------------------------------------|------------------------------|
| Pi    | `https://<HOME_DDNS>/lt-<TOKEN>` | phone, work laptop, anywhere (personal token) |
| Mac   | `http://localhost:8010`                | browser extension on the Mac |

Read `REVIEW.md` first — it explains what changed from the original plan
and why. `MIGRATION.md` lists exactly what was replaced and how to roll
back.

---

## Install and new users

### 1. Create a link for a new person (on fastpi)

One link per person and device; the label is `Person-Device` or `Person-Device-Client`.
The host `<HOME_DDNS>` is the home DDNS name: `HOME_DDNS` in the gitignored `Docker/DDNS/.env` (or `LT_HOST`); `add` refuses without it.

```bash
cd ~/Projects/Docker/LanguageTool/Raspi/scripts
./lt-token.py add Filip-LinuxLaptop     # prints the link once: https://<HOME_DDNS>/lt-<64 hex>
./lt-token.py list                      # labels only, never the links
./lt-token.py remove Filip-LinuxLaptop  # revoke
./lt-token.py quiet                     # access log off for routers made before 2026-10-28 (new ones get it); keeps the file 0640 group 65026 so Traefik can read it (sudo chgrp)
```

- Traefik picks the change up by itself (no restart); a backup of the old file goes to `~/backups/languagetool-token/` (mode 600, outside the repo).
- Test the new link: `curl -s -o /dev/null -w '%{http_code}\n' https://<HOME_DDNS>/lt-<token>/check --data 'language=en-GB&text=This is a tset.'` → `200`.
- Send the link privately (it is the password). Never commit it: it lives only in the gitignored `Traefik/traefik/dynamic/languagetool-token.yml`.
- Tests: `python3 Raspi/scripts/test_lt_token.py`.

### 2. Install the browser extension

| Browser | Official "LanguageTool" extension |
|---|---|
| Chrome, Brave, Vivaldi | https://chromewebstore.google.com/detail/oldceeleldhonbafppcapldpdifcinji |
| Firefox | https://addons.mozilla.org/firefox/addon/languagetool/ |
| Edge | https://microsoftedge.microsoft.com/addons/detail/hfjadhjooeceemgojogkhlppanjkbobc |

No LanguageTool account is needed; skip the sign-in and premium offers.

### 3. Extension settings (gear icon → Settings)

| Setting | Value | Why |
|---|---|---|
| Advanced settings → "Other server" | the personal link → **Save** | uses our server; the link is the login |
| Picky mode | on | extra style and punctuation checks (picky is per client, see below) |
| English variant | British | colour, organise |
| German variant | Swiss | no "ß" |
| "Prefer Oxford spelling" | off | Oxford means -ize; we want British -ise |

Everything else stays at its default: dictionaries and disabled rules are managed on the server. Other clients (VS Code, Obsidian, LibreOffice, LaTeX, CLI): `CLIENTS.md`.

---

## Layout

```
Raspi/            Pi-specific compose (public via Traefik + Cloudflared)
MacOS/            Mac-specific compose (loopback :8010 only)
shared/           customization — identical on Pi & Mac, synced via git
├── bin/lt-entrypoint.sh       wrapper: spelling + rules + disabled-rules
├── config/disabled-rules.txt  the global kill-switch (editable block)
├── rules/de/de-CH/grammar.xml  custom Swiss German rules (variant-scoped)
├── rules/en/en-GB/grammar.xml  custom British English rules
└── spelling/<region>/spelling.txt  words accepted as correctly spelled
Vale/             the house-style layer (runs on the client)
├── .vale.ini
├── styles/HouseStyle/   British English style + spelling
├── styles/Helvetia/     Swiss German style (no spelling)
└── download-dicts.sh    fetch en_GB + de_CH_frami Hunspell dicts
```

`shared/` is mounted **read-only**; the entrypoint copies it into the
container's own LT files at start, so the host tree is never written to.

---

## Run / update

```bash
# Pi
docker compose -f Raspi/docker-compose.yaml up -d
# Mac
docker compose -f MacOS/docker-compose.yaml up -d

# After editing anything in shared/ : re-apply by recreating (a plain restart repeats the settings in config.properties)
docker compose -f Raspi/docker-compose.yaml up -d --force-recreate

# Verify everything (17 assertions; exits non-zero on any failure)
bash Raspi/scripts/test.sh
```

Both machines pull the `HomeLab-FastPi` git repo; there is **no
auto-sync**. After a change: `git pull` on each machine, then recreate (`up -d --force-recreate`).

To update LanguageTool: bump the pinned tag (`erikvl87/languagetool:6.8` → newer)
in `Raspi/Dockerfile` (`FROM`) and `MacOS/docker-compose.yaml`, then on the Pi
`docker compose -f Raspi/docker-compose.yaml up -d --build`, then run `test.sh`.
Tags: <https://hub.docker.com/r/erikvl87/languagetool/tags>. Never `:latest`.

**Rebuild** (`languagetool-local`, FROM the pinned tag): the same `up -d --build` after Cup shows a newer `erikvl87/languagetool` tag. Within the tag the weekly `rebuild-local` (Fri, `Server/4-Security-Monitoring/auto-updates.md` "Local builds") does the no-cache rebuild, `test.sh` (post-update check) and the rollback.

The thin image also runs `apk upgrade` at build (Alpine curl/openssl/ca-certificates fixes the upstream tag lacks). Docker caches that layer, so new Alpine patches need a build without cache:
`docker compose -f Raspi/docker-compose.yaml build --pull --no-cache && docker compose -f Raspi/docker-compose.yaml up -d`, then `test.sh`.
Last no-cache rebuild: 2026-11-01 (openjdk17 17.0.20 → 17.0.21 fixes; rollback image `rollback.invalid/languagetool-local:2026-11-01-languagetool`).

The Pi runs a thin local image (`languagetool-local`, see `Raspi/Dockerfile`) as a
dedicated uid 65038: the upstream image's uid 100 is the host's `messagebus` (D-Bus)
user. The Dockerfile only chowns the files `lt-entrypoint.sh` and `start.sh` write at
start; if a new upstream version moves them, `docker logs languagetool` shows
`Permission denied` and the list there needs updating.

### Latency metric (Grafana "LanguageTool — usage watch")

| Series | Meaning |
|---|---|
| p95 / p99 answered | checks LanguageTool answered: Traefik's histogram of the `languagetool-token-*` routers without HTTP 499. Recording rule `languagetool:answered_request_duration_seconds_bucket:rate5m` (`grafana/prometheus/rules/languagetool.yml`, test `prometheus/tests/languagetool_test.yml`), data from 2026-12-01 |
| p95 all (dashed) | incl. cancelled checks, for comparison and older history |
| HTTP 499 (response codes panel) | the browser extension cancels a running check when the user types on; those sat at 1-5 s and pushed p95 from 0.29 s to 1.15 s (2026-11-30) |

Buckets are 0.1, 0.3, 1.2, 5 s, so a quantile is interpolated within its bucket.

### Pipeline pool debug log

**Debug log on since 2026-12-08 (restarted: the first file went with the recreate on 2026-12-04, after which a `--` inside an XML comment made logback reject the file), read and switch off by 2026-12-15** (Due-Dates reminder `languagetool-pool-log`). Purpose: size `maxPipelinePoolSize` from real hits, misses and rebuilds.

| What | Value |
|---|---|
| Logger | `org.languagetool.server.PipelinePool` at DEBUG (`Raspi/config/logback.xml`, appender `POOL`) |
| File | `/tmp/pool-debug.log` in the container (container disk, not RAM), rolled to `pool-debug.1-5.log`: at most 6 x 10 MB disk space, ~400 bytes a line, 2 lines per check (~6 MB a day) |
| Hit | `Fetching pipeline took 0-5ms` |
| Miss / rebuild | `Fetching pipeline took` seconds (2-11 s seen), `pool has N active, M idle`; INFO `Pipeline pool capacity reached` |
| Pool key | `lang`, `query`, `user` in each line: a different value is a separate pipeline |
| RAM | logging adds none measurable (anon heap, not the log); RAM 911 MiB before (15 h uptime), ~1.3 GiB right after a restart while all 5 pipelines warm up, same as before |

```bash
# fastpi, ~/Projects/Docker/LanguageTool: misses (fetch >= 1 s) per language
docker exec languagetool sh -c 'cat /tmp/pool-debug.*log /tmp/pool-debug.log 2>/dev/null' | grep -E 'took [0-9]{4,}ms' | grep -o 'lang=[^,]*' | sort | uniq -c
```

The file survives a `restart`, not a recreate (`up -d`). Switch off: delete the `POOL` appender and the `PipelinePool` logger from `logback.xml`, drop `lt.pool-debug-log` from `_global/post-update.d/Raspi.sh` and the CUSTOMIZATIONS row, then `docker compose -f Raspi/docker-compose.yaml up -d --force-recreate`.

### CVE status (checked 2026-10-21)

6.8 is the newest `erikvl87/languagetool` tag (identical digest to
`latest`) and the newest upstream LanguageTool release — **there is no
7.x**. Trivy flags 3 fixable CRITICALs, all in bundled Java libraries,
none in LanguageTool code:

| CVE | Library | Fixed in |
|-----|---------|----------|
| CVE-2026-75595 | netty-handler 4.2.5 | 4.1.137 / 4.2.17 — TLS SNI routing bypass |
| CVE-2026-40682 | opennlp-tools 1.9.4 | 1.9.5 — dictionary-parsing XXE |
| CVE-2026-42027 | opennlp-tools 1.9.4 | 1.9.5 — model-manifest class loading |

They clear only when a future image rebuilds LT against the patched
libraries; none is reachable through `/v2/check` (the netty path is the
unused gRPC remote-rules client; the OpenNLP CVEs need attacker-supplied
dictionary/model files, not request text). Hold on 6.8 until a newer tag
ships — no custom image.

---

## Picky mode is set PER CLIENT (not on the server)

LanguageTool's `level=picky` is a **per-request** parameter — it cannot
be forced server-side (verified against the LT source). Turn it on in
each client:

* **Browser extension** — Settings → toggle *Picky Mode*.
* **CLI / scripts** — add `--data-urlencode 'level=picky'`.
* **VS Code / Obsidian** — set the picky/level option in the extension.

Picky adds opinionated style rules (higher recall, lower precision). This
setup embraces that and claws precision back via `disabled-rules.txt` —
so every finding still maps to a rule ID you can kill.

Client setup for each tool you listed is in `CLIENTS.md`.

---

## Adding your own spelling (Helvetisms, house terms)

`shared/spelling/de_CH/spelling.txt` and `.../en_GB/spelling.txt` — one
word per line. At container start these are appended to LT's **variant**
custom-spelling files (`spelling-de-CH.txt`, `spelling_en-GB.txt`), so a
word added for de-CH is accepted only for de-CH. Compounds built from a
listed word are accepted too (add `Velo`, get `Veloweg` for free).

```bash
$EDITOR shared/spelling/de_CH/spelling.txt
git commit -am "spelling: add Bütschgi" && git push
# on each machine: git pull && docker compose … up -d --force-recreate
```

---

## Writing custom rules (XML primer)

Custom rules live in the **variant** grammar files:
`shared/rules/de/de-CH/grammar.xml` and `shared/rules/en/en-GB/grammar.xml`.
Each file is a *fragment*: the outer `<rules lang="…">` wrapper is
discarded at merge time; its inner `<category>/<rule>/<rulegroup>`
children are spliced into LT's built-in grammar for that variant. Keep
the wrapper so the file validates in an editor.

A rule is either **token-based** (`<pattern><token>…`) or
**raw-text** (`<regexp>…`). Skeleton:

```xml
<rule id="MY_RULE_ID" name="Human name">
  <pattern>
    <token inflected="yes">Fahrrad</token>          <!-- matches all forms -->
    <token regexp="yes">rot|blau</token>            <!-- regex alternation -->
  </pattern>
  <message>Prefer <suggestion>Velo</suggestion>.</message>
  <short>Helvetism</short>
  <example correction="Velo">Ein <marker>Fahrrad</marker>.</example> <!-- MUST match -->
  <example>Ein Velo.</example>                                        <!-- must NOT match -->
</rule>
```

Key elements: `<token>` (one word; attrs `inflected`, `regexp`,
`case_sensitive`), `<suggestion>` (the fix, shown to the user),
`<match no="N" regexp_match=… regexp_replace=…>` (transform a captured
token), `<marker>` (what gets underlined). Group related rules in a
`<rulegroup id="…">`; the reported rule ID is the group ID.

Three gotchas learned building this (all encoded in the working rules):

1. **LT's token regex rejects `\p{L}`** ("Illegal repetition"). Use
   `.*ß.*` instead of `\p{L}*ß\p{L}*`.
2. **Grouped numbers are multiple tokens.** `1,000,000` and `1.500,00`
   can't be matched by a single `<token>`. Use `<regexp>` (raw-text,
   `\1`-style back-references) like LT's own `ZAHL_PUNKT_KOMMA`.
3. **`<` inside a regexp** (e.g. lookbehind `(?<!…)`) must be written
   `(?&lt;!…)` — it's XML.

Full reference: <https://dev.languagetool.org/development-overview>.
After editing, recreate (`up -d --force-recreate`) and run `test.sh` — add an assertion there for
every new rule (a `must_fire` and, ideally, a `must_not_match`).

---

## Finding a rule ID and disabling it permanently

When LanguageTool suggests something wrong:

```bash
curl -s http://localhost:8010/v2/check \
  --data-urlencode 'language=de-CH' \
  --data-urlencode 'level=picky' \
  --data-urlencode 'text=YOUR SENTENCE THAT GOT THE WRONG SUGGESTION' \
| jq -r '.matches[] | "\(.rule.id)\t\(.rule.description)"'
```

Copy the rule ID (the part before the tab), add it as a line in
`shared/config/disabled-rules.txt`, commit, `git pull` + recreate on
each machine. The entrypoint compiles that file into the server's global
`disabledRuleIds`, so the rule never fires again — for any client, any
request. Re-run the curl to confirm it's gone.

Already disabled there (with rationale in the file): the whole
`OXFORD_SPELLING_*` family (it enforces -ize and flags correct British
-ise), and `ZAHL_PUNKT_KOMMA` (it suggests non-Swiss thousands
separators). See `disabled-rules.txt`.

---

## What's guaranteed OFF (no AI)

The self-hosted community image makes **zero** external calls. On top of
that this setup leaves every optional statistical/ML feature off:

* **n-grams** — not mounted (`langtool_languageModel` commented out).
  n-gram confusion rules are corpus-majority statistics, the opposite of
  precision-first. Re-enable via `scripts/download-ngrams.sh` + the
  commented compose lines if you ever want them.
* **word2vec / neural / `remoteRulesFile`** — never configured.
* Bundled `fastText` is language *detection* only (deterministic) and
  unused, since every client sends an explicit language.

---

## Backup

Everything except secrets and re-downloadables lives in the
`HomeLab-FastPi` git repo — that is the backup. N-grams
(`scripts/download-ngrams.sh`) and Hunspell dicts (`Vale/download-dicts.sh`)
are re-downloadable and gitignored. The image tag is pinned, so a rebuild
is byte-identical.
Access tokens (one per person and device): `Traefik/traefik/dynamic/languagetool-token.yml` (gitignored). Basic-auth was retired with the move to the home DDNS name (2026-08-24).
