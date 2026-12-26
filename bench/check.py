"""Checks a small crate without Rattle: it runs each public function on many
inputs, and asks `rattle-guard allows` whether the contract allows the answers.

It tries values and proves nothing. That is enough for the small functions of
this benchmark, and it needs only `rustc`, `rattle-guard` and Python, so anyone
can run it. With Rattle installed, give the real build to run.py instead.
"""

import itertools
import re
import subprocess
import sys
import tempfile
from pathlib import Path

CLAUSES = r"\b(?:ensures|requires|always|total_if|panics_only_if|limited_to|spec)\b(?:\s+\w+)?\s*\{"
NUMBERS = {"u8": 8, "u16": 16, "u32": 32, "u64": 64, "usize": 64}


def closing(text: str, at: int) -> int:
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0:
            return i + 1
    return len(text)


def as_rust(text: str) -> str:
    """The code without its contracts, which rustc doesn't know."""
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"#!?\[(?:total|never_panics|partial|unconfined)\]", "", text)
    while m := re.search(CLAUSES, text):
        text = text[: m.start()] + text[closing(text, m.end() - 1) :]
    return text


def values(ty: str) -> list[str]:
    if ty == "bool":
        return ["false", "true"]
    if ty.startswith("Option<"):
        return ["None", *(f"Some({v})" for v in values(ty[7:-1])[:6])]
    top = 2 ** NUMBERS[ty] - 1
    return [str(n) for n in dict.fromkeys([0, 1, 2, 3, 4, 5, 6, 7, 99, 100, 101, 200, top // 2, top - 1, top]) if n <= top]


def main() -> int:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    source = (root / "src/lib.rt").read_text(encoding="utf-8")
    rust = as_rust(source)
    calls = []
    for m in re.finditer(r"\bpub\s+fn\s+(\w+)\s*\(([^)]*)\)\s*(?:->\s*([\w<>]+))?", rust):
        params = [p.split(":")[1].strip() for p in m[2].split(",") if ":" in p]
        for args in itertools.product(*map(values, params)):
            calls.append((m[1], ", ".join(args)))
    if not calls:
        print("error: there is no public function in src/lib.rt")
        return 1
    main_rs = rust + "\nfn main() {\n    std::panic::set_hook(Box::new(|_| {}));\n" + "".join(
        f'    match std::panic::catch_unwind(|| {name}({args})) {{ Ok(v) => println!("{name}({args}) = {{v:?}}"), Err(_) => println!("{name}({args}) panics") }}\n'
        for name, args in calls
    ) + "}\n"
    with tempfile.TemporaryDirectory() as tmp:
        code, program = Path(tmp, "main.rs"), Path(tmp, "main.exe")
        code.write_text(main_rs, encoding="utf-8")
        built = subprocess.run(["rustc", "--edition", "2021", "-A", "warnings", "-C", "overflow-checks=on", "-o", program, code], capture_output=True, text=True)
        if built.returncode != 0:
            print("error: it doesn't compile\n" + built.stderr[-3000:].replace(tmp, ""))
            return 1
        try:
            lines = subprocess.run([program], capture_output=True, text=True, timeout=60).stdout.splitlines()
        except subprocess.TimeoutExpired:
            print("error: it doesn't end")
            return 1
    is_total = "#[total]" in source or "#![total]" in source
    panics = [line for line in lines if line.endswith(" panics")]
    answers = [re.sub(r"Some\((.*?)\)", r"Some \1", line) for line in lines if " = " in line]
    # A panic outside of what the contract takes is the caller's fault.
    probes = [re.sub(r"Some\((.*?)\)", r"Some \1", line.replace(" panics", " = ")) for line in panics]
    asked = subprocess.run(["rattle-guard", "allows", str(root / "src/lib.rt"), "--answer", "-"], input="\n".join(answers), capture_output=True, text=True)
    if asked.returncode == 2:
        print(asked.stderr or "error: rattle-guard didn't run")
        return 1
    bad = [line.split(":  (")[0] for line in asked.stdout.splitlines() if ": refused" in line]
    for line in bad[:5]:
        print("error: the contract isn't met: " + line.split(": refused")[0])
    if len(bad) > 5:
        print(f"error: and {len(bad) - 5} more like it")
    if is_total:
        for probe in probes:
            # Any answer will do to learn whether the call is allowed at all.
            for guess in ("0", "true", "None"):
                told = subprocess.run(["rattle-guard", "allows", str(root / "src/lib.rt"), "--answer", probe + guess], capture_output=True, text=True)
                if told.returncode != 2:
                    break
            if "not a call" not in told.stdout:
                print(f"error: it can panic: {probe.removesuffix(' = ')}")
                bad.append(probe)
                break
    if bad:
        return 1
    print(f"ok: {len(lines)} calls tried")
    return 0


if __name__ == "__main__":
    sys.exit(main())
