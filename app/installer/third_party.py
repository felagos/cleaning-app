"""Writes THIRD-PARTY.txt: the notices of the libraries inside the executable.

Run it when the dependencies change: python app/installer/third_party.py
"""

import json
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).parent.parent


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


# Those that only take part in building it are not inside.
lines = run("cargo", "tree", "--locked", "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}").splitlines()
used = {tuple(line.split()[:2]) for line in lines if line.strip()}
texts, names = defaultdict(list), []
for p in json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]:
    if p["source"] is None or (p["name"], "v" + p["version"]) not in used:
        continue
    names.append(f"{p['name']} {p['version']} ({p['license']})")
    # Where a license can be chosen, it is MIT. Unicode is added to it.
    found = [f for f in sorted(Path(p["manifest_path"]).parent.iterdir()) if f.name.lower() in ("license-mit", "license-unicode")]
    if not found:
        raise SystemExit(f"{p['name']} has no known license file")
    for f in found:
        texts[f.read_text(encoding="utf-8").strip().replace("\r\n", "\n")].append(p["name"])

rust = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust/licenses/MIT.txt"
names.append("Rust standard library (MIT OR Apache-2.0)")
texts[rust.read_text(encoding="utf-8").strip()].append("Rust standard library, by The Rust Project Contributors")

parts = ["This application includes these libraries, under their own licenses:\n\n" + "\n".join(sorted(names))]
parts += [", ".join(sorted(who)) + "\n\n" + text for text, who in texts.items()]
rule = "\n\n" + "-" * 80 + "\n\n"
(ROOT / "THIRD-PARTY.txt").write_text(rule.join(parts) + "\n", encoding="utf-8", newline="\n")
print(f"THIRD-PARTY.txt: {len(names)} libraries, {len(texts)} notices")
