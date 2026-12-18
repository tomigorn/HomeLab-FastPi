"""Feature events from a repo roadmap's git history: a feature line (list `- 🔨 Name …` or table `| Name … | 🔨 … |`) that appears or changes status gives one event (date of that commit, status, name)."""
import re
import subprocess
from dataclasses import dataclass

STATUS = ("📋", "🔨", "✅", "⏸️", "🗑️")
LIST = re.compile(r"^- (📋|🔨|✅|⏸️?|🗑️?)\s+(.+)$")
TABLE = re.compile(r"^\|\s*([^|]+?)\s*\|\s*[^|]*?(📋|🔨|✅|⏸️?|🗑️?)")
CUT = re.compile(r"\s+→|\s+\(|\s*\[|,\s*20\d\d-\d\d-\d\d|\s*\|")


@dataclass
class Event:
    date: str
    status: str
    name: str


def norm_status(s):
    return {"⏸": "⏸️", "🗑": "🗑️"}.get(s, s)


def name_of(text):
    return CUT.split(text, 1)[0].strip().rstrip(":,;")


def lines_of(text):
    for line in text.splitlines():
        m = LIST.match(line)
        if m:
            yield norm_status(m.group(1)), name_of(m.group(2))
            continue
        m = TABLE.match(line)
        if m and not set(m.group(1)) <= set("-: ") and m.group(1).lower() != "feature":
            yield norm_status(m.group(2)), name_of(m.group(1))


def events(repo, path, ref="HEAD"):
    try:
        log = subprocess.run(["git", "-C", repo, "log", "--reverse", "--format=%H %cs", ref, "--", path], capture_output=True, text=True, check=True).stdout.split("\n")
    except (subprocess.CalledProcessError, FileNotFoundError, NotADirectoryError):
        return
    seen = {}
    for entry in filter(None, log):
        sha, date = entry.split()
        try:
            text = subprocess.run(["git", "-C", repo, "show", f"{sha}:{path}"], capture_output=True, text=True, check=True).stdout
        except subprocess.CalledProcessError:
            continue
        for status, name in lines_of(text):
            key = name.lower()
            if name and seen.get(key) != status:
                seen[key] = status
                yield Event(date, status, name)
