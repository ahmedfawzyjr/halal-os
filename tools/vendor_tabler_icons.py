#!/usr/bin/env python3
"""Vendors only the Tabler icons the web shell uses, so its icons work offline.

Run it after using a new ti-* class (needs: pip install fonttools brotli):
    npm pack @tabler/icons-webfont && tar xzf tabler-icons-webfont-*.tgz
    python3 tools/vendor_tabler_icons.py package
"""
import re
import shutil
import sys
from pathlib import Path

from fontTools import subset

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/icons/tabler"
SOURCES = ("index.css", *(f.name for pattern in ("*.html", "*.js") for f in ROOT.glob(pattern)))


def main(package: Path) -> None:
    css = (package / "dist/tabler-icons.css").read_text(encoding="utf-8")
    glyphs = dict(re.findall(r'\.ti-([a-z0-9-]+):before\s*\{\s*content:\s*"\\([0-9a-f]+)"', css))
    used = sorted({m for f in SOURCES
                   for m in re.findall(r"(?<![\w-])ti-([a-z0-9]+(?:-[a-z0-9]+)*)", (ROOT / f).read_text(encoding="utf-8"))})
    unknown = [u for u in used if u not in glyphs]
    if unknown:
        sys.exit(f"Not in Tabler: {', '.join(unknown)}")

    OUT.mkdir(parents=True, exist_ok=True)
    subset.main([str(package / "dist/fonts/tabler-icons.ttf"), "--flavor=woff2",
                 "--unicodes=" + ",".join(glyphs[u] for u in used), f"--output-file={OUT / 'tabler-icons.woff2'}"])
    rules = "\n".join(f'.ti-{u}:before{{content:"\\{glyphs[u]}"}}' for u in used)
    (OUT / "tabler-icons.css").write_text(
        "/* Tabler Icons (MIT), subset made by tools/vendor_tabler_icons.py */\n"
        '@font-face{font-family:"tabler-icons";font-weight:400;font-display:block;src:url("tabler-icons.woff2") format("woff2")}\n'
        '.ti{font-family:"tabler-icons"!important;speak:none;font-style:normal;font-weight:400;font-variant:normal;'
        "text-transform:none;line-height:1;-webkit-font-smoothing:antialiased;-moz-osx-font-smoothing:grayscale}\n"
        f"{rules}\n", encoding="utf-8")
    shutil.copy(package / "LICENSE", OUT / "LICENSE")
    print(f"Vendored {len(used)} icons")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
