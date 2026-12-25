# Security policy

## What this tool does with what it scans

`rattle-guard` reads `.rt`, `.antt`, Bazel and `*.verdict.axioms` files, and is meant to be safe on code that nobody has vetted:

- It never builds or runs what it scans, and makes no network calls.
- It doesn't follow symbolic links while it scans, and won't write a report through one.
- `--diff` and report paths run your own `git`, with the repository's hooks, filters, text conversion, file monitor and lazy fetches turned off.
- `rattle-guard mcp` reads files only inside the folder it was started for, writes nothing, and opens no port.
- Text from scanned files is escaped in terminal, Markdown, HTML, SARIF and GitHub output.

A settings file, `rattle-guard.toml`, is read from the scanned folder. It can turn rules off and leave files out, and each report says so. With `--diff`, a change to it is a finding.

## What counts as a vulnerability

- Scanned text that runs something, writes outside the files you named, or acts on a terminal, a browser or a CI log
- A small file that crashes the scanner or makes it hang
- A problem with the release archives, the install scripts, the action or the website

A contract that gets past a rule is a missed case, not a vulnerability. Please open a normal issue with a few lines that show it.

## Reporting

Open a private advisory from the repository's **Security** tab. Please don't open a public issue first.

## Rattle itself

Anthropic released Rattle as a research preview. `rattle-guard` doesn't replace its proof checking, or a person who reads the contracts.
