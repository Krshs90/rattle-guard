#!/usr/bin/env python3
"""Writes a web page for each rule from `docs/rules.md` and for some of the other
docs, the sitemap, and `llms.txt` for AI assistants.

    python3 scripts/rule_pages.py            write them
    python3 scripts/rule_pages.py --check    fail if one is out of date
"""

import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
URL = "https://proofgap.github.io/rattle-guard/"
REPO = "https://github.com/ProofGap/rattle-guard"
INDEX = (SITE / "index.html").read_text(encoding="utf-8")

# The theme script runs only if it is the one that the page's policy names.
THEME = re.search(r"<script>\n.*?</script>", INDEX, re.S)[0]
POLICY = re.search(r'<meta http-equiv="Content-Security-Policy".*?/>', INDEX)[0]

SEVERITIES = {"CRITICAL": "crit", "HIGH": "high", "MEDIUM": "warn", "LOW": "clean", "INFO": "clean"}


# The docs that have a page of their own, with its title and description.
DOCS = {
    "learn": ("Learn Rattle security: 8 short lessons", "What a Rattle proof does and doesn't show, taught from zero in eight short lessons: weak contracts, traps, trust, builds and changes. Each has code to break, and an answer."),
    "golden": ("The golden set: contracts that let wrong Rattle code through", "Thirty Rattle contracts that look fine and accept wrong code, each confirmed by Rattle itself, with the fixed contract. Free to test your own tool or model on."),
    "attacks": ("We attacked Rattle: 87 ways to prove wrong code", "Eighty-seven contracts and thirteen builds that let wrong code pass Rattle's own compiler, each tried on it, with the rattle-guard rule that finds it and the ones that nothing finds."),
    "guide": ("How to use rattle-guard: guide", "Set up rattle-guard for Rattle on the command line, on GitHub, in VS Code and other editors, and for AI coding agents, with every command and setting."),
    "verify": ("Run Rattle proofs, and see what they prove", "rattle-guard verify runs a Rattle project's proofs with Bazel, checks that none was skipped, and says which proved functions have a contract that wrong code could keep too."),
    "checklist": ("Rattle security checklist", "What to check before you rely on a Rattle proof: is anything proved, by which compiler, what is taken on trust, and do the contracts say enough. With a rule for each step."),
    "questions": ("Questions about rattle-guard, and honest answers", "Why check contracts that are proved, how often rattle-guard is right, who judged that, what it gets wrong, and whether it is safe to run on code you don't trust."),
    "limits": ("What rattle-guard can and can't do", "What rattle-guard can tell you about a Rattle project, what it can't, and how it fits beside Rattle, AnTT and a code reviewer."),
    "threats": ("rattle-guard's threat model: Rattle security, attacked by its authors", "Who might want to fool a checker of Rattle proofs, how we attacked our own, what still gets through, and what it trusts."),
    "ci": ("Check Rattle contracts on GitLab, CircleCI and others", "Settings to copy that run rattle-guard on GitLab, CircleCI, Azure Pipelines, Bitbucket, Buildkite and Jenkins."),
    "editors": ("Check Rattle contracts in your editor", "Set up rattle-guard in VS Code, Neovim, Emacs, Helix, Zed, JetBrains IDEs and Sublime Text."),
    "comparison": ("rattle-guard next to 14 other Rattle checkers", "Changes to public Rattle projects, given to fifteen checkers: what each one catches, its false alarms, and what others catch that rattle-guard doesn't."),
    "audit": ("How often is a rattle-guard finding right?", "Audits by hand of what rattle-guard reports on public Rattle projects, with a call and a reason for every finding."),
    "versions": ("Every rattle-guard release, on the same test", "Every release of rattle-guard, run on the same cases and the same public Rattle code: what got better, and what got slower."),
}


def called(name: str) -> str:
    return "CI" if name == "ci" else name.capitalize()


def place(to: str, up: str) -> str:
    """Where a link in docs/ leads on the site, or on GitHub if it has no page."""
    if to.startswith("https://"):
        return to
    name, _, part = to.partition("#")
    anchor = f"#{part}" if part else ""
    if not name:
        return anchor
    if name == "rules.md":
        return f"{up}rules/{part}/" if re.fullmatch(r"rg\d+", part) else f"{REPO}/blob/main/docs/{to}"
    if name.removesuffix(".md") in DOCS and name.endswith(".md"):
        return f"{up}{name.removesuffix('.md')}/{anchor}"
    path = name.removeprefix("../") if name.startswith("../") else f"docs/{name}"
    return f"{REPO}/blob/main/{path}{anchor}"


def inline(text: str, up: str = "../../") -> str:
    """Code, bold and links. Everything else is text."""
    out, codes = [], []
    for part in re.split(r"(`[^`]+`)", text):
        if len(part) > 2 and part.startswith("`"):
            # Bold can have code in it, so that goes back in last.
            codes.append(f"<code>{html.escape(part[1:-1])}</code>")
            out.append(f"\x00{len(codes) - 1}\x00")
        else:
            out.append(html.escape(part, quote=False))
    joined = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", "".join(out))
    joined = re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m[1])], joined)

    def link(m: re.Match) -> str:
        to = place(m[2], up)
        return f'<a href="{html.escape(to)}">{m[1]}</a>'

    return re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link, joined)


def blocks(markdown: str) -> list[str]:
    """Paragraphs, lists and blocks of code, each on its own."""
    out: list[list[str]] = [[]]
    in_code = False
    for line in markdown.strip().split("\n"):
        is_fence = line.startswith("```")
        if (is_fence and not in_code) or (not line and not in_code):
            out.append([])
        if line or in_code:
            out[-1].append(line)
        if is_fence:
            if in_code:
                out.append([])
            in_code = not in_code
    return ["\n".join(b) for b in out if b]


def body(markdown: str) -> str:
    out: list[str] = []
    for block in blocks(markdown):
        if block.startswith("```"):
            code = "\n".join(block.split("\n")[1:-1])
            out.append(f'<pre class="rule-code" tabindex="0"><code>{html.escape(code)}</code></pre>')
        elif block.startswith("- "):
            items = block[2:].split("\n- ")
            out.append("<ul>" + "".join(f"<li>{inline(i.replace('[ ] ', '☐ ', 1))}</li>" for i in items) + "</ul>")
        else:
            out.append(f"<p>{inline(block)}</p>")
    return "\n        ".join(out)


def anchor_of(heading: str, seen: dict[str, int]) -> str:
    """The id that GitHub gives a heading."""
    text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", heading).lower()
    slug = re.sub(r"[^\w\- ]", "", text).replace(" ", "-")
    seen[slug] = seen.get(slug, -1) + 1
    return f"{slug}-{seen[slug]}" if seen[slug] else slug


def table(rows: list[str], up: str) -> str:
    def cells(row: str) -> list[str]:
        # A `|` in code or after a backslash is no border.
        held = re.sub(r"`[^`]*`", lambda m: m[0].replace("|", "\0"), row.replace("\\|", "\0"))
        return [c.strip().replace("\0", "|") for c in held.strip().strip("|").split("|")]

    head, rule, *rest = map(cells, rows)
    numeric = [r.endswith(":") and not r.startswith(":") for r in rule]
    mark = lambda i: ' class="is-num"' if i < len(numeric) and numeric[i] else ""
    line = lambda row, tag: "<tr>" + "".join(f"<{tag}{mark(i)}>{inline(c, up)}</{tag}>" for i, c in enumerate(row)) + "</tr>"
    return (
        '<div class="doc-table" tabindex="0"><table><thead>' + line(head, "th") + "</thead><tbody>"
        + "".join(line(row, "td") for row in rest) + "</tbody></table></div>"
    )


def picture(block: str, up: str) -> str:
    name = re.search(r'src="\.\./assets/([^"]+)"', block)[1]
    alt = re.search(r'alt="([^"]*)"', block)
    assert (SITE / name).exists(), f"site/{name} is missing"
    return f'<img src="{up}{name}" alt="{alt[1] if alt else ""}" loading="lazy" />'


def doc(name: str) -> str:
    """The page of one of DOCS."""
    title, description = DOCS[name]
    up, seen, out = "../", {}, []
    # A comment marks what another script writes.
    text = re.sub(r"<!--.*?-->\n", "", (ROOT / f"docs/{name}.md").read_text(encoding="utf-8"))
    for block in blocks(text):
        lines = block.split("\n")
        if m := re.fullmatch(r"(#{1,4}) (.+)", lines[0]):
            level = len(m[1])
            out.append(f'<h{level} id="{anchor_of(m[2], seen)}">{inline(m[2], up)}</h{level}>')
            lines = lines[1:]
            if not lines:
                continue
        if lines[0].startswith("```"):
            out.append(f'<pre class="rule-code" tabindex="0"><code>{html.escape(chr(10).join(lines[1:-1]))}</code></pre>')
        elif lines[0].startswith("|"):
            out.append(table(lines, up))
        elif lines[0].startswith("<img"):
            out.append(picture(block, up))
        elif lines[0].startswith("- "):
            items = re.split(r"\n- ", "\n".join(lines)[2:])
            out.append("<ul>" + "".join(f"<li>{inline(i.replace('[ ] ', '☐ ', 1), up)}</li>" for i in items) + "</ul>")
        elif re.match(r"\d+\. ", lines[0]):
            items = re.split(r"\n\d+\. ", re.sub(r"^\d+\. ", "", "\n".join(lines)))
            out.append("<ol>" + "".join(f"<li>{inline(i, up)}</li>" for i in items) + "</ol>")
        elif block == "</details>":
            out.append(block)
        elif m := re.fullmatch(r"<details>\n<summary>(.+)</summary>", block):
            out.append(f"<details><summary>{inline(m[1], up)}</summary>")
        else:
            assert not re.match(r"\s*<(?!/?(details|summary))", lines[0]), f"{name}: can't show {lines[0]}"
            out.append(f"<p>{inline(' '.join(lines), up)}</p>")
    body_text = "\n      ".join(out)
    return page(title, description, f"{name}/", f'<article class="doc-page rule-body">\n      {body_text}\n    </article>', called(name))


def llms(rules: list[dict]) -> str:
    """What an AI assistant has to know to answer about this tool. See llmstxt.org."""
    listed = "\n".join(f"- [{r['id']}: {r['title'].replace('`', '')}]({URL}rules/{r['id'].lower()}/): {plain(r['text'].split(chr(10) * 2)[0])}" for r in rules)
    return f"""# rattle-guard

> A free, open-source checker for Rattle, Anthropic's verified programming language, and for AnTT, its proof assistant. It finds contracts that say too little, builds that skip their proofs, and the wrong code that would still pass. It is not made by Anthropic.

A Rattle proof shows that code meets its contract, and not that the contract says enough. For example, `ensures {{ Sorted result }}` lets a sort return an empty list. rattle-guard finds such contracts, and `rattle-guard verify` runs Rattle's own proofs and says which proved functions have one. A scan alone reads files as text, so one with no findings is no proof.

Install it with `cargo install rattle-guard`. It is also on Homebrew, as a GitHub Action, as a Docker image (`ghcr.io/proofgap/rattle-guard`), as a VS Code extension (`krshs90.rattle-guard`), as plugins for Neovim and Emacs, as a language server, and as an MCP server for coding agents.

- `rattle-guard scan .` lists weak contracts and skipped proofs, with what to read first
- `rattle-guard verify . --run` has Rattle and AnTT check the proofs with Bazel, makes sure that none was skipped, and says what each one is worth
- `rattle-guard scan . --min-score 80 --min-covered 50` fails if contracts are unsound, or too few functions have one
- `rattle-guard scan . --diff main --new-only` lists only what a change adds or weakens
- `rattle-guard cheat .` writes the simplest wrong code that each contract would accept
- `rattle-guard passes .` lists the answers that a contract lets through
- `rattle-guard strength .` rates each contract by how many of 100 wrong answers it refuses
- `rattle-guard suggest .` offers a stronger contract, and `rattle-guard fix . --contracts` writes it into the code
- `rattle-guard scan . --prove` has AnTT prove what findings say about contracts
- `rattle-guard prove . --diff main` has AnTT prove that a rewritten contract isn't weaker
- `rattle-guard init --badge` sets up the check of each pull request on GitHub
- `rattle-guard mcp .` serves these checks to a coding agent, and `rattle-guard hook` stops one whose edit makes a contract promise less
- `rattle-guard history .` finds the commits that made a contract promise less
- `rattle-guard allows . --answer "larger(1, 2) = 2"` says if a contract allows an answer
- `rattle-guard review . --approve` writes down which contracts a person has read, so that a scan can say when one changes
- `rattle-guard deps . --map trust.html` draws what the proofs rest on

## Docs

""" + "\n".join(f"- [{called(name)}]({URL}{name}/): {d}" for name, (_, d) in DOCS.items()) + f"""
- [Source code]({REPO}): MIT license
- [Changes]({REPO}/blob/main/CHANGELOG.md): what each release added and fixed
- [Check a repository in the browser]({URL}?tab=auditor): nothing is installed
- [Fool the proof]({URL}play/): a short game that shows how a proved contract can accept wrong answers

## Rules

{listed}
"""


def page(title: str, description: str, path: str, content: str, crumb: str = "", image: str = "og-image.png", source: str = "docs/") -> str:
    up = "../" * (path.count("/"))
    return f"""<!DOCTYPE html>
<!-- Written by scripts/rule_pages.py from {source}. -->
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <meta name="color-scheme" content="light dark" />
  {THEME}
  {POLICY}
  <title>{html.escape(title)}</title>
  <meta name="description" content="{html.escape(description)}" />
  <link rel="canonical" href="{URL}{path}" />
  <meta property="og:type" content="article" />
  <meta property="og:site_name" content="rattle-guard" />
  <meta property="og:title" content="{html.escape(title)}" />
  <meta property="og:description" content="{html.escape(description)}" />
  <meta property="og:url" content="{URL}{path}" />
  <meta property="og:image" content="{URL}{image}" />
  <meta name="twitter:card" content="summary_large_image" />
  <link rel="icon" type="image/png" href="{up}logo.png" />
  <link rel="stylesheet" href="{up}styles.css" />
</head>
<body>
  <main class="container rule-page">
    <nav class="rule-crumbs" aria-label="Where you are">
      <a href="{up}">rattle-guard</a> <span aria-hidden="true">/</span>
      {crumb or (f'<a href="{up}rules/">Rules</a>' if path != 'rules/' else 'Rules')}
    </nav>
    {content}
  </main>
  <footer class="footer">
    <div class="container footer-inner">
      <span><strong>rattle-guard</strong> &middot; MIT &middot; not made by Anthropic.</span>
      <span>Rattle and AnTT do the proving. A person still has to read the contracts.</span>
    </div>
  </footer>
</body>
</html>
"""


GAME = "Rattle proves that code meets its contract. Play a fox that brings wrong answers past a golem that takes every contract at its word. A free pixel art game in the browser."


def game() -> str:
    content = f"""<article class="play">
      <h1>Fool the proof</h1>
      <p class="play-lead">A short puzzle game. A stone golem opens its door for every answer that fits the contract, even a wrong one. Find that wrong answer, room after room. In real code, the same gap lets a bug through with a proof on it.</p>
      <div id="play"><noscript><p>The game needs JavaScript. It runs in your browser and sends nothing.</p></noscript></div>
    </article>
    <script type="module" src="play.js"></script>"""
    return page("Fool the proof: a game about weak contracts", GAME, "play/", content, "Game", "play/card.png", "this script")


def plain(markdown: str) -> str:
    text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", markdown).replace("`", "").replace("**", "")
    text = " ".join(text.split())
    if len(text) <= 155:
        return text
    return text[:154].rsplit(" ", 1)[0].rstrip(",;:") + "…"


def pages() -> dict[str, str]:
    rules = []
    for m in re.finditer(
        r'<a id="rg\d+"></a>\n\n## `(RG\d+)` — (.+?) \(\*\*(\w+)\*\*\)\n\n(.*?)(?=\n---\n|\Z)',
        (ROOT / "docs/rules.md").read_text(encoding="utf-8"), re.S,
    ):
        rules.append({"id": m[1], "title": m[2], "severity": m[3], "text": m[4]})
    out = {}
    for i, r in enumerate(rules):
        rid, slug = r["id"], r["id"].lower()
        near = [("Before", rules[i - 1] if i else None), ("Next", rules[i + 1] if i + 1 < len(rules) else None)]
        links = "".join(
            f'<a href="../{n["id"].lower()}/"><span>{word}</span>{n["id"]} {inline(n["title"])}</a>' for word, n in near if n
        )
        first = r["text"].split("\n\n")[0]
        title = f"{rid}: {r['title'].replace('`', '')} in Rattle"
        content = f"""<article>
      <p class="eyebrow">{rid} <span class="rule-sev is-{SEVERITIES[r['severity']]}">{r['severity'].lower()}</span></p>
      <h1>{inline(r['title'])}</h1>
      <div class="rule-body">
        {body(r['text'])}
      </div>
      <aside class="rule-try">
        <h2>Check your code for it</h2>
        <pre class="rule-code" tabindex="0"><code>cargo install rattle-guard
rattle-guard scan .
rattle-guard explain {rid}</code></pre>
        <p>Or <a href="../../">check a public repository in your browser</a>. It is free, and nothing is installed.</p>
      </aside>
      <nav class="rule-near" aria-label="Other rules">{links}</nav>
    </article>"""
        out[f"rules/{slug}/index.html"] = page(title, plain(first), f"rules/{slug}/", content)
    listed = "".join(
        f'<li><a href="{r["id"].lower()}/"><span class="mono">{r["id"]}</span> {inline(r["title"])}</a>'
        f' <span class="rule-sev is-{SEVERITIES[r["severity"]]}">{r["severity"].lower()}</span>'
        f'<p>{inline(r["text"].split(chr(10) * 2)[0])}</p></li>' for r in rules
    )
    content = f"""<h1>What makes a Rattle contract weak</h1>
    <p class="hero-sub">A Rattle proof shows that code meets its contract. These {len(rules)} rules find contracts, specs and builds that promise less than they seem to.</p>
    <ul class="rule-list">{listed}</ul>"""
    out["rules/index.html"] = page(
        "Rattle contract mistakes: every rattle-guard rule",
        f"The {len(rules)} ways that a Rattle contract, spec or build can promise less than it seems to, each with an example and a fix.",
        "rules/", content,
    )
    for name in DOCS:
        out[f"{name}/index.html"] = doc(name)
    out["play/index.html"] = game()
    out["llms.txt"] = llms(rules)
    places = ["", *(f"{name}/" for name in DOCS), "play/", "rules/"] + [f"rules/{r['id'].lower()}/" for r in rules]
    out["sitemap.xml"] = (
        '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        + "".join(f"  <url><loc>{URL}{p}</loc></url>\n" for p in places)
        + "</urlset>\n"
    )
    return out


def main() -> int:
    stale = []
    for name, text in pages().items():
        path = SITE / name
        now = path.read_text(encoding="utf-8") if path.exists() else None
        if now == text:
            continue
        stale.append(name)
        if "--check" not in sys.argv:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8", newline="\n")
    if "--check" in sys.argv and stale:
        print(f"out of date: {', '.join(stale[:5])}. Run python3 scripts/rule_pages.py")
        return 1
    print(f"{len(pages()) - 3 - len(DOCS)} rule pages and {len(DOCS)} others")
    return 0


if __name__ == "__main__":
    sys.exit(main())
