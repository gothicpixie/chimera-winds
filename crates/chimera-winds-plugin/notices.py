#!/usr/bin/env python3
"""The licences of everything compiled into the plugin, for its bundles: the Rust crates it links
for a target (its normal dependencies, not build tools), and the SDKs clap-wrapper compiles in.

    python3 crates/chimera-winds-plugin/notices.py [target] > THIRD-PARTY-LICENSES.txt
"""
import json
import pathlib
import subprocess
import sys

NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")


def licence_files(folder):
    return sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(NAMES))


def main():
    cmd = ["cargo", "metadata", "--format-version", "1", "--locked"]
    if len(sys.argv) > 1:
        cmd += ["--filter-platform", sys.argv[1]]
    meta = json.loads(subprocess.check_output(cmd))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    ours = set(meta["workspace_members"])
    root = next(i for i in ours if packages[i]["name"] == "chimera-winds-plugin")

    linked, todo = set(), [root]
    while todo:
        i = todo.pop()
        if i in linked:
            continue
        linked.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

    print("Chimera Winds is MIT-licensed (LICENSE). It contains the software below, under these licences.\n")
    missing = []
    for i in sorted(linked - ours, key=lambda i: (packages[i]["name"], packages[i]["version"])):
        p = packages[i]
        folder = pathlib.Path(p["manifest_path"]).parent
        files = licence_files(folder)
        # a crate in a git repository's subfolder may keep its licence at the repository's top
        up = folder
        while not files and up.parent != up and not (up / ".git").exists():
            up = up.parent
            files = licence_files(up)
        print("=" * 100)
        print(f"{p['name']} {p['version']} ({p.get('license') or 'see below'})")
        if p.get("repository"):
            print(p["repository"])
        print("=" * 100)
        # 0.0.6 declares MIT and Steven Sheldon in Cargo.toml but omits
        # the text. Supply the MIT notice from his objc dependency.
        if not files and p["name"] == "malloc_buf" and p["version"] == "0.0.6":
            objc = next(packages[k] for k in linked if packages[k]["name"] == "objc")
            files = [pathlib.Path(objc["manifest_path"]).parent / "LICENSE.txt"]
        if not files:
            missing.append(p["name"])
            print(f"(no licence file shipped with the crate; its licence is {p.get('license')})\n")
        for f in files:
            print(f"--- {f.name}\n{f.read_text(errors='replace').strip()}\n")

        if p["name"] == "clap-wrapper":
            for f in sorted((folder / "external").rglob("*")):
                if f.is_file() and f.name.upper().startswith(NAMES):
                    print("=" * 100)
                    print(f"compiled in by clap-wrapper: {f.relative_to(folder)}")
                    print("=" * 100)
                    print(f.read_text(errors="replace").strip() + "\n")
    if missing:
        print(f"notices.py: no licence file for {', '.join(missing)}", file=sys.stderr)


main()
