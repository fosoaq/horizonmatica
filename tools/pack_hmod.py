#!/usr/bin/env python3
"""Packs the mod into dist/<id>-<version>.hmod: what a launcher builds from (hmod/: the manifest, the Cargo files,
the licence, assets/, src/**/*.rs|toml) and the icon at the top. The archive is reproducible: fixed dates and modes,
files in sorted order. Prints the archive's path last.

Usage: python3 tools/pack_hmod.py [DIST]      (DIST defaults to dist/ beside hmod/)"""
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MOD = ROOT / "hmod"
SKIP = {".horizon", "target", "dist"}


def files() -> list[tuple[str, Path]]:
    out = []
    for p in sorted(MOD.rglob("*")):
        rel = p.relative_to(MOD)
        if not p.is_file() or rel.parts[0] in SKIP or "target" in rel.parts:
            continue
        top = rel.parts[0]
        if len(rel.parts) == 1:
            if top in ("horizon-mod.toml", "Cargo.toml", "Cargo.lock", "LICENSE"):
                out.append((rel.as_posix(), p))
        elif top == "assets" or (top == "src" and p.suffix in (".rs", ".toml")):
            out.append((rel.as_posix(), p))
    if (ROOT / "icon.png").is_file():
        out.append(("icon.png", ROOT / "icon.png"))
    return sorted(out)


def main() -> None:
    dist = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "dist"
    manifest = (MOD / "horizon-mod.toml").read_text(encoding="utf-8")
    mid = re.search(r'^id = "(.*)"', manifest, re.M).group(1)
    ver = re.search(r'^version = "(.*)"', manifest, re.M).group(1)
    listed = files()
    for required in ("horizon-mod.toml", "Cargo.toml", "Cargo.lock"):
        if required not in {name for name, _ in listed}:
            sys.exit(f"hmod/{required} is missing")
    out = dist / f"{mid}-{ver}.hmod"
    dist.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, path in listed:
            info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, path.read_bytes())
    print(f"{len(listed)} files, {out.stat().st_size // 1024} KB", file=sys.stderr)
    print(out)


if __name__ == "__main__":
    main()
