#!/usr/bin/env python3
"""Writes a web page for each rule from `docs/rules.md`, and the sitemap.

    python3 scripts/rule_pages.py            write them
    python3 scripts/rule_pages.py --check    fail if one is out of date
"""

import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
URL = "https://krshs90.github.io/rattle-guard/"
REPO = "https://github.com/Krshs90/rattle-guard"
INDEX = (SITE / "index.html").read_text(encoding="utf-8")

# The theme script runs only if it is the one that the page's policy names.
THEME = re.search(r"<script>\n.*?</script>", INDEX, re.S)[0]
POLICY = re.search(r'<meta http-equiv="Content-Security-Policy".*?/>', INDEX)[0]

SEVERITIES = {"CRITICAL": "crit", "HIGH": "high", "MEDIUM": "warn", "LOW": "clean", "INFO": "clean"}


def inline(text: str) -> str:
    """Code, bold and links. Everything else is text."""
    out = []
    for part in re.split(r"(`[^`]+`)", text):
        if len(part) > 2 and part.startswith("`"):
            out.append(f"<code>{html.escape(part[1:-1])}</code>")
            continue
        part = html.escape(part, quote=False)
        part = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", part)
        out.append(part)
    joined = "".join(out)

    def link(m: re.Match) -> str:
        to = m[2] if m[2].startswith("https://") else f"{REPO}/blob/main/docs/{m[2]}"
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
            out.append("<ul>" + "".join(f"<li>{inline(i)}</li>" for i in items) + "</ul>")
        else:
            out.append(f"<p>{inline(block)}</p>")
    return "\n        ".join(out)


def page(title: str, description: str, path: str, content: str) -> str:
    up = "../" * (path.count("/"))
    return f"""<!DOCTYPE html>
<!-- Written by scripts/rule_pages.py from docs/rules.md. -->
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
  <meta property="og:image" content="{URL}og-image.png" />
  <meta name="twitter:card" content="summary_large_image" />
  <link rel="icon" type="image/png" href="{up}logo.png" />
  <link rel="stylesheet" href="{up}styles.css" />
</head>
<body>
  <main class="container rule-page">
    <nav class="rule-crumbs" aria-label="Where you are">
      <a href="{up}">rattle-guard</a> <span aria-hidden="true">/</span>
      {f'<a href="{up}rules/">Rules</a>' if path != 'rules/' else 'Rules'}
    </nav>
    {content}
  </main>
  <footer class="footer">
    <div class="container footer-inner">
      <span><strong>rattle-guard</strong> &middot; MIT &middot; not made by Anthropic.</span>
      <span>It reads text and proves nothing. A person still has to read the contracts.</span>
    </div>
  </footer>
</body>
</html>
"""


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
    places = ["", "?tab=lab", "?tab=reports", "rules/"] + [f"rules/{r['id'].lower()}/" for r in rules]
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
    print(f"{len(pages()) - 2} rule pages")
    return 0


if __name__ == "__main__":
    sys.exit(main())
