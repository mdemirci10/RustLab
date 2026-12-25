#!/usr/bin/env python3
"""Write the licences of every crate built into the programs.

Usage: notices.py <target> <file>"""
import json, pathlib, subprocess, sys

target, out = sys.argv[1:]
out = open(out, "w", encoding="utf-8", newline="\n")

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
todo, seen = list(meta["workspace_members"]), set()
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

texts, users = {}, {}
for p in sorted((packages[i] for i in seen if i not in meta["workspace_members"]), key=lambda p: p["name"]):
    name = f'{p["name"]} {p["version"]}'
    print(f'{name}: {p["license"] or "see below"}  {p["repository"] or ""}'.rstrip(), file=out)
    root = pathlib.Path(p["manifest_path"]).parent
    for f in sorted(root.rglob("*")):
        if f.is_file() and f.suffix not in (".rs", ".py") and any(w in f.name.upper() for w in ("LICENSE", "LICENCE", "COPYING", "NOTICE", "OFL", "UFL")):
            t = f.read_text(encoding="utf-8", errors="replace").strip()
            key = " ".join(t.split())
            texts[key] = t
            users.setdefault(key, []).append(name)
for k, t in texts.items():
    print("\n" + "=" * 80 + "\n" + ", ".join(dict.fromkeys(users[k])) + "\n" + "=" * 80 + "\n\n" + t, file=out)
