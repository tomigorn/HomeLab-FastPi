"""Recently changed: notes pages from the notes git history (first commit = new, later = updated) and features from the repo roadmaps (features.py), newest first, each with its tags (tags.conf).
Usage: recent.py NOTES_DIR  (ROADMAP_REPOS="name=path …" as in gen-pages.sh; writes the page to stdout)"""
import fnmatch
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import features  # noqa: E402
import tags  # noqa: E402

LIMIT = 40
NAME_MAX = 90
SKIP = ("working/*", "claude/reports/archive/*", "claude/roadmaps/*", "index.md", "*/index.md", "recent.md", "tags.md", "chapter-*", "claude/open-questions.md")
HEAD = "# Recently changed\n\nNewest first: notes pages (🆕 new, updated) and features from the repo roadmaps (📋 planned, 🔨 in progress, ⏸️ paused, ✅ done, 🗑️ dropped). Tags: [all tags](tags.md).\n\n| Date | Entry | Tags | |\n|---|---|---|---|\n"


def cell(text):
    return str(text).replace("|", "\\|")


def short(text):
    return text if len(text) <= NAME_MAX else text[:NAME_MAX - 1].rstrip() + "…"


def chips(found):
    return " ".join(f"[{t}](tags.md#tag:{tags.slug(t)}){{ .tag-chip }}" for t in found)


def title_of(path):
    try:
        for line in path.read_text().splitlines():
            if line.startswith("# "):
                return line[2:].strip()
    except OSError:
        pass
    return None


def pages(notes):
    """(last date, first date, path) per page still in docs/, from one pass over the history."""
    out = subprocess.run(["git", "-C", notes, "log", "--format=@%cs", "--name-status", "--", "docs"], capture_output=True, text=True).stdout
    last, first = {}, {}
    date = None
    for line in out.splitlines():
        if line.startswith("@"):
            date = line[1:]
            continue
        parts = line.split("\t")
        if len(parts) < 2:
            continue
        p = parts[-1]
        if not p.startswith("docs/") or not p.endswith(".md"):
            continue
        p = p[5:]
        last.setdefault(p, date)
        if parts[0].startswith("A") or parts[0].startswith("R"):
            first[p] = date
    for p, d in last.items():
        if any(fnmatch.fnmatch(p, g) for g in SKIP) or not pathlib.Path(notes, "docs", p).is_file():
            continue
        yield d, first.get(p), p


def render(notes, repos, rules, limit=LIMIT):
    rows = []
    for d, f, p in pages(notes):
        t = title_of(pathlib.Path(notes, "docs", p)) or p
        rows.append((d, f"| {d} | [{cell(t)}]({p}) | {chips(tags.tags_for(rules, path=p, title=t))} | {'🆕 new' if f == d else 'updated'} |"))
    for name, repo in repos:
        for e in features.events(repo, "docs/roadmap.md"):
            rows.append((e.date, f"| {e.date} | [{e.status} {cell(short(e.name))}](claude/roadmaps/{name}.md) | {chips(tags.tags_for(rules, repo=name, title=e.name))} | feature · {name} |"))
    rows.sort(key=lambda r: r[0], reverse=True)
    return HEAD + "".join(r[1] + "\n" for r in rows[:limit])


def main(argv, env):
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    repos = [tuple(e.split("=", 1)) for e in env.get("ROADMAP_REPOS", "").split() if "=" in e]
    sys.stdout.write(render(argv[0], repos, tags.load()))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))
