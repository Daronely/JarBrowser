# AI_PROMPT.md — for the next AI that works on JarBrowser

> Read this file FIRST, end to end. It is the map, the rules, and the checklist
> that keeps this project buildable and releasable after every hand-off.

## What this project is

**JarBrowser** is a launcher + tabbed multi-profile browser, plus (since 3.5)
a built-in userspace VPN. One binary, three roles:

- **`JarBrowser` (the launcher):** a manager window listing "jars" (browser
  instances). Create / launch / rename / recolor / delete them. Since 3.5 it
  has a **VPN** button in the header that opens a browser window on the VPN tab.
- **Any other exe name (a browser):** a tabbed browser window. Each jar is a
  *copy of the same binary* with a random name + jar color, and keeps its own
  cookies, sessions, logins, passwords — and its own **VPN configs** (3.6).
- **VPN engine (3.5+):** a userspace tunnel *inside the process*. Only
  JarBrowser's webviews go through it; the rest of the system stays direct.

Core magic: `create_instance()` copies the running binary to a sibling file,
appends the `MARKER` bytes (`JARBROWSER-INSTANCE-MARKER-v1`), and the copy is
detected as a family member by `has_marker()`. Colors live in
`instances.json` at the data root, keyed by name.

## Project history (know where you stand)

| Version | What landed |
|---|---|
| 3.3.1 | Manual password entry, pointer cursors, real button tab controls, AI_PROMPT.md born |
| 3.4.0 | Add-manually fix, Ubuntu SIGABRT fix (env workarounds + graceful exits), duptab / Ctrl+Tab / copy-user, UI polish (focus rings, hover lifts), logo + banner |
| 3.4.1 | CI fixed (contents:write + Debian-12 container build), release profile (lto/strip/opt=s — binary 4.8MB→1.5MB), race-safe tab handling, clippy-clean |
| 3.5.0 | **Built-in VPN**: WireGuard (boringtun+smoltcp), Trojan/VLESS over TLS (rustls), SOCKS5; local SOCKS5 inbound routes every tab's webview; VPN tab with ping/speed/uptime/traffic stats; launcher/newtab/chrome buttons (Ctrl+P); 3 E2E tests |
| 3.9.3 | **The full-code bug hunt**: accent-token substitution order (create gradient was dead CSS), launcher VPN Connect&save now sends the textarea, EndUpdateResourceW fDiscard fix (icons actually swap), spec-compliant Trojan (SHA224), rename/recolor keep color+engine (color 0 settable), close-tab active index, rebuild keeps internal pages + active tab, panel closest() clicks, inbound port release, bg-thread delete, emoji purge, 38-flow UI matrix |
| 3.9.2 | **The vanishing-jar fix**: proxy-clone into worker threads (abort crash), MarkerGuard (never lose jar visibility), pick_shelf_color (distinct colors), self-recolor, bg-thread setcolor, launcher-art ICOs |
| 3.9.1 | **The bug hunt**: background-thread create + dedup (no more triple jars), shelf-signature focus guard (no more eaten clicks), middle-click/Esc/Enter niceties |
| 3.9.0 | **The polish release**: browser chrome dark redesign + real SVG toolbar icons; VPN as bottom dock (no tab); hard-exit kills ghost WebView processes; new 3D jar icons; README contact + dock story |
| 3.8.0 | **The marketing release**: README quadrilingual (EN/FA/ZH/RU) with per-language logos + hero banner; 60-second tour with real screenshots; Zenodo paper linked as the project's philosophy; vibe-code invitation; release-notes "feel-good" rule added here |
| 3.7.0 | **Launcher sections**: Jars/VPN/Settings nav; full VPN manager in the launcher (configs, auto-connect); browser VPN → minimal quick panel; Settings section (browsers folder, downloads folder, engine); downloads routed + toast; marker-safety + focus-refresh fixes for the "new jar missing" bug; shared root vpn.json; history.md born |
| 3.6.0 | **VPN bugfix round**: tab-IPC whitelist (the VPN page was dead when opened as a tab!), VpnChanged on connect (tabs now actually get the proxy), per-profile `vpn.json` persistence, probe through the real inbound, saturating stats, VPN tab survives rebuilds, dead code removed |

Every version above is a tag on GitHub with its own release. `git log` is the
fine print; this table is the story.

## Platform layout

| | Windows | Linux |
|---|---|---|
| GUI stack | tao + wry on **WebView2** | tao + wry on **WebKitGTK** |
| Data root | `C:\JarBrowser` (fallback `%LOCALAPPDATA%`) | `~/.local/share/jarbrowser` (`$JARBROWSER_HOME` overrides) |
| Browser siblings | `Name.exe` | `Name` (no extension) |
| Password vault | **DPAPI** (`CryptProtectData`) | **AES-256-GCM**, key at `~/.local/share/jarbrowser/vault.key` (0600) |
| VPN configs | `vpn.json` under each profile dir | same |
| Icon restamp | rewrites the `.rsrc` icon in the exe | no-op |
| Open folder | `ShellExecuteW` | `xdg-open` |

Never assume one OS. Every platform difference is behind `#[cfg(windows)]` /
`#[cfg(not(windows))]`. Use `jbl::exe_file(dir, name)` and `jbl::exe_ext()`
instead of writing `.exe` by hand.

## Source map

```
src/lib.rs    — engine: App state, instances (create/rename/recolor/delete),
                vault, cookies summary, config, unit tests.
src/ui.rs     — ALL pages as HTML strings: launcher, chrome, newtab, vault,
                settings, sitedata, USER_JS (IPC bridge, bind(), toasts,
                autofill, savePrompt) + vpn_dump_page (test hook).
src/vpn_page.rs — the BROWSER's minimal VPN quick panel (pick + connect
                + stats only; management lives in the launcher).
src/launcher_vpn.rs — the LAUNCHER's full VPN manager (add/delete configs,
                auto-connect toggle, live stats — dark cellar theme).
src/launcher_settings.rs — the launcher's Settings section (browsers folder,
                downloads folder, search engine, about).
src/vpn/       — the VPN engine:
     config.rs   parsers: WireGuard ini, vless://, trojan://, vmess://, socks5://
     inbound.rs local SOCKS5 server + CountingStream wrappers (tx/rx accounting)
     outbound.rs dialers: socks5 chain, Trojan/VLESS over rustls TLS,
                 NoVerify verifier for allowInsecure
     outbound/wg.rs WireGuard: boringtun Tunn + smoltcp iface + pump thread
     engine.rs  VpnService: connect/disconnect lifecycle, probe, VpnStatus,
                vpn.json persistence
     stats.rs   human formatters (bytes/ms/uptime)
src/main.rs   — tao/wry wiring: windows, webviews, IPC routing, VPN service
                + poll thread, proxy attachment, rebuild_all_tabs.
src/win_icon.rs — .rsrc icon restamping (Windows only).
src/loader.rs  — embedded WebView2Loader.dll trampolines (Windows only).
src/names.rs   — random jar name generator.
tests/vpn_e2e.rs — end-to-end: SOCKS chain roundtrip, VLESS roundtrip with a
                local server, WireGuard two-peer handshake + data.
```

IPC flow: page JS calls `JarBrowser.send({cmd:...})` → wry IPC →
`UserEvent::ChromeMsg` (launcher/chrome) or `UserEvent::TabMsg` (tabs, keyed
by hwnd) → `chrome_msg()` / `tab_msg()`. **Internal pages opened inside tabs
re-dispatch through `chrome_msg()` via the whitelist in `tab_msg()`** — when
you add an internal-page command it MUST go into that whitelist or its page
is dead when opened as a tab (this exact bug shipped in 3.5 and was fixed in
3.6: the whole VPN page was IPC-dead).

VPN flow: launcher/chrome "vpn" → `render_internal(vpn_page)` in a tab →
commands (`vpnconnect`, `vpndisconnect`, `vpndelete`, `vpnconnectsaved`) →
`VpnService.connect()` spawns the tunnel thread (binds the SOCKS5 inbound,
runs the probe, flips state) → the poll thread fires `VpnTick` (1 Hz stats to
`VpnUI.push`) and `VpnChanged` on every state transition → the event loop
calls `rebuild_all_tabs()` so each webview is recreated WITH
`with_proxy_config(Socks5)` — on disconnect, rebuilt without. The webview
proxy attach point is `VPN_SOCKS` thread-local + `new_tab()`.

## Launcher architecture (3.7+)

The launcher window has THREE sections, switched by the nav (Jars / VPN /
Settings), rendered into the SAME webview:

- The jars section is static in `launcher_page()`.
- VPN and Settings sections are **lazily injected**: the nav sends
  `secload {page}` → `chrome_msg` renders `launcher_vpn_page()` /
  `launcher_settings_page()` and swaps the `#sec-vpn` / `#sec-settings`
  div's innerHTML, then re-runs `identity_js` + `JarBrowser.bind()`.
  `refresh_launcher_vpn()` re-renders the VPN section in place on every
  connect/disconnect/tick (so the status card stays live).
- The browser's VPN page is deliberately MINIMAL (config picker + connect +
  stats) — all management lives in the launcher. Don't move management into
  the browser page.
- VPN configs live at the data ROOT (`root/vpn.json`), shared by every jar;
  `Settings` (launcher-wide) live at `root/settings.json` (downloads dir,
  auto-connect, browser folder info). Per-jar config.json keeps engine etc.
- Downloads: `new_tab()` sets `with_download_started_handler` (redirects the
  file into the configured downloads dir) and `with_download_completed_handler`
  (fires `DownloadDone` → toast on the owning window's chrome).

## Release notes: make the downloader feel good (user's standing order)

Every release is also a *marketing moment* — the notes are the first thing a
user reads on the download page. Write them like the release matters,
because it does:

- Open with a one-line **headline** naming the release ("the launcher grows
  up: Jars / VPN / Settings 🫙").
- **Sell the outcome, not the code**: what can the user *now do* that they
  couldn't before? Lead with that.
- User-reported bugs get a **"you said it, we fixed it"** framing — the
  reporter should feel heard.
- Use the 60-second-tour style: bold verbs, concrete numbers (3 MB, 21
  tests, 4 languages), zero jargon walls. Emoji section headers are the
  house style (🐛 🏗 🧭 ⬇️ 🧪 📜).
- Close with the quality bar (tests green on both platforms, clippy 0) and
  a warm one-liner ("If a jar made you smile somewhere, star the repo").
- The README is quadrilingual (EN/FA/ZH/RU) with language-specific logos —
  keep that in sync when features change (screenshots live in
  `docs/brands/`, regenerated via the dump+agent-browser pipeline).
- Cite the paper (DOI 10.5281/zenodo.24743692) where it adds flavor; it is
  the project's philosophical identity.

## New invariants since v3.9.3

- **Accent-token substitution: longest first.** `VARACC` is a prefix of
  `VARACCSH`/`VARACCSH2`/`VARACCL` — replacing it first mangles the others
  into invalid CSS and the parser silently drops the declarations (the
  create-button gradient died this way). Same class as the color-mix rule.
- **`EndUpdateResourceW(handle, fDiscard)`**: `true` DISCARDS, `false`
  commits. The old code passed `true` with a backwards comment — every icon
  swap was thrown away.
- **The generic `data-cmd` binder only sends `data-*` attributes.** Any
  button that must carry an input's value (textarea raw config, form fields)
  needs an explicit click handler with `stopImmediatePropagation()` — the
  launcher's "Connect & save" was IPC-dead without one.
- **Panel/button click handlers must use `closest()`**, never `e.target.id`:
  buttons carry SVG icons and clicks land on the `<svg>`.
- **Trojan is `hex(SHA224(password)) CRLF CMD ATYP ADDR PORT CRLF`** — not
  hex of the raw password, not a textual host:port (sha2 crate).
- **Async accept loops must be shutdown-interruptible** (`select!` against a
  short sleep) or `stop()` leaks the listener and its port forever.
- **`rebuild_all_tabs` restores internal pages by title** (Passwords /
  Settings / Site Data) and the active index — internal pages have no URL.
- **`save_config` merge takes color unconditionally** — 0 is a valid palette
  index; recolor passes an EMPTY engine to keep the jar's choice.
- Tests that set `JARBROWSER_HOME` hold `tests::ENV_LOCK` — env is
  process-wide and parallel tests would steal each other's root.

## New invariants since v3.9.2

- **`current_proxy()` is thread_local** — it ONLY exists on the event-loop
  thread. Any worker thread must receive a **cloned** `EventLoopProxy`
  as a captured variable. (3.9.1's create thread called it, panicked,
  `panic=abort` killed the app right after sealing the jar.)
- **The family marker is sacred**: `swap_icon` strips it mid-update; a
  `MarkerGuard` must restore it on every exit path. An exe without the
  marker is invisible to `list_instances` — the "jar vanished" bug.
- New-jar colors come from `pick_shelf_color` (unused palette entries
  first) — never bare `random_color()`, which repeats on fresh threads.

## New invariants since v3.9.1

- **`create` runs on a background thread** with a `CREATING` atomic as a
  hard dedup — never move exe copy + icon rewrite back onto the UI thread
  (that froze the UI and caused the three-jars-from-one-click storm).
- **Never `load_html` the launcher on every `Focused(true)`** — compare
  `jbl::shelf_signature(&app)` against `w.shelf_sig` first. A reload
  mid-click eats the click (WebView2 "press twice" class of bug).
- **Freshly shown surfaces take focus on open**: `render_internal` and the
  VPN dock call `.focus()` — first click must land.

## New invariants since v3.9.0

- **VPN in the browser is a DOCK, not a tab** (`vpn_page.rs` renders a
  132px bottom panel; `vpntoggle` from the chrome toolbar / Ctrl+P opens
  and closes it; webviews resize to `content_rect()` which subtracts the
  dock). Never reintroduce a VPN tab or the `jarb:vpn` URL special case.
- **Closing the last window must exit hard** (`std::process::exit(103)`)
  — ControlFlow::Exit leaves WebView2 children alive in Task Manager
  (user-verified bug). If you touch the close path, keep the hard exit.
- **Raw strings in format! calls**: CSS braces inside `r#"..."#` passed
  to format! must be doubled `{{ }}`; plain (non-format) strings keep
  single braces. Terminators are `"#;` — a stray `";` silently swallows
  the rest of the file (cost an hour once).
- **Windows icons** are generated by `scripts/new_icons.py` (Pillow,
  16/32/48/256 per color) into `assets/icons/jar_*.ico` + `rgba32/`;
  regenerating them means re-running that script, not hand-editing.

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
   `with_document_title_changed_handler`, `with_proxy_config`,
   `load_html/load_url`, `set_bounds`. All exist on both backends — keep it
   that way. On Windows the proxy only takes effect for webviews created
   AFTER connect; that's why `rebuild_all_tabs` exists.
6. **The tab_msg whitelist is load-bearing.** Every internal-page command
   must appear there or the page's buttons silently no-op when opened inside
   a tab (3.5's VPN page bug — see history).
7. **boringtun `encapsulate()` takes a real IP packet** (>=20-byte IPv4
   header), not raw app bytes. smoltcp produces/consumes IP frames — the WG
   pump pipes frames between the two and app data via the TCP socket.
8. **Counters that can reset must use saturating arithmetic** in the speed
   refresher (`rx.saturating_sub(last_rx)`), or a reconnect wraps u64.
9. `render_internal()` clears `tab.url` — any rebuild-by-URL logic must
   special-case internal pages by title (see `rebuild_all_tabs` keeping VPN
   tabs as `jarb:vpn`).
10. **Windows `swap_icon` can drop the family marker**: resource updates
    write at file offsets — strip the marker first, and append it back ONLY
    after `EndUpdateResourceW` succeeds (commit-or-discard). An exe without
    the marker silently disappears from the launcher list.
11. The launcher refreshes its jar list **on window focus** — keep that path
    working; users create jars outside the app (manual copies) more than
    you'd think.
12. Tests: `cargo test` must stay green on BOTH platforms (24 unit + 3 E2E
    today). `JARB_DUMP_PAGES=<dir> cargo test --lib dump` renders every
    internal page to HTML for browser-based UI testing (open with
    agent-browser + a `window.ipc.postMessage` stub init-script, click the
    flows, `agent-browser errors` must be 0).
11. The launcher click matrix (12 flows) is the regression bar: panel open,
    Persian-name reject, rename, swatch recolor, Esc close, veil close,
    launch+dblclick, create-busy, filter, delete, and zero console errors.
    The VPN page matrix: connect/disconnect IPC msgs, VpnUI.push renders
    ping/speed/uptime/tx, zero console errors.

## RELEASE PROTOCOL (non-negotiable, every commit → every version)

The user's standing rule: **every time you commit a change, the version on
GitHub must be confirmed, and the release + notes must be updated.** So:

1. **Before pushing anything**: bump `Cargo.toml` version AND `build.rs`
   winversion (keep them in sync: `3.6.0` / `"3.6.0.0"`), update the
   version in `README.md`'s H1 if it names one.
2. `cargo test` green + `cargo clippy --release` **0 warnings** + both
   platforms build with **0 warnings**. No exceptions.
3. Commit with a message that names the feature/fix, tag `vX.Y.Z`, push
   branch **and tag** together.
4. Watch CI (`build-release` workflow: Windows MSVC job + Debian-12
   container .deb job). **Do not report done until both jobs are green.**
5. The tag triggers the release: CI attaches `JarBrowser.exe` +
   `jarbrowser_X.Y.Z-1_amd64.deb`. Then polish the release with
   `scripts/release_vXXX.py` (edit: title + notes + upload screenshots).
   Notes MUST list: what's new, what's fixed, quality (tests/clippy/CI).
6. **Update `history.md` in the same commit**: one entry per release, under
   `## vX.Y.Z — title`, listing everything done in that release (features,
   fixes, quality). Newest first. This is part of the user's standing
   instructions: the file must be updated *exactly like AI_PROMPT.md* every
   time — a release that doesn't appear in history.md is not done.
7. Copy the two artifacts to `/home/z/my-project/download/` and keep them
   in sync with the release (delete stale-version files there).
8. If a fix lands without a new tag, it doesn't exist to users — treat
   every user-visible change as a version bump.

## Build & run

```bash
source scripts/env.sh                  # cargo + windows target + netpri0 creds
cargo test                            # 27 green on Linux (24 unit + 3 E2E)
cargo clippy --release                # 0 warnings
cargo build --release                 # Linux binary (webkit2gtk-4.1-dev; sysroot
                                       # at linux-root/sysroot, PKG_CONFIG_PATH there)
cargo build --target x86_64-pc-windows-gnu --release   # Windows exe
bash scripts/build_deb.sh             # .deb package (dpkg-deb verified)
JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump        # render all pages for UI tests
```

Disk discipline: the sandbox has a 10G cap; `target/debug` alone is ~3G —
delete it before Windows builds (`rm -rf target/debug`) when `df -h /` shows
>90%. Never leave the disk full; the sandbox may fail to boot.

## Where things live

- `dist/JarBrowser.exe` + `dist/jarbrowser` — deliverables
- `dist_deb/out/*.deb` — the .deb deliverable
- `docs/*.png` — screenshots (keep them current per release)
- `scripts/` — all build/test/release scripts (persisted, re-runnable)
- `linux-root/sysroot` — GTK/WebKit sysroot for the Linux build (LOCAL only,
  never a deliverable; it is gitignored)
- `/home/z/my-project/download/` — what the user actually receives

## When you add a feature

1. Put every user-visible string in the page templates in ui.rs /
   vpn_page.rs (English).
2. Add the IPC command to `chrome_msg()` AND the whitelist in `tab_msg()`
   if it can ever fire from a tab.
3. Update the click matrix / tests before you call it done.
4. Rebuild BOTH platforms; zero warnings; zero console errors; then follow
   the RELEASE PROTOCOL above.

## Ideas backlog (parked, not rejected)

- VMess full transport (ws/grpc) — parser exists, dialer returns a clear
  "not supported yet" error today.
- UDP forwarding (QUIC) through the SOCKS5 UDP_ASSOCIATE path — webviews
  currently fall back to TCP for HTTP/2.
- Per-tab VPN toggle (route only some tabs through the tunnel).
- WireGuard roaming (endpoint migration on session refresh).
- VPN kill-switch (block direct traffic if the tunnel dies mid-session).
- Split tunneling by domain via a PAC script instead of global webview proxy.
- Traffic graph (sparkline) on the VPN page from the 1 Hz stats history.
- Auto-connect last config at startup (persist "last connected name").
- Profiles per jar already exist (vpn.json under each profile dir) — surface
  this in the launcher UI ("this jar has a VPN configured").
- Bookmark manager + reading list.
- Per-jar favicon cache on the newtab grid.
