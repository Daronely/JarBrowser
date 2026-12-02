<div align="center">

<img src="assets/banner.png" alt="JarBrowser" width="100%"/>

# 🫙 JarBrowser 2.0

**One exe = one browser.** A tiny, tabbed, multi-profile browser for Windows written in **Rust** — built for search, saved passwords and forever-logins, not for web-developer frills.

[![Build](https://github.com/Daronely/JarBrowser/actions/workflows/build-windows.yml/badge.svg)](https://github.com/Daronely/JarBrowser/actions/workflows/build-windows.yml)
[![Release](https://img.shields.io/github/v/release/Daronely/JarBrowser?color=FFB020&label=download)](../../releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4.svg)](#)

**JarBrowser.exe → the Control Panel.** Every browser you create from it is a *separate exe* with its **own cookies, sessions and passwords** — log into 10 accounts on the same site, side by side.

</div>

---

## ✨ What it does

| Feature | Details |
|---|---|
| 🫙 **One exe = one browser** | Each browser is a single portable `.exe`. Move it anywhere, rename it — it keeps working, forever. |
| 🗂 **Data always on `C:`** | Everything lives in `C:\JarBrowser\profiles\<name>` — cookies, sessions, passwords, settings. |
| 🔒 **Fully isolated profiles** | Cookies & sessions of every browser are separate. Multiple accounts, same machine, no private-mode tricks. |
| 🧩 **Create New Browser** | The Control Panel writes a *new exe* next to itself: random name, random jar color, fully isolated. |
| 🗑 **Delete browser** | Removes the exe **and** its whole data folder. |
| 📑 **Real tabs** | A real tab strip with per-tab titles, close buttons, `Ctrl+T` / `Ctrl+W` / `Ctrl+Tab`. Popups (`target=_blank`) open as tabs too. |
| 🔍 **Omnibox up top** | Back / Forward / Reload + an address bar that classifies URLs vs searches (Google, Bing, DuckDuckGo, YouTube, Wikipedia). |
| 🔑 **Chrome-style password manager** | A save bar pops up when you log in ("Save password for **user** at **site**?"). Passwords are **DPAPI-encrypted** (Windows per-user encryption, like Chrome). |
| 👁 **Paste & dots feedback** | Pasting a password shows real dots as you type; the vault can **Show**/**Copy** any password. |
| 🍪 **Per-site data control** | Settings: clear *all* cookies, or clear cookies of *one* site; a Site Data page lists every site with its cookie count, session cookies, visit stats. |
| ✨ **Inter font** | The whole UI ships a beautiful variable font embedded in the exe — no system font dependency. |

## 🚀 Quick start

1. Download **`JarBrowser.exe`** from [Releases](../../releases/latest) and put it in any folder.
2. Run it — it's the **Control Panel**. First run creates `C:\JarBrowser`.
3. Click **＋ Create new browser** → get a new exe with a random name & jar color.
4. Launch a few browsers and log into your accounts — each one is fully isolated.

> **Prerequisite:** Windows 10/11 (x64) with the WebView2 Runtime (pre-installed on current Windows; otherwise grab it [from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/)).

## 🖥 The two faces of the exe

```
JarBrowser.exe          →  Control Panel (create / launch / delete browsers)
Zephyr.exe              →  a tabbed browser (cookies, sessions, passwords: its own)
Nebula42.exe            →  another tabbed browser (everything separate again)
```

```
C:\JarBrowser\
├── instances.json              # registry: name → color, created
├── bin\WebView2Loader.dll     # extracted once from the exe itself
├── logs\
└── profiles\
    ├── JarBrowser\            # the control panel's own data
    ├── Zephyr\
    │   ├── config.json        # engine, color, homepage
    │   ├── passwords.json     # DPAPI-encrypted vault
    │   ├── neversave.json     # "never save" hosts
    │   ├── sites.json         # per-site visit stats
    │   └── wv2\               # WebView2 profile: cookies & sessions live here
    └── Nebula42\...
```

## ⌨️ Shortcuts

| Keys | Action |
|---|---|
| `Ctrl+T` / `Ctrl+W` | New tab / close tab |
| `Alt+←` / `Alt+→` | Back / forward |
| `Ctrl+L` | Focus the address bar |
| `Ctrl+R` / `F5` | Reload |
| `Ctrl+J` | Passwords |
| `Ctrl+Tab`-click | Switch tabs |

## 🔐 How passwords are stored

The vault uses **Windows DPAPI** (`CryptProtectData`) — the same primitive Chrome uses — sealed per Windows user and stored as base64 in `passwords.json`. Another Windows user cannot decrypt your jar; malware running as *you* could (identical to Chrome's threat model — it's a jar, not a vault door).

## 🔨 Build from source

```bash
cargo build --release --target x86_64-pc-windows-gnu   # cross-compile from Linux
# or, on Windows:
cargo build --release --target x86_64-pc-windows-msvc
```

**Stack:** [wry](https://crates.io/crates/wry) + [tao](https://crates.io/crates/tao) over the WebView2 (Chromium) runtime — every site renders exactly like Edge. The `WebView2Loader.dll` is embedded *inside* the exe and extracted to `C:\JarBrowser\bin` on first run: the exe is fully standalone.

**Two-mode design:** one binary checks its own file name at startup — `JarBrowser.exe` becomes the manager (control panel), any other name becomes a tabbed browser whose profile is keyed by that name. Copy any family exe manually with a new name → you just made another isolated browser.

## 📜 License

MIT — see [LICENSE](LICENSE).
