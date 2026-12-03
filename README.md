<div align="center">

<img src="docs/logo.png" width="160" alt="JarBrowser logo"/>

# 🫙 JarBrowser 3.4

**One exe = one browser.** A tiny, self-contained app in Rust that clones itself into as many isolated browsers as you want — each with its own cookies, sessions, saved passwords, search engine and jar color.

[![Release](https://img.shields.io/github/v/release/Daronely/JarBrowser?color=FFB020&label=download)](../../releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20·%20Linux-0078D4.svg)](#)

**JarBrowser is the launcher.** Every browser you create from it is a *separate exe* with its **own cookies, sessions and passwords** — log into 10 accounts on the same site, side by side.

</div>

---

## The launcher

A dark, app-style manager for your browsers — and it's *only* a launcher:

![launcher](docs/launcher.png)

- **Create new browser** — copies the exe with a random name + distinct jar color (the exe's actual icon changes too)
- **Double-click a card** (or hit **Launch**) to open that browser
- **✎ Edit** opens a slide-over panel per jar:
  - rename (moves the exe, its data folder & registry entry)
  - 16-color jar picker — the exe's Windows icon is re-stamped to the color you pick
  - delete, with confirm
- Live filter box, per-card stats (logins / sites), no browser chrome in the launcher — ever

## The browsers

Normal tabbed windows — nothing browser-related is crippled:

- Tab strip with favicon letters and close buttons · `Ctrl+T` new tab · `Ctrl+W` close · omnibox that decides **URL vs. search** (`Alt+←/→` for history)
- Back / Forward / Reload, keyboard-first navigation (`Ctrl+L` focus address bar)
- Chrome-style **password manager**: save bubble on login, DPAPI encryption (the same protection Chrome uses), autofill on revisit, paste detection, and a vault page with search / show / copy / delete
- New-tab start page with your engine one click away, plus quick access to passwords & site data
- Per-browser settings: search engine, clear **all** cookies, or per-site cookies from the Site Data page

| New tab | Passwords | Settings |
| --- | --- | --- |
| ![newtab](docs/newtab.png) | ![vault](docs/vault.png) | ![settings](docs/settings.png) |

The edit panel (rename + recolor + delete) slides in from the right:

![edit panel](docs/editpanel.png)

## Install

1. Download **`JarBrowser.exe`** from [Releases](../../releases/latest) — one file, ~5 MB, no installer.
2. Put it in any folder (e.g. `D:\JarBrowser\`) — it never cares where it lives.
3. Run it → **Create new browser** as many times as you like.

> **WebView2 Runtime** is required (preinstalled on Windows 10/11). Missing? Grab the [official installer](https://developer.microsoft.com/microsoft-edge/webview2/).

## Where the data lives

```
C:\JarBrowser\
├── JarBrowser.exe          ← the launcher (your copy can live anywhere)
├── Crimson7.exe            ← a browser you created
├── Bolt9.exe               ← and another
└── profiles\
    ├── Crimson7\           ← cookies, sessions, passwords (DPAPI), settings
    │   └── wv2\            ← WebView2 user-data folder
    └── Bolt9\
```

Move or copy any exe anywhere — a browser always reads its data from the fixed root, so nothing ever breaks. Deleting a browser from the launcher removes its exe **and** its profile folder.

## Privacy

- Passwords sealed with **Windows DPAPI** — per-user, tied to your Windows account
- No telemetry, no accounts, no network calls of its own — everything stays on your disk
- Launcher never renders web content; browsers never manage other browsers

## Build from source

```bash
cargo build --target x86_64-pc-windows-gnu --release   # or msvc
cargo test                                            # core logic — runs on Linux CI too
```

Rust 1.75+. The WebView2 loader DLL is embedded in the exe and extracted at runtime — the exe is fully standalone.

## License

MIT — do whatever, no warranty.
