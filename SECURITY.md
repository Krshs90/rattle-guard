# Security policy

## What this tool does with what it scans

`rattle-guard` reads `.rt`, `.antt`, Bazel and `*.verdict.axioms` files, and is meant to be safe on code that nobody has vetted:

- It makes no network calls, and never builds or runs what it scans, with three exceptions. `mutate` runs the command that you give it, on a copy of the code. `verify --run` runs the project's own Bazel build, and `cheat --rattle --run` runs it on a copy that has wrong code added. Use them only on code that you trust, or in a container.
- `verify` and `cheat --rattle` take `bazel` from `--bazel` or an absolute folder on your PATH, never from the scanned folder, and skip the project's `tools/bazel`. The build gets only the environment variables that Bazel needs, so no tokens. Without `--run` it only prints what it would do.
- `prove` runs `antt` from `--antt`, `$ANTT` or an absolute folder on your PATH, never one from the scanned folder. It writes its claims in a new temporary folder, from what it parsed, and copies no text from the scanned files into them.
- It doesn't follow symbolic links while it scans, and won't write a report through one.
- `--diff` and report paths run your own `git`, with the repository's hooks, filters, text conversion, file monitor and lazy fetches turned off.
- `rattle-guard lsp` reads the files that the editor has open and the `specs/` and root files of their crates. It writes nothing, runs nothing and opens no port. A fix is an edit that it offers, and your editor makes it only if you pick it.
- `rattle-guard mcp` reads files only inside the folder it was started for, writes nothing, and opens no port.
- Text from scanned files is escaped in terminal, Markdown, HTML, SARIF and GitHub output.
- The action's pull request comment uses the job's own token. It only edits a comment that a bot wrote and that starts with its mark, and works without `pull_request_target`.
- The VS Code extension reads files through the editor. It starts a program only for its three commands, `prove`, `mutate` and `verify`, and only in a folder that you trust. It takes `rattle-guard` from your own settings or an absolute folder on your PATH, never from the open folder, and uses no shell. The rest also works in folders that you haven't trusted.
- `deps` reads outside the scanned folder only with `--outside` or `--external`. Then it reads the folders that `MODULE.bazel` names and what Bazel fetched.

A settings file, `rattle-guard.toml`, is read from the scanned folder, and so is `rattle-guard.reviewed`. Neither may be a link, and no error quotes what is in them. To use settings from somewhere else, name the file with `--config`. It can turn rules off and leave files out, and each report says so. With `--diff`, a change to it is a finding.

## What counts as a vulnerability

- Scanned text that runs something, writes outside the files you named, or acts on a terminal, a browser or a CI log
- A small file that crashes the scanner or makes it hang
- A problem with the release archives, the install scripts, the action or the website

A contract that gets past a rule is a missed case, not a vulnerability. Please open a normal issue with a few lines that show it.

## Reporting

Open a private advisory from the repository's **Security** tab. Please don't open a public issue first.

## Fixed

- **0.13.0: settings through a link.** Up to 0.12.0, `rattle-guard.toml` could be a symbolic link to a file outside of the project, and an error about a bad setting quoted a word or a value from it. So a project that someone else made could show an agent on `rattle-guard mcp`, or a CI log, a piece of a file that it shouldn't see. `rattle-guard.reviewed` was read through a link too, and its errors quoted nothing. It never wrote or ran anything this way. Found by [kantorcodes](https://github.com/kantorcodes) in a review for HOL Guard. Thank you!

## Rattle itself

Anthropic released Rattle as a research preview. `rattle-guard` doesn't replace its proof checking, or a person who reads the contracts.
