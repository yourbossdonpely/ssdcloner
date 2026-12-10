#!/usr/bin/env python3
"""Verify the dev machine can build SSD Cloner (Tauri 2 + React + Rust).

Usage:  python tools/check_env.py
Exit 0 = all required tools present. Missing optional items are warnings.
"""
import shutil
import subprocess
import sys


def version_of(cmd: list[str]) -> str | None:
    path = shutil.which(cmd[0])
    if not path:
        return None
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
        first = (out.stdout or out.stderr).strip().splitlines()
        return first[0].strip() if first else "found"
    except Exception as exc:  # pragma: no cover
        return f"found (version check failed: {exc})"


required = [
    ("Node.js >= 20", ["node", "--version"]),
    ("npm", ["npm", "--version"]),
    ("Rust cargo", ["cargo", "--version"]),
    ("rustc", ["rustc", "--version"]),
    ("Git", ["git", "--version"]),
]
optional = [
    ("Tauri CLI (via npx in app/)", ["npx", "--yes", "@tauri-apps/cli@^2", "--version"]),
    ("Docker (optional)", ["docker", "--version"]),
    ("GitHub CLI gh (optional, for releases)", ["gh", "--version"]),
]

failed = False
print("== Required ==")
for name, cmd in required:
    v = version_of(cmd)
    print(f"{'OK ' if v else 'MISSING'}  {name}: {v or 'not found'}")
    failed = failed or v is None

print("\n== Optional ==")
for name, cmd in optional:
    v = version_of(cmd)
    print(f"{'OK ' if v else '-- '}  {name}: {v or 'not found (non-blocking)'}")

if sys.platform == "win32":
    print("\nWindows: ensure WebView2 Runtime is installed (ships with Windows 11 / Evergreen).")
    print("Windows: MSVC Build Tools (C++ workload) are required for Rust MSVC target.")

print("\nRESULT:", "FAIL - install missing required tools" if failed else "OK - machine can build SSD Cloner")
sys.exit(1 if failed else 0)
