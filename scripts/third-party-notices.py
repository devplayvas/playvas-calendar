#!/usr/bin/env python3
"""Writes the licenses of everything that PlayvasCalendar.exe and its installer contain.

Usage: python3 scripts/third-party-notices.py > THIRD-PARTY-NOTICES.txt
"""
import json, os, subprocess, sys

TARGET = "x86_64-pc-windows-msvc"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.stdout.reconfigure(encoding="utf-8")


def run(*command): return subprocess.check_output(command, cwd=ROOT, text=True, encoding="utf-8")
def read(*path): return open(os.path.join(ROOT, *path), encoding="utf-8-sig").read().strip()


def texts(folder):
    names = sorted(n for n in os.listdir(folder) if n.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE")) and os.path.isfile(os.path.join(folder, n)))
    return [open(os.path.join(folder, n), encoding="utf-8", errors="replace").read().strip() for n in names]


tree = run("cargo", "tree", "--locked", "-p", "playvas-calendar", "--target", TARGET, "-e", "normal", "--prefix", "none", "-f", "{p}")
used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
packages = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET))["packages"]
print("Playvas Calendar contains the following third-party components.\n")
bodies = {}
for p in sorted((p for p in packages if (p["name"], "v" + p["version"]) in used and p["source"]), key=lambda p: p["name"]):
    print(f"{p['name']} {p['version']} | {p['license']} | {p['repository'] or ''}" + (f" | {', '.join(p['authors'])}" if p["authors"] else ""))
    found = texts(os.path.dirname(p["manifest_path"]))
    if not found: raise SystemExit(f"{p['name']} comes without the text of its license")
    for body in found: bodies.setdefault(body, []).append(f"{p['name']} {p['version']}")
print("SQLite (compiled by libsqlite3-sys) | Public domain | https://sqlite.org/copyright.html")
bodies[read("assets", "fonts", "OFL.txt")] = ["Pretendard, and the letters for the name of the month"]
bodies[read("assets", "fonts", "NAMES.txt")] = ["Letters for the names of the typefaces"]
bodies[read("docs", "licenses", "nsis.txt")] = ["NSIS (installer)"]
for body, names in bodies.items(): print("\n" + "=" * 78 + "\n" + ", ".join(names) + "\n" + "-" * 78 + "\n" + body)
