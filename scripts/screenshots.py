#!/usr/bin/env python3
"""Crop / composite the raw screenshots from scripts/screenshots.mjs into the
final README tour images.

Usage: python3 scripts/screenshots.py <raw-dir> <out-dir>
"""
import sys
from pathlib import Path
from PIL import Image

raw = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/shots-raw")
out = Path(sys.argv[2] if len(sys.argv) > 2 else "docs/brands")
out.mkdir(parents=True, exist_ok=True)


def load(name):
    return Image.open(raw / f"{name}.png").convert("RGB")


def save(img, name, max_w=None):
    if max_w and img.width > max_w:
        h = round(img.height * max_w / img.width)
        img = img.resize((max_w, h), Image.LANCZOS)
    p = out / f"{name}.png"
    img.save(p, optimize=True)
    print(f"{p} {img.size} {p.stat().st_size // 1024} KB")


# 1:1 copies
for src, dst in [
    ("launcher", "shot-launcher"),
    ("launcher-vpn", "shot-vpn-launcher"),
    ("launcher-settings", "shot-settings-launcher"),
    ("newtab", "shot-newtab"),
    ("favorites", "shot-favorites"),
    ("newtab-dark", "shot-newtab-dark"),
    ("history", "shot-history"),
    ("vault", "shot-vault"),
    ("dock", "shot-vpn-dock"),
    ("subscription", "shot-subscription"),
    ("chrome", "shot-chrome-top"),
]:
    save(load(src), dst)

# the "whole window is the jar" shot: chrome strip on top of the start page
chrome = load("chrome")
page = load("newtab")
comp = Image.new("RGB", (chrome.width, chrome.height + page.height), (10, 13, 19))
comp.paste(chrome, (0, 0))
comp.paste(page, (0, chrome.height))
save(comp, "shot-browser-full")
