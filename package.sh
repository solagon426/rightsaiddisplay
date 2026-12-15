#!/bin/sh
# Builds both versions and packs them into package/.
# Needs cargo-zigbuild and zig for the Windows build.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.local/zig:$HOME/.cargo/bin:$PATH"
# Keep the home directory of the builder out of the binaries
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
cargo test --release
cargo build --release
cargo zigbuild --release --target x86_64-pc-windows-gnu
python3 - <<'P'
import json, pathlib, subprocess, tarfile, zipfile

target = pathlib.Path("package")
target.mkdir(exist_ok=True)

# License texts of everything that ends up in the binaries
def crates(platform):
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", platform]))
    used, todo = set(), [meta["resolve"]["root"]]
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    while todo:
        i = todo.pop()
        if i not in used:
            used.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return [p for p in meta["packages"] if p["id"] in used and p["source"]]

def licenses(platform):
    parts = ["RightDisplay itself: GPL-3.0-or-later, see LICENSE. It contains the following components.\n"]
    for p in sorted(crates(platform), key=lambda p: p["name"]):
        parts.append(f"{'=' * 78}\n{p['name']} {p['version']} - {p['license']}\n{p.get('repository') or ''}\n")
        root = pathlib.Path(p["manifest_path"]).parent
        texts = [f for f in sorted(root.rglob("*")) if f.is_file() and f.suffix in ("", ".txt", ".md")
                 and any(w in f.name.upper() for w in ("LICENSE", "LICENCE", "COPYING", "NOTICE", "OFL", "UFL"))]
        parts += [f.read_text(errors="replace") for f in texts]
    return "\n".join(parts)

def lic(platform, name):
    f = target / name
    f.write_text(licenses(platform))
    return f

linux = lic("x86_64-unknown-linux-gnu", "THIRD-PARTY-LICENSES-linux.txt")
windows = lic("x86_64-pc-windows-gnu", "THIRD-PARTY-LICENSES-windows.txt")
with tarfile.open(target / "RightDisplay-Linux.tar.gz", "w:gz") as t:
    for f in ["target/release/rightdisplay", *sorted(pathlib.Path("linux").iterdir()), "README.md", "LICENSE"]:
        t.add(f, "RightDisplay/" + pathlib.Path(f).name)
    t.add(linux, "RightDisplay/THIRD-PARTY-LICENSES.txt")
with zipfile.ZipFile(target / "RightDisplay-Windows.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for f in ["target/x86_64-pc-windows-gnu/release/rightdisplay.exe", "windows/install.cmd",
              "windows/install.ps1", "README.md", "LICENSE"]:
        z.write(f, "RightDisplay/" + pathlib.Path(f).name)
    z.write("windows/module/README.md", "RightDisplay/PawnIO-modules/README.md")
    z.write("windows/module/COPYING", "RightDisplay/PawnIO-modules/COPYING")
    z.write(windows, "RightDisplay/THIRD-PARTY-LICENSES.txt")
P
ls -lh package
