"""Check MUna's local Markdown links and shared agent configuration offline."""

import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
SKILLS = ROOT / ".agents/skills"
CLAUDE = ROOT / ".claude/skills"


def local_links(page):
    # Only inline links in prose. Design examples include illustrative paths.
    prose = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    for href in re.findall(r"\]\(([^)]+)\)", prose):
        link = urlsplit(href)
        if link.scheme or link.netloc:
            continue
        target = (page.parent / unquote(link.path)).resolve() if link.path else page
        if not target.is_relative_to(ROOT) or not target.exists():
            yield f"{page.relative_to(ROOT)}: missing local target {href}"
        elif link.fragment and target.suffix == ".md":
            headings = re.findall(r"^#+ (.+)$", target.read_text(encoding="utf-8"), re.M)
            anchors = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}
            if unquote(link.fragment) not in anchors:
                yield f"{page.relative_to(ROOT)}: missing heading {href}"


def check():
    if "@AGENTS.md" not in (ROOT / "CLAUDE.md").read_text().splitlines():
        yield "CLAUDE.md must import @AGENTS.md"
    index = (ROOT / "AGENTS.md").read_text()
    skills = {p.name for p in SKILLS.iterdir() if p.is_dir()}
    if not skills or skills != {p.name for p in CLAUDE.iterdir() if not p.name.startswith(".")}:
        yield "Codex and Claude Code need the same skill directories"

    for name in sorted(skills):
        folder = SKILLS / name
        alias = CLAUDE / name
        if not alias.is_symlink() or alias.readlink() != Path("../..") / folder.relative_to(ROOT):
            yield f"{name}: expected a relative Claude Code link to the shared skill"
        skill = folder / "SKILL.md"
        if not skill.is_file():
            yield f"{name}: missing SKILL.md"
            continue
        if f"({skill.relative_to(ROOT).as_posix()})" not in index:
            yield f"{name}: missing entry in AGENTS.md"
        # Check repository conventions without installing a YAML parser.
        sections = skill.read_text(encoding="utf-8").split("---\n", 2)
        if len(sections) != 3 or sections[0] or f"name: {name}" not in sections[1].splitlines():
            yield f"{name}: missing front matter or mismatched name"
        elif not re.search(r"^description: +\S", sections[1], re.M):
            yield f"{name}: missing description"
        yield from local_links(skill)

    for page in [*ROOT.glob("*.md"), *ROOT.glob("docs/**/*.md"), SKILLS / "ORIGINS.md"]:
        yield from local_links(page)


if __name__ == "__main__":
    errors = list(check())
    if errors:
        sys.exit("\n".join(errors))
    print("Local guide links and shared agent skills OK")
