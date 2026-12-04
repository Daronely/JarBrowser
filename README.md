<div align="center">

<img src="docs/logo.png" width="160" alt="JarBrowser logo"/>

# 🫙 JarBrowser 3.7.0 — built-in VPN

**One exe = one browser.** A tiny, self-contained app in Rust that clones itself into as many isolated browsers as you want — each with its own cookies, sessions, saved passwords, search engine and jar color.

[![Release](https://img.shields.io/github/v/release/Daronely/JarBrowser?color=FFB020&label=download)](../../releases/latest)
[![CI](https://github.com/Daronely/JarBrowser/actions/workflows/build-release.yml/badge.svg)](../../actions/workflows/build-release.yml)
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

**Windows**

```bash
cargo build --target x86_64-pc-windows-gnu --release   # or msvc
cargo test
```

**Debian 12 / Ubuntu 24+** (CI does exactly this in a bookworm container):

```bash
sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev
cargo build --release
cargo test
```

Every tag push runs the [build-release workflow](../../actions/workflows/build-release.yml): it builds the exe (MSVC) and the .deb (inside Debian 12) and attaches both to the release automatically.

Rust 1.75+. On Windows the WebView2 loader DLL is embedded in the exe and extracted at runtime — the exe is fully standalone. On Linux the binary is built against Debian 12's glibc, so the .deb installs on Debian 12 and any newer distro.

## VPN (new in 3.5)

A **VPN section in the launcher** opens a dedicated VPN tab. Paste a config — **WireGuard** `.conf`, **vless://**, **trojan://**, **vmess://** (tcp) or **socks5://** — hit connect, and **only JarBrowser's windows** route through the tunnel (userspace: boringtun+smoltcp for WireGuard, rustls for Trojan/VLESS TLS). No admin rights, no system VPN. The tab shows live **ping, throughput, uptime, sent/received** and keeps saved configs for one-click reconnect.

## License

MIT — do whatever, no warranty.
