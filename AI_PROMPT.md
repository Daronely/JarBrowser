# AI_PROMPT.md — for the next AI that works on JarBrowser

> Read this file first. It is the map, the rules, and the checklist that keeps
> this project buildable after every hand-off.

## What this project is

**JarBrowser** is a launcher + tabbed multi-profile browser. One binary, two roles:

- **`JarBrowser` (the launcher):** a manager window listing "jars" (browser
  instances). Create / launch / rename / recolor / delete them.
- **Any other exe name (a browser):** a tabbed browser window. Each jar is a
  *copy of the same binary* with a random name + jar color, and keeps its own
  cookies, sessions, logins and passwords fully isolated.

Core magic: `create_instance()` copies the running binary to a sibling file,
appends the `MARKER` bytes (`JARBROWSER-INSTANCE-MARKER-v1`), and the copy is
detected as a family member by `has_marker()`. Colors live in
`instances.json` at the data root, keyed by name.

## Platform layout (3.3+)

| | Windows | Linux |
|---|---|---|
| GUI stack | tao + wry on **WebView2** | tao + wry on **WebKitGTK** |
| Data root | `C:\JarBrowser` (fallback `%LOCALAPPDATA%`) | `~/.local/share/jarbrowser` (`$JARBROWSER_HOME` overrides) |
| Browser siblings | `Name.exe` | `Name` (no extension) |
| Password vault | **DPAPI** (`CryptProtectData`) | **AES-256-GCM**, key at `~/.local/share/jarbrowser/vault.key` (0600) |
| Icon restamp | rewrites the `.rsrc` icon in the exe | no-op |
| Open folder | `ShellExecuteW` | `xdg-open` |

Never assume one OS. Every platform difference is behind `#[cfg(windows)]` /
`#[cfg(not(windows))]`. Use `jbl::exe_file(dir, name)` and `jbl::exe_ext()`
instead of writing `.exe` by hand.

## Source map

```
src/lib.rs    — the engine: App state, instances (create/rename/recolor/delete),
                vault (upsert/remove/save), cookies summary, config, tests.
src/ui.rs     — ALL pages as HTML strings: launcher, chrome (tab strip +
                toolbar), newtab, vault, settings, sitedata + USER_JS (the
                shared JS: IPC bridge, bind(), toasts, autofill, savePrompt).
src/main.rs   — tao/wry wiring: windows, webviews, IPC routing
                (ChromeMsg/TabMsg), command handlers, DPAPI/AES vault crypto.
src/win_icon.rs — .rsrc icon restamping (Windows only).
src/loader.rs  — embedded WebView2Loader.dll trampolines (Windows only).
src/names.rs   — random jar name generator.
```

IPC flow: page JS calls `JarBrowser.send({cmd:...})` → wry IPC →
`UserEvent::ChromeMsg` (launcher/chrome) or `UserEvent::TabMsg` (tabs, keyed
by hwnd) → `chrome_msg()` / `tab_msg()`. Internal pages opened *inside tabs*
re-dispatch through `chrome_msg()` via the whitelist in `tab_msg()`.

## Hard rules (learned the hard way)

1. **No emoji in pages.** Use inline SVG icons — `icon(name, size)` in ui.rs.
   Emoji fonts are absent on clean Windows/Linux boxes.
2. **No CSS `color-mix()`.** Older WebKitGTK silently drops those
   declarations at parse time (this once made the Launch button invisible).
   Precompute colors in Rust: `mix_hex(a, b, t)` / `rgba_of(hex, a)`.
3. **Multiple custom properties in one style attribute need semicolons:**
   `style="--VARC:{c};--VARCB:{cbg}"`. Without the `;` the second one dies.
4. **No local `window.JarBrowser` stubs in page HTML.** The injected USER_JS
   runs at document-start and defines the real object; stubs shadow it and
   buttons silently no-op (this was the "vault won't open" bug).
5. wry API surface used: `with_ipc_handler`, `with_navigation_handler`,
   `with_on_page_load_handler`, `with_new_window_req_handler`,
   `with_document_title_changed_handler`, `load_html/load_url`, `set_bounds`.
   All exist on both backends — keep it that way.
6. Windows build is cross-compiled from Linux:
   `cargo build --target x86_64-pc-windows-gnu --release` (env.sh sets the
   linker). The `.rsrc` icon is embedded via `build.rs` (winresource) and must
   be verified programmatically after build (see scripts/).
7. Tests: `cargo test --lib` must stay 7/7 on BOTH platforms.
   `JARB_DUMP_PAGES=<dir> cargo test --lib dump` renders every internal page
   to HTML for browser-based UI testing (open with agent-browser +
   `/tmp/init_combined.js`, click the flows, `agent-browser errors` must be 0).
8. The launcher click matrix (12 flows) is the regression bar: panel open,
   Persian-name reject, rename, swatch recolor, Esc close, veil close,
   launch+dblclick, create-busy, filter, delete, and zero console errors.

## Build & run

```bash
source scripts/env.sh                  # cargo + windows target + netpri0 creds
cargo test --lib                       # 7/7 on Linux
cargo build --release                  # Linux binary (needs webkit2gtk-4.1-dev; sysroot at linux-root/sysroot, PKG_CONFIG_PATH there)
cargo build --target x86_64-pc-windows-gnu --release   # Windows exe
bash scripts/build_deb.sh             # .deb package (dpkg-deb verified)
```

Release: tag vMAJOR.MINOR.PATCH → push → GitHub release with `JarBrowser.exe`
+ `jarbrowser_*_amd64.deb` + screenshots. Keep `download/` copies in sync.

## Where things live

- `dist/JarBrowser.exe` — Windows deliverable
- `dist_deb/out/*.deb` — Linux deliverable
- `docs/*.png` — screenshots
- `scripts/` — all build/test/release scripts (persisted, re-runnable)
- `linux-root/sysroot` — GTK/WebKit sysroot for the Linux build

## When you add a feature

1. Put every user-visible string in the page templates in ui.rs (English).
2. Add the IPC command to **both** `chrome_msg()` and (if it can come from a
   tab) the whitelist in `tab_msg()`.
3. Update the click matrix / tests before you call it done.
4. Rebuild BOTH platforms; zero warnings; zero console errors.
