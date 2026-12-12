#!/usr/bin/env python3
"""Generate the Tauri updater feed (latest.json) from built artifacts.

Usage:
  python tools/make_latest_json.py --dist dist --version 1.1.3 \
      --base-url https://github.com/OWNER/REPO/releases/download/v1.1.3 \
      --out dist/latest.json

Scans the dist tree for updater assets and their `.sig` siblings,
classifies them by platform, and writes the standard Tauri updater
JSON. Windows prefers the NSIS setup over the MSI when both exist.
"""
import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path


def classify(name: str) -> str | None:
    n = name.lower()
    if n.endswith(".app.tar.gz"):
        # CI macOS runners are arm64; Tauri's tarball name carries no arch.
        return "darwin-x86_64" if "x86_64" in n or "intel" in n else "darwin-aarch64"
    if n.endswith(".appimage"):
        return "linux-x86_64"
    if n.endswith("setup.exe") or n.endswith(".msi"):
        return "windows-x86_64"
    if n.endswith(".deb") or n.endswith(".rpm") or n.endswith(".dmg"):
        return None  # installers, not updater payloads
    return None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dist", required=True)
    ap.add_argument("--version", required=True)
    ap.add_argument("--base-url", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--notes", default="")
    args = ap.parse_args()

    dist = Path(args.dist)
    base = args.base_url.rstrip("/")
    platforms: dict[str, dict] = {}
    # Preference order: NSIS exe beats MSI for windows-x86_64.
    candidates = []
    for sig in sorted(dist.rglob("*.sig")):
        asset = sig.with_suffix("")  # strip .sig -> asset path (handles .tar.gz.sig via name trim below)
        # Path.with_suffix removes only the last suffix; for file.app.tar.gz.sig
        # the asset is file.app.tar.gz, which with_suffix('') on '.sig' leaves
        # 'file.app.tar' — fix by trimming the literal '.sig' from the name.
        asset = sig.with_name(sig.name[: -len(".sig")])
        if not asset.exists():
            continue
        platform = classify(asset.name)
        if not platform:
            continue
        preference = 0 if (platform == "windows-x86_64" and asset.name.lower().endswith(".exe")) else 1
        candidates.append((platform, preference, asset, sig))
    for platform, _pref, asset, sig in sorted(candidates, key=lambda c: (c[0], c[1])):
        if platform in platforms:
            continue
        platforms[platform] = {
            "signature": sig.read_text(encoding="utf-8").strip(),
            "url": f"{base}/{asset.name}",
        }
    if not platforms:
        print("No signed updater assets found under", dist, file=sys.stderr)
        return 1
    feed = {
        "version": args.version,
        "notes": args.notes,
        "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": platforms,
    }
    out = Path(args.out)
    out.write_text(json.dumps(feed, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {out} with platforms: {', '.join(sorted(platforms))}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
