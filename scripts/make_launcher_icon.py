#!/usr/bin/env python3
"""Derive the launcher icon assets from the README logo (docs/brands/launcher-logo.png).

Outputs
  assets/launcher_logo.png        128px PNG, embedded in the launcher page (base64)
  assets/icons/launcher.rgba      64x64 raw RGBA, the launcher WINDOW icon (tao)
  assets/icons/launcher.ico       16/32/48/256 ICO, the launcher EXE icon (build.rs)

Run from the repo root:  python3 scripts/make_launcher_icon.py
"""
from pathlib import Path
from PIL import Image

SRC = Path("docs/brands/launcher-logo.png")
ROOT = Path(__file__).resolve().parent.parent


def main() -> None:
    src = Image.open(ROOT / SRC).convert("RGBA")
    # trim the transparent margin so the icon fills its box
    bbox = src.split()[3].getbbox() or (0, 0, src.width, src.height)
    src = src.crop(bbox)
    # square it on a transparent canvas (keeps the aspect ratio)
    side = max(src.size)
    square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    square.paste(src, ((side - src.width) // 2, (side - src.height) // 2))

    (ROOT / "assets").mkdir(exist_ok=True)
    (ROOT / "assets/icons").mkdir(parents=True, exist_ok=True)

    page = square.resize((128, 128), Image.LANCZOS)
    page.save(ROOT / "assets/launcher_logo.png", optimize=True)

    win = square.resize((64, 64), Image.LANCZOS)
    (ROOT / "assets/icons/launcher.rgba").write_bytes(win.tobytes())

    ico = square.resize((256, 256), Image.LANCZOS)
    ico.save(
        ROOT / "assets/icons/launcher.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (256, 256)],
    )
    for f in ("assets/launcher_logo.png", "assets/icons/launcher.rgba", "assets/icons/launcher.ico"):
        print(f, (ROOT / f).stat().st_size, "bytes")


if __name__ == "__main__":
    main()
