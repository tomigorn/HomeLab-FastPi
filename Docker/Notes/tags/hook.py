"""MkDocs hook: a page without its own `tags:` front matter gets the tags of tags.conf (path, then words of its title); the Material tags plugin shows them."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import tags  # noqa: E402

RULES = None


def on_page_markdown(markdown, page, config, files):
    global RULES
    if RULES is None:
        RULES = tags.load()
    if page.meta.get("tags"):
        return markdown
    title = page.title or next((l[2:].strip() for l in markdown.splitlines() if l.startswith("# ")), "")
    found = tags.tags_for(RULES, path=page.file.src_uri, title=title)
    if found:
        page.meta["tags"] = found
    return markdown
