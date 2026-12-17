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
import hashlib, json, pathlib, subprocess, tarfile, tomllib, zipfile

target = pathlib.Path("package")
target.mkdir(exist_ok=True)
for old in target.iterdir():
    old.unlink()
version = tomllib.loads(pathlib.Path("Cargo.toml").read_text())["package"]["version"]
tar_name = f"RightSaidDisplay-{version}-linux-x86_64.tar.gz"
zip_name = f"RightSaidDisplay-{version}-windows-x64.zip"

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
    parts = ["RightSaidDisplay itself: GPL-3.0-or-later, see LICENSE. It contains the following components.\n"]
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
with tarfile.open(target / tar_name, "w:gz") as t:
    for f in ["target/release/rightsaiddisplay", *sorted(pathlib.Path("linux").iterdir()), "README.md", "LICENSE"]:
        t.add(f, "RightSaidDisplay/" + pathlib.Path(f).name)
    t.add(linux, "RightSaidDisplay/THIRD-PARTY-LICENSES.txt")
with zipfile.ZipFile(target / zip_name, "w", zipfile.ZIP_DEFLATED) as z:
    for f in ["target/x86_64-pc-windows-gnu/release/rightsaiddisplay.exe", "windows/install.cmd",
              "windows/update.ps1", "windows/uninstall.ps1", "README.md", "LICENSE"]:
        z.write(f, "RightSaidDisplay/" + pathlib.Path(f).name)
    # The installer writes the version into the entry under "Installed apps"
    installer = pathlib.Path("windows/install.ps1").read_bytes()
    marker = b'$version = "dev"'
    assert installer.count(marker) == 1, "version line missing in install.ps1"
    z.writestr("RightSaidDisplay/install.ps1", installer.replace(marker, f'$version = "{version}"'.encode()))
    z.write("windows/module/README.md", "RightSaidDisplay/PawnIO-modules/README.md")
    z.write("windows/module/COPYING", "RightSaidDisplay/PawnIO-modules/COPYING")
    z.write(windows, "RightSaidDisplay/THIRD-PARTY-LICENSES.txt")
for f in (linux, windows):
    f.unlink()
sums = "".join(f"{hashlib.sha256((target / n).read_bytes()).hexdigest()}  {n}\n" for n in (tar_name, zip_name))
(target / "SHA256SUMS.txt").write_text(sums)
P
ls -lh package
