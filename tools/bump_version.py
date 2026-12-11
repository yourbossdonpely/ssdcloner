#!/usr/bin/env python3
"""Bump the SSD Cloner version everywhere it must stay in sync.

Usage:  python tools/bump_version.py 0.2.0
Updates: app/package.json, app/src-tauri/tauri.conf.json,
         app/src-tauri/Cargo.toml ([package] version).
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "app"


def bump_json(path: Path, version: str) -> None:
    data = json.loads(path.read_text(encoding="utf-8"))
    data["version"] = version
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"  {path.relative_to(ROOT)} -> {version}")


def bump_cargo(path: Path, version: str) -> None:
    text = path.read_text(encoding="utf-8")
    new, n = re.subn(r'(?m)^(\[package\].*?^version\s*=\s*")[^"]+(")',
                     rf"\g<1>{version}\g<2>", text, count=1, flags=re.S)
    if n != 1:
        raise SystemExit(f"Could not find [package] version in {path}")
    path.write_text(new, encoding="utf-8")
    print(f"  {path.relative_to(ROOT)} -> {version}")


def bump_app_tsx(version: str) -> None:
    path = APP / "src" / "App.tsx"
    text = path.read_text(encoding="utf-8")
    new, n = re.subn(r'const VERSION = "[^"]+";', f'const VERSION = "{version}";', text, count=1)
    if n != 1:
        raise SystemExit(f"Could not find VERSION constant in {path}")
    path.write_text(new, encoding="utf-8")
    print(f"  {path.relative_to(ROOT)} -> {version}")


def main() -> int:
    if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]):
        print(__doc__)
        return 2
    version = sys.argv[1]
    print(f"Bumping SSD Cloner to {version}:")
    bump_json(APP / "package.json", version)
    bump_json(APP / "src-tauri" / "tauri.conf.json", version)
    bump_cargo(APP / "src-tauri" / "Cargo.toml", version)
    bump_app_tsx(version)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
