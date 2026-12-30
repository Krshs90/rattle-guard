"""Puts a release's programs into an npm package and into Python wheels, and
writes the manifest for Scoop.

    python3 scripts/packages.py RELEASE_FOLDER OUTPUT_FOLDER

RELEASE_FOLDER has the archives of a release with their `.sha256` files. Nothing
is built here, so a package holds the very programs that the release has.
"""

import base64
import gzip
import hashlib
import io
import json
import re
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]

# The program in Linux's archives links to nothing, so it runs on any of them.
TARGETS = {
    "x86_64-unknown-linux-gnu": ("linux-x64", "manylinux_2_17_x86_64.manylinux2014_x86_64.musllinux_1_1_x86_64"),
    "aarch64-unknown-linux-gnu": ("linux-arm64", "manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_1_aarch64"),
    "aarch64-apple-darwin": ("darwin-arm64", "macosx_11_0_arm64"),
    "x86_64-apple-darwin": ("darwin-x64", "macosx_10_12_x86_64"),
    "x86_64-pc-windows-msvc": ("win32-x64", "win_amd64"),
}


def program(folder: Path, target: str) -> tuple[str, bytes]:
    """The name and content of a target's program, once its checksum fits."""
    is_windows = "windows" in target
    path = folder / f"rattle-guard-v{VERSION}-{target}.{'zip' if is_windows else 'tar.gz'}"
    data = path.read_bytes()
    wanted = Path(f"{path}.sha256").read_text(encoding="utf-8").split()[0].lower()
    if hashlib.sha256(data).hexdigest() != wanted:
        raise SystemExit(f"{path.name} doesn't fit its checksum")
    if is_windows:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            return "rattle-guard.exe", archive.read("rattle-guard.exe")
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        return "rattle-guard", archive.extractfile("./rattle-guard").read()


def npm(programs: dict[str, tuple[str, bytes]], out: Path) -> Path:
    source = ROOT / "packages/npm"
    manifest = json.loads((source / "package.json").read_text(encoding="utf-8"))
    if manifest["version"] != VERSION:
        raise SystemExit(f"packages/npm/package.json is at {manifest['version']}, not {VERSION}")
    files = {
        "package.json": ((source / "package.json").read_bytes(), 0o644),
        "bin/rattle-guard.js": ((source / "bin/rattle-guard.js").read_bytes(), 0o755),
        "README.md": ((ROOT / "packages/README.md").read_bytes(), 0o644),
        "LICENSE": ((ROOT / "LICENSE").read_bytes(), 0o644),
    }
    for target, (name, data) in programs.items():
        files[f"bin/{TARGETS[target][0]}/{name}"] = (data, 0o755)
    tar = io.BytesIO()
    with tarfile.open(fileobj=tar, mode="w", format=tarfile.USTAR_FORMAT) as archive:
        for name, (data, mode) in sorted(files.items()):
            info = tarfile.TarInfo(f"package/{name}")
            info.size, info.mode, info.mtime = len(data), mode, 499162500
            archive.addfile(info, io.BytesIO(data))
    path = out / f"rattle-guard-{VERSION}.tgz"
    path.write_bytes(gzip.compress(tar.getvalue(), 9, mtime=0))
    return path


def wheel(target: str, name: str, data: bytes, out: Path) -> Path:
    tags = TARGETS[target][1]
    info = f"rattle_guard-{VERSION}.dist-info"
    readme = (ROOT / "packages/README.md").read_text(encoding="utf-8")
    metadata = f"""Metadata-Version: 2.4
Name: rattle-guard
Version: {VERSION}
Summary: Finds Rattle contracts that say less than they seem to, and builds that skip proofs
Author: Krshs90
License-Expression: MIT
License-File: LICENSE
Keywords: rattle,antt,formal-verification,contracts,linter
Classifier: Environment :: Console
Classifier: Topic :: Software Development :: Quality Assurance
Project-URL: Homepage, https://proofgap.github.io/rattle-guard/
Project-URL: Source, https://github.com/ProofGap/rattle-guard
Requires-Python: >=3.8
Description-Content-Type: text/markdown

{readme}"""
    each = "".join(f"Tag: py3-none-{tag}\n" for tag in tags.split("."))
    files = {
        f"rattle_guard-{VERSION}.data/scripts/{name}": (data, 0o755),
        f"{info}/METADATA": (metadata.encode(), 0o644),
        f"{info}/WHEEL": (f"Wheel-Version: 1.0\nGenerator: rattle-guard\nRoot-Is-Purelib: false\n{each}".encode(), 0o644),
        f"{info}/licenses/LICENSE": ((ROOT / "LICENSE").read_bytes(), 0o644),
    }
    record = "".join(
        f"{path},sha256={base64.urlsafe_b64encode(hashlib.sha256(content).digest()).rstrip(b'=').decode()},{len(content)}\n"
        for path, (content, _) in files.items()
    )
    files[f"{info}/RECORD"] = (f"{record}{info}/RECORD,,\n".encode(), 0o644)
    path = out / f"rattle_guard-{VERSION}-py3-none-{tags}.whl"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for file, (content, mode) in files.items():
            entry = zipfile.ZipInfo(file, (1985, 10, 26, 8, 15, 0))
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.create_system = 3
            entry.external_attr = (0o100000 | mode) << 16
            archive.writestr(entry, content)
    return path


def scoop(folder: Path, out: Path) -> Path:
    """For Scoop on Windows, which takes a manifest from any address."""
    name = "rattle-guard-v{}-x86_64-pc-windows-msvc.zip"
    base = "https://github.com/ProofGap/rattle-guard/releases/download"
    checksum = (folder / f"{name.format(VERSION)}.sha256").read_text(encoding="utf-8").split()[0].lower()
    manifest = {
        "version": VERSION,
        "description": "Finds Rattle contracts that say less than they seem to, and builds that skip proofs",
        "homepage": "https://proofgap.github.io/rattle-guard/",
        "license": "MIT",
        "architecture": {"64bit": {"url": f"{base}/v{VERSION}/{name.format(VERSION)}", "hash": checksum}},
        "bin": "rattle-guard.exe",
        "checkver": {"github": "https://github.com/ProofGap/rattle-guard"},
        "autoupdate": {"architecture": {"64bit": {"url": f"{base}/v$version/{name.format('$version')}", "hash": {"url": "$url.sha256"}}}},
    }
    path = out / "rattle-guard.json"
    path.write_text(json.dumps(manifest, indent=4) + "\n", encoding="utf-8")
    return path


def main() -> None:
    folder, out = map(Path, sys.argv[1:3])
    out.mkdir(parents=True, exist_ok=True)
    programs = {target: program(folder, target) for target in TARGETS}
    made = [npm(programs, out), *(wheel(target, *found, out) for target, found in programs.items()), scoop(folder, out)]
    for path in made:
        print(f"{path.name}  {path.stat().st_size / 1e6:.2f} MB")


if __name__ == "__main__":
    main()
