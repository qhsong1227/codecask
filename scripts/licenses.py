#!/usr/bin/env python3
"""Writes src/licenses.json: the licences of what the packaged app contains.

Run it from the app's directory after `nsh check` (which writes .nsh/), when a
dependency changes. Where a crate lets one choose, Apache-2.0 is chosen: its
text is printed once. Every other text is printed as its crate ships it.
"""
import json
import pathlib
import re
import subprocess

TARGETS = {
    "aarch64-linux-android": "nsh-app-vault-native-android",
    "armv7-linux-androideabi": "nsh-app-vault-native-android",
    "aarch64-apple-ios": "nsh-app-vault-native-ios-app",
}
MANIFEST = ".nsh/rust-describe/Cargo.toml"
# Printed by hand below, or the app itself.
OWN = ("vault-native", "nsh-app-")
FIXED = "scripts/licenses-fixed.json"


def run(*args):
    return subprocess.run(["cargo", *args, "--manifest-path", MANIFEST], capture_output=True, text=True, check=True).stdout


used = set()
for target, package in TARGETS.items():
    out = run("tree", "-p", package, "-e", "normal", "--prefix", "none", "--target", target, "-f", "{p}")
    used |= {tuple(line.split()[:2]) for line in out.splitlines() if line}
packages = [p for p in json.loads(run("metadata", "--format-version", "1"))["packages"] if (p["name"], "v" + p["version"]) in used]


MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def texts(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|unlicense|notice|copyright)", f.name)]
    return {f.name: f.read_text(errors="replace").strip() for f in files}


# Folders that do not reach the app: tests, and a C library for the web only.
# zstd's COPYING is the GPL, the other choice beside its BSD LICENSE.
UNUSED = re.compile(r"(^|/)([\w-]*tests?|benches|examples|target|wasi-libc)/|(^|/)zstd/COPYING$")
APACHE_TEXT = re.compile(r"Apache License\s+Version 2\.0, January")


def bundled(package):
    """The licences of other projects' code inside a crate, such as QuickJS."""
    folder = pathlib.Path(package["manifest_path"]).parent
    found = {}
    for file in sorted(folder.rglob("*")):
        path = file.relative_to(folder).as_posix()
        if "/" not in path or file.suffix == ".rs" or UNUSED.search(path) or not file.is_file():
            continue
        if re.match(r"(?i)(licen[cs]e|copying|unlicense|notice|copyright)", file.name):
            text = file.read_text(errors="replace").strip()
            if not APACHE_TEXT.search(text):
                found[f"{file.parent.relative_to(folder).as_posix()} in {package['name']} {package['version']}"] = text
    return found


apache, others, missing = [], {}, []
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    name = package["name"]
    for part, text in bundled(package).items():
        others.setdefault(re.sub(r"\s+", " ", text), (text, []))[1].append(part)
    if name.startswith(OWN) or name.startswith("nsh-"):
        continue
    label = f"{name} {package['version']}"
    terms = package["license"] or ""
    files = texts(package)
    notices = [text for file, text in files.items() if re.match(r"(?i)(notice|copyright)", file)]
    choices = re.split(r"\s+OR\s+|\s*/\s*", terms) if " AND " not in terms else [terms]
    if "Apache-2.0" in choices:
        apache.append(label)
        keep = notices
    else:
        keep = [text for text in files.values() if not APACHE_TEXT.search(text)]
        if "Apache-2.0" in terms:
            apache.append(label)
        if not keep and terms != "Apache-2.0":
            # The same project's other crates may ship it.
            family = [q for q in packages if q["repository"] == package["repository"] and q["license"] == terms]
            keep = next((list(found.values()) for q in family if (found := texts(q))), [])
        if not keep and terms != "Apache-2.0":
            author = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in package["authors"]) or f"the {name} authors"
            assert terms == "MIT", f"{label} ships no text of {terms}"
            missing.append(label)
            keep = [f"MIT License\n\nCopyright (c) {author}\n\n{MIT}"]
    for text in keep:
        others.setdefault(re.sub(r"\s+", " ", text), (text, []))[1].append(label)

fixed = json.load(open(FIXED))
rows = fixed["first"]
rows.append({"name": "Rust crates under the Apache License 2.0", "text": ", ".join(apache)})
rows += [{"name": ", ".join(labels), "text": text} for text, labels in sorted(others.values(), key=lambda x: x[1][0])]
rows += fixed["last"]
json.dump(rows, open("src/licenses.json", "w"), ensure_ascii=False, indent=1)
print(f"{len(apache)} under Apache-2.0, {len(others)} other texts; no text shipped by: {', '.join(missing) or 'none'}")
