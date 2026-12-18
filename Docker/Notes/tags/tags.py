"""Broad tags from tags.conf: `tag | match | pattern`, match = path (glob on the notes page path), word (case-free regex on a title or feature name, whole words), repo (a feature's repo name). Conf order decides, at most MAX per entry."""
import fnmatch
import pathlib
import re

MAX = 3
CONF = pathlib.Path(__file__).resolve().parent / "tags.conf"


def parse(text):
    rules = []
    for n, line in enumerate(text.splitlines(), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        parts = [p.strip() for p in line.split("|", 2)]
        if len(parts) != 3 or not all(parts) or parts[1] not in ("path", "word", "repo"):
            raise ValueError(f"tags.conf line {n}: want 'tag | path|word|repo | pattern'")
        tag, kind, pattern = parts
        if kind == "word":
            try:
                pattern = re.compile(rf"\b(?:{pattern})\b", re.I)
            except re.error as e:
                raise ValueError(f"tags.conf line {n}: {e}") from None
        rules.append((tag, kind, pattern))
    return rules


def load(path=CONF):
    return parse(pathlib.Path(path).read_text())


def tags_for(rules, path=None, title=None, repo=None):
    out = []
    for tag, kind, pattern in rules:
        if tag in out:
            continue
        hit = (kind == "path" and path and fnmatch.fnmatch(path, pattern)) or (kind == "repo" and repo == pattern) or (kind == "word" and title and pattern.search(title))
        if hit:
            out.append(tag)
            if len(out) == MAX:
                break
    return out


def slug(tag):
    return re.sub(r"[^\w\s-]", "", tag.lower()).strip().replace(" ", "-")
