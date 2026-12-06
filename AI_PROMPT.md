# AI_PROMPT.md — for the next AI that works on JarBrowser

> Read this file FIRST, end to end. It is the map, the rules, and the checklist
> that keeps this project buildable and releasable after every hand-off.
>
> **Start with `history.md`'s newest entry** — it says what the previous session
> actually changed, and the "Hand-off notes" at the bottom of this file say
> what is still open.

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
| 4.15.187 | **App scrollbars, a theme that follows the OS, favorites, a loading bar — and 55 fixes.** Every internal page draws its own `::-webkit-scrollbar` (no page may set `scrollbar-width`/`scrollbar-color` any more: Chromium drops the pseudo-elements when one is present). `Config.theme` is now `light` / `dark` / `sync` (default, empty = sync) and `App::theme()` resolves `sync` through `os_theme()` (Windows `AppsUseLightTheme`, Linux `GTK_THEME` → `gsettings color-scheme` → `gtk-theme`; `JARB_OS_THEME` overrides). Favorites: `favorites.json` per jar, toolbar star + `Ctrl+D`, start-page section, `favorites_page`. Loading: `UserEvent::TabLoad` from the page-load handler drives a tab spinner + a shimmer bar. **The two big security fixes:** privileged tab IPC now needs the one-time token `ui::with_priv_token` embeds in an internal document (the old "is tab.url empty?" gate was a race), and `host_of` cuts the authority before the userinfo (an `@` in the path no longer forges the host). Also: `list_instances` no longer writes the registry, jar names are sanitized + resolved by scanning, toasts survive a launcher reload, the WG pump no longer spins on a full send buffer, `Inbound` has a `Drop`, DNS/ws-upgrade/handshake reads are all bounded. See history.md for the numbered list. |
| 4.11.132 | **Single instance + tray + an instant network switch.** A per-profile `instance.lock` (PID + liveness) turns "opened it twice" into one sentence instead of a WebView2 environment conflict; a dead PID never blocks startup. Closing the LAUNCHER hides it into the Windows system tray (left click shows, right click → Quit; `JARB_NO_TRAY=1` opts out; jars still close normally). All three network modes now run the same proxy and differ only in the route, so switching is instant — and `system` reads the OS proxy (Windows `Internet Settings`, Linux `*_proxy`) and chains through it (CONNECT/SOCKS5, bypass list, loopback, `<local>`); PAC is not evaluated, `JARB_NO_PROXY=1` is the escape hatch. `start_local_proxy` is `async` (main uses `vpn_rt.block_on`) and applies the mode once the listener exists. |
| 4.10.127 | **Network setting with three modes** (`Settings.net_mode`, installation-wide, on both settings pages): `system` (no proxy of ours — the OS stack decides, so a system VPN / proxy / PAC is honoured; needs a restart to switch to/from because the endpoint is baked into every window), `direct` (our proxy dials out directly and the webviews ignore the OS proxy — the old behaviour) and `tunnel` (a config from the VPN panel routes this browser only). No-VPN ↔ Browser-VPN switches instantly (route flip inside the proxy); a tunnel can only come up in `tunnel` mode, auto-connect is skipped elsewhere, and switching to `direct` drops a live tunnel. `JARB_NO_PROXY=1` still forces `system` for one run. |
| 4.9.127 | **"No internet / not responding" — the always-on local proxy was dead.** Its listeners were bound on a throwaway runtime and the accept loops ran on the VPN runtime, so `accept()` never became ready and every page hung (v4.9.119..v4.9.123). The binds now happen on the runtime that drives them, and `Inbound::self_test` (both front-ends, end to end, bounded at 5 s) gates the feature: if the proxy cannot move bytes, the app browses directly. Consequence: the v4.9.120 "WebKitGTK cancels loads with a proxy" diagnosis was wrong (its probes hit the dead listener) — Linux uses the proxy again and **VPN routing works on Linux**. |
| 4.9.123 | **A new jar must show up in the launcher.** The family marker is the jar's membership check and the Windows icon swap rewrites the exe, so: `ensure_marker()` (verify + append + retry) runs after every copy/swap/rename, `create_instance` verifies its own result, a failed swap is logged and the jar is **resealed** from the launcher exe, `swap_icon` no longer double-closes its resource handle and returns an error if the marker cannot be restored, and a *registered* jar whose marker read fails is listed + repaired (the launcher exe is unmarked by design and is excluded). Also: the new-tab "+" moved OUT of the scrolling tab strip (Chromium draws a scrollbar under it because `scrollbar-width` overrides `::-webkit-scrollbar`; the strip is now `scrollbar-width:none`), and the start page lost its button row / stats / footer. |
| 4.9.120 | **Linux can browse again.** v4.9.119 handed the new local proxy to every webview on every platform, and WebKitGTK cancels every page load when a proxy is configured — Linux got a browser that showed the URL and nothing else. `proxy_config()` is now Windows-only, the listener still runs, and a Linux connect says the tunnel is up but the window browses directly. See history.md for the probe table (socks5 / http / env-var proxy all blank, proxy never dialled) and the cache-busting rule. |
| 4.9.119 | **The liquid release** — a frameless window with our own caption row (brand · tabs · `+` · drag · min/max/close), real site favicons in the tabs, a liquid-glass UI pass, the theme switch moved into Settings, and `Jar.exe <url>` to open a link in a jar. The big fix: **every webview must be built with the SAME proxy options** — the "VPN on → white page, no new tab" bug was WebView2 refusing a second environment for the same user-data folder with different `--proxy-server` args. There is now ONE local proxy per process (bound before the first webview) whose route is switched internally, so a connect/disconnect never rebuilds a tab. Linux gets its HTTP front-end (WebKitGTK cancels loads on a `socks5://` proxy), plus WireGuard handshake retransmit, boringtun queue flush, WS control-frame cap, `e.code` hotkeys, dark-theme form colors, favicons. See history.md. |
| 4.4.104 | **The second pass** — a fresh review of 4.4.82 found 22 more defects, several caused by the first pass: the "act on the sending tab" wrapper undid Ctrl+Tab / Ctrl+W, `suggest` in the web-page allow-list leaked the jar's history, pages could forge hotkeys, the dock swallowed shortcuts, the new probe made working configs fail, the badge files in the shelf fingerprint reloaded the launcher on every page load, WG endpoints blocked the UI thread on DNS. All fixed; see history.md. |
| 4.4.82 | **The hardening release** — 82 fixes + 4 features. The launcher's VPN manager was entirely dead (innerHTML never runs scripts), every VPN state change rebuilt every tab, keyboard shortcuts were dead while a page had focus, the .deb could not create jars (read-only /usr/bin), a hostile page could drive privileged IPC, VLESS domain targets used the wrong address-type bytes, WireGuard could never pass its own probe and leaked a pump thread per connection, VPN stats were always zero. New: traffic sparkline, per-config details + copy link, most-visited tiles, accent-aware contrast. See history.md for the numbered list. |
| 3.10.1 | **Polish & artwork**: owner-made launcher logo + EN/ZH/RU banners in the README (FA keeps its old banner per the owner; banners as ~240KB progressive JPEG, text verified crisp), dump-test theme-leak fix (dark variants wrote theme=dark into the sandbox profile — light pages rendered dark on the NEXT run; restore light after rendering), history day-header glass veil (`--bg-veil` token in both shells), webkit blur prefix + card press state, civil-date unit tests, duplicate vault CSS rule removed |
| 3.10.0 | **The browsing release**: VPN **subscriptions** (`vpnsub` — fetch (through the tunnel when up) + base64/plain decode + import with dedupe, `vpn_sub_url` in settings), VLESS/Trojan **ws transport** (RFC6455 client codec in `vpn/ws.rs`, masked frames, ping/pong, close=EOF; E2E vless-ws roundtrip), a tiny async **HTTP(S) client** (`vpn/httpget.rs` — Content-Length/chunked/EOF bodies, redirects, via-SOCKS; also powers suggestions), **per-jar history** (`history.json`, Ctrl+H + toolbar clock + newtab button, day-grouped page, clear), **dark mode per jar** (theme in config.json, moon/sun in toolbar, themed tokens in both shells), **omnibox suggestions** (debounced `suggest` IPC; history + engine autocomplete; the DROPDOWN renders in the active tab webview because the chrome strip is 96px and clips), fresh-jar reload embedded in the page (`reload_launcher(fresh)`) + a 2s shelf watcher so the launcher lists new jars without focus, tab close-button hover centering (display:flex not block) |

| 3.9.4 | **The stealth-bug hunt**: USER_JS `bind()` double-registration (every launcher click fired N duplicate IPC messages, compounding after every secload/VPN refresh — and it broke the two-step delete confirm), chrome toolbar dead-clicks on SVG icons (closest-button resolution), `ScaleFactorChanged` handling (mixed-DPI monitors kept the old scale), `BeginUpdateResourceW` merge mode (restamped jars keep their version block + manifest), ip:port omnibox classification, launcher card badges without `App::init` (UI-thread disk churn), `vpndelete` two-step confirm, newtab VPN button opens-not-toggles, Ctrl+Enter connect, tab-strip wheel scroll, dump pipeline now embeds USER_JS (headless UI matrix works again), README link/anchor repairs (FA/ZH/RU history links, language navs) + What's-new teaser |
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
                settings, sitedata, history, favorites, USER_JS (IPC bridge,
                bind(), toasts, autofill, savePrompt, suggest overlay,
                with_priv_token) + vpn_dump_page (test hook).
                shell()/shell_dark() share a token set
                (--soft/--input-bg/--row-bg/--sb-thumb/...) so pages theme
                for free; shell_themed(app,...) picks by app.theme() (which
                resolves "sync" through jbl::os_theme()). SCROLLBAR_CSS is the
                one place scrollbars are styled.
src/vpn_page.rs — the BROWSER's minimal VPN quick panel (pick + connect
                + stats only; management lives in the launcher).
src/launcher_vpn.rs — the LAUNCHER's full VPN manager (add/delete configs,
                auto-connect toggle, live stats — dark cellar theme).
src/launcher_settings.rs — the launcher's Settings section (browsers folder,
                downloads folder, search engine, about).
src/vpn/       — the VPN engine:
     config.rs   parsers: WireGuard ini, vless://, trojan://, vmess://, socks5://
                 (+ Transport: tcp/ws from type=/net= params)
     ws.rs       RFC6455 websocket client codec (the type=ws carrier)
     httpget.rs  minimal async HTTP(S) GET (+via the local SOCKS5 inbound)
     subscription.rs sub body decode: base64 wall or plain link lines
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
by hwnd) → `chrome_msg(wid, ...)` / `tab_msg()`. **Internal pages opened
inside tabs re-dispatch through `chrome_msg()` via the whitelist in
`tab_msg()`** — when you add an internal-page command it MUST go into that
whitelist or its page is dead when opened as a tab (this exact bug shipped
in 3.5 and was fixed in 3.6: the whole VPN page was IPC-dead). Async
replies (suggest, subscription import) come back as UserEvents carrying the
WindowId — `chrome_msg` takes `wid` for exactly that reason.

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

## New invariants since v4.15.187

- **A privileged tab command needs the document's token, not an empty URL.**
  `render_internal` (and the tab-side `engine` re-render, and `new_tab` for
  the start page) embed `window.__jarbPriv` with `ui::with_priv_token`;
  `USER_JS::send` attaches it to every message and `tab_msg` compares it with
  `Tab.priv_tok`. The old gate — "internal pages have an empty `tab.url`" —
  was a race: `render_internal` clears the URL the moment a toolbar button is
  clicked, while the previous (hostile) document is still draining its IPC
  queue. Anything a web page must never drive has to stay behind this gate,
  and every NEW internal render path must mint a fresh token.
- **`pwdsave` / `pwdnever` need a pending save bubble.** `pwdcap` stores
  `(host, password)` on the tab; both commands consume it and are refused
  otherwise. A page can therefore no longer overwrite the vault entry for its
  own site.
- **Cut the authority BEFORE the userinfo.** `host_of` splits on `/ ? #`
  first; an `@` in the path used to forge the host (vault autofill into an
  attacker's document).
- **`list_instances` must never write.** It runs on the UI thread twice a
  second (focus + the shelf watcher). It reads the registry once and only
  mints a color when a jar has no entry anywhere; `shelf_signature` hashes
  ONLY family exes (the registry, its lock file and the atomic-write temp
  files live in the same folder and used to change the fingerprint on every
  read, so the launcher reloaded itself every 2 s and ate clicks).
- **A jar's identity is its SANITIZED stem.** `list_instances` lists
  `sanitize(stem)`, the profile is `profiles/<sanitized>`, the registry key
  is the sanitized name — and delete / rename / recolor resolve the exe with
  `resolve_jar_exe` (scan), because `exe_file(jars_dir, name)` misses a
  hand-copied `My Jar.exe`.
- **Anything the reloaded page must show goes INTO the document.** An eval
  fired right after `load_html` lands on the OLD document. `reload_launcher`
  takes `note: Option<(&str, bool)>` and embeds `window.__jarbToast`, exactly
  like `__jarbFresh`.
- **No `scrollbar-width` / `scrollbar-color` on a page that wants our
  scrollbars** — Chromium drops `::-webkit-scrollbar` the moment one of them
  is set. The shared block lives in `ui::SCROLLBAR_CSS` (both shells).
- **A `VpnChanged` fires on every state change**, not just on the proxy flip:
  a failed connect keeps the handle (state `error`), so `up` never changes and
  the surfaces sat on "Connecting…" forever. `VpnUI.push` is authoritative
  for the state label, the dot, the Disconnect button and the error line.
- **Every read in a handshake is bounded** (SOCKS5 methods/address, the HTTP
  front-end head, the upstream-proxy head, DNS, the WebSocket upgrade) and
  the wireGuard pump treats `send_slice` returning `Ok(0)` as backpressure —
  it used to loop on `off += 0` forever.
- **`Inbound` stops on drop** (a failed self-test used to leak two listeners
  and their ports), and a failed probe clears `VpnService.tunnel`.

## New invariants since v4.11.132

- **Every webview is built with the SAME proxy options.** WebView2 refuses a
  second environment for the same user-data folder with different browser
  arguments, so a tab created with `--proxy-server` while its siblings were
  created without it fails to build — the window goes white and no new tab
  can ever open. `LOCAL_PROXY` is set ONCE in `main()`, before the first
  webview, and `proxy_config()` is applied to the launcher, the chrome strip,
  every tab and the VPN dock. Never make the endpoint depend on the VPN state.
- **The local proxy outlives every tunnel.** `Inbound::start` binds once;
  `Route::Direct` / `Route::Tunnel` is a value the accept loops read per
  connection. Connect/disconnect therefore never touches a webview (no page
  reload, no tab rebuild) and can never break tab creation.
- **Bind a listener on the runtime that will drive it — always.** A
  `TcpListener` registers with the IO driver of the runtime it was created in.
  v4.9.119..v4.9.123 bound the local proxy's listeners on a *throwaway*
  current-thread runtime and spawned the accept loops on the VPN runtime, so
  `accept()` never became ready: connections sat in the kernel backlog and
  **every page hung** ("not responding", no internet) while sibling tasks
  ticked. A bound port proves nothing.
- **Prove the proxy serves before pointing a webview at it.**
  `Inbound::self_test` exercises both front-ends end to end (bounded at 5 s)
  and `start_local_proxy` refuses to hand the proxy to the webviews if it
  fails — the app then browses directly. Keep that gate: a dead proxy is
  indistinguishable from "no internet".
- **WebKitGTK DOES honour a proxy** (the v4.9.120 note claiming otherwise was
  wrong — every probe behind it was hitting the dead listener). Linux uses the
  HTTP front-end, Windows/Chromium the SOCKS5 one, and both route. Verify
  with a cache-busted URL + the origin's access log + a `[proxy]` trace, not a
  screenshot.
- **The family marker is the jar's membership — never let a cosmetic step
  lose it.** `list_instances` lists a jar only if the marker is the tail of its
  exe, and on Windows the icon swap rewrites that exe. So every path that
  touches a jar exe ends in `ensure_marker()` (verify + append + retry), the
  create flow reseals from the launcher exe when the swap leaves the file
  unusable, and `swap_icon` reports an error instead of pretending. A registry
  hit with no readable marker is listed and repaired — except the launcher exe
  itself, which is unmarked by design.
- **Chromium ignores `::-webkit-scrollbar` when `scrollbar-width` /
  `scrollbar-color` are set.** To hide a scrollbar use `scrollbar-width:none`
  *and* the pseudo-element; and never put a control that must stay visible
  (the "+" button) inside a scrolling container — it scrolls away and grows a
  bar under itself.
- **One process per profile.** `acquire_instance_lock` (PID + liveness) must
  run before anything else: two processes on one profile mean two WebView2
  environments with different arguments for the same user-data folder, which
  WebView2 refuses. A dead PID in the lock is stale, never a blocker
  (`ERROR_INVALID_PARAMETER` != access denied).
- **Closing the launcher hides it (Windows tray), it does not quit.** Only a
  real quit (`TrayQuit`, or a jar window closing) may end the process;
  `hide_launcher_to_tray` is the single gate.
- **Every network mode runs the same local proxy and differs only in the
  route** (`Route::Direct` / `Route::System` / `Route::Tunnel`), so switching
  is instant and no webview is ever rebuilt. `Route::System` reads the OS
  proxy (`read_system_proxy`, cached 30 s) and chains through it; PAC is not
  evaluated — `JARB_NO_PROXY=1` leaves the webviews on the OS stack.
- **The Network mode decides which ROUTE the local proxy serves — not
  whether it exists.** Since v4.11.132 every mode runs the same proxy:
  `system` serves `Route::System` (chain through the OS proxy when there is
  one, otherwise dial — which still follows the system routing table, so a
  TUN-based system VPN is used), `direct` serves `Route::Direct` and
  `tunnel` serves the tunnel. Switching is a route flip and is instant; a
  tunnel may only come up in `tunnel` mode. `JARB_NO_PROXY=1` is the only way
  to leave the webviews on the OS stack (no proxy of ours at all).
  *(The v4.10.127 note that said `system` starts no proxy was removed with the
  dead `NetMode::uses_local_proxy` in v4.15.187.)*
- **When you verify a page load, bust the cache.** A cached render looks
  exactly like a working load — that is how the broken Linux proxy shipped.
  Use a unique query string (`?cb=$RANDOM`) and check the ORIGIN's access log,
  not just the screenshot.
- **The window is frameless: the parent window must stay visible around the
  webviews.** A child webview swallows the mouse, so the OS hit-test never
  reaches the parent; the 6 px `GUTTER` is where resizing happens (and it is
  0 while maximized). `relayout()` owns every bound — including the
  launcher's, which is now a CHILD webview too.
- **On Windows, disable tao's undecorated shadow** (`set_undecorated_shadow(false)`):
  with it, tao's `WM_NCHITTEST` only handles the TOP edge. And do NOT let the
  OS maximize a frameless Windows window — it covers the taskbar; maximize to
  the monitor work area ourselves (`work_area()`).
- **Restoring must drop the OS maximize state first** (`set_maximized(false)`),
  otherwise the WM ignores the geometry we set and "restore" does nothing.
- **Hotkeys match `e.code`, never `e.key`.** `e.key` is the character the
  layout produces, so on a Persian/Arabic/Cyrillic keyboard every shortcut
  died. `ui::user_js()` exposes `JarBrowser.hkKey` so the UI matrix can assert
  the mapping.
- **Form controls inherit the theme** (both shells set `color` on
  `input/textarea/select` plus `::placeholder` and `:-webkit-autofill`): an
  unstyled input is BLACK text, which on the dark shell was invisible.
- **`parse_config` / `favicon` never block the UI thread** — the favicon fetch
  runs on the VPN runtime and answers through `UserEvent::FaviconReady`.
- **boringtun: retransmit the handshake on a real timer** (a connect attempt
  encapsulates exactly one data frame, so a frame-counted timer never fires)
  **and repeat `decapsulate` with an empty datagram** until `Done` — that is
  what flushes the packets queued during the handshake.
- **WebSocket control frames are capped at 125 bytes** (RFC 6455); without the
  cap a hostile peer can make us buffer a 16 MB ping.
- **wry's WebKitGTK backend is X11-only** (`build_as_child` returns
  `UnsupportedWindowHandle` on Wayland): always run with `GDK_BACKEND=x11`.

## New invariants since v4.4.103

- **The "act on the sending tab" wrapper must not undo a real tab switch.**
  `tab_msg` sets `w.active = idx` around `chrome_msg`; restore the previous
  index ONLY when the command left `w.active == idx`, then clamp. Forwarded
  Ctrl+Tab and Ctrl+W legitimately move it (blindly restoring left `w.active`
  out of range and killed every toolbar button).
- **`suggest` is internal-only.** It answers with this jar's history and evals
  it into the page, so a web page that can post it can read the whole history.
- **A hotkey needs BOTH `e.isTrusted` and a capability proof.** `isTrusted`
  only stops forged *events*: `window.ipc` is reachable from page JS, so a site
  could post `{cmd:'hotkey'}` itself — and `p` toggles the tunnel, `w` closes
  the tab. `ui::user_js()` injects a one-time pad into the closure (never on
  `window`); `jbl::hotkey_token_ok(sid, n, t)` verifies `t = pad[(n-1)%64] ^
  (n & 0xff)` and rejects a replayed `n` per document id. `vpnopen` is
  internal-only as well.
- **Every webview that gets `USER_JS` must have a `hotkey` handler**: the
  dock takes focus on open, so without the `chrome_msg` arm it swallowed every
  shortcut. The launcher deliberately ignores hotkeys (it has no tab area).
- **Badge files must NOT be in `shelf_signature`** (`sites.json` is rewritten
  on every navigation, which reloaded the launcher every 2s and ate clicks).
  Badges are patched in place via `UserEvent::BadgesChanged`.
- **A section re-injection must remove its previous scripts** (they stack up
  and reset the section's `window`-held state, e.g. the sparkline history).
- **CSS helpers work on BYTES** (`strip_at_rule`, `on_accent`): slicing a
  `&str` at a byte offset inside a multibyte char (the section CSS has
  typographic dashes) panics.
- **`parse_config` must never resolve DNS** — it runs on the UI thread (once
  per saved row per render). WireGuard endpoints stay text and resolve on the
  pump thread.
- **The probe must keep the config's own server as a fallback** and give each
  target its own timeout; requiring the anycast targets made working configs
  fail on networks that block them.
- **`instances.json` writes go through `registry_update`** (advisory lock
  file): read-modify-write from two processes used to drop entries.
- **Tests must not assume a non-root user** (the Debian CI container runs as
  root, where directory permission bits are not enforced) and must not let one
  panic poison `ENV_LOCK` — use `tests::env_lock()`.

## New invariants since v4.4.82

- **Scripts assigned to `innerHTML` never execute.** The launcher renders the
  VPN / Settings sections by injecting a whole page document into a host div;
  everything the section's own `<script>` defined was dead (Connect & save, sub
  import, auto-connect, `VpnUI.push`, `SubDone`). Use
  `ui::section_payload` + `ui::inject_section_js`: scoped CSS, script-free
  markup, then re-create each script as a real `<script>` element. The
  `launcher_full.html` dump page goes through that exact path so the UI matrix
  catches regressions.
- **Injected CSS must be scoped.** A section stylesheet carries `body`,
  `:root`, `.card`, `.btn`, `.empty` — uns scoped it restyles the shelf.
  `ui::scope_css(css, "#sec-vpn")` prefixes every top-level selector (html /
  body / :root collapse onto the scope; at-rules pass through).
- **Internal-page replies go to the TAB webview**, never the chrome strip
  (`Win::page_wv`). The strip is 96px tall and has none of the page DOM —
  replying there made the vault's Show / Copy and the add-form error no-ops.
- **Privileged tab IPC is origin-gated.** `USER_JS` is injected into every tab,
  so any website can post IPC. Only internal pages (`tab.url` empty) may run
  vault / cookie / history / VPN / settings commands; the password pipeline
  derives the host from the TAB's url, never from the payload.
- **Rebuild tabs only when the proxy endpoint changes.** `VpnChanged` fires on
  the proxy flip (connected ↔ not), and `rebuild_all_tabs` skips windows whose
  `tabs_proxy` already matches. Rebuilding on `connecting` / `error` reloaded
  every page for nothing.
- **Tab webview ids are explicit** (`with_id`, `NEXT_TAB_ID`): wry's default id
  is the container HWND / WebView pointer, which the OS recycles, so a queued
  event from a destroyed tab could land on a new one.
- **The tab strip patches nodes in place** (`render()` in `chrome_page`) and
  `sync_tabs` skips identical payloads — a rebuild between mousedown and
  mouseup swallows the click.
- **Keyboard shortcuts are forwarded from the page** (`hotkey` IPC in
  `USER_JS` → `tab_msg`). The chrome strip owns the real handlers but focus
  lives in the tab webview; the forwarder must not steal keys from a focused
  input / textarea.
- **VLESS address types are 1 = IPv4, 2 = DOMAIN, 3 = IPv6.** The E2E server in
  `tests/vpn_e2e.rs` now speaks the real codes — keep them in sync.
- **`security=none` is plaintext** (`tls: None`); `security=reality` is refused
  at parse time (it needs a uTLS-style ClientHello).
- **`allowInsecure` is parsed as a flag** (`1|true|yes|on`, plus the `insecure=`
  alias) — `v != "0"` silently disabled verification for `=false`.
- **The tunnel handle and the inbound share ONE `Arc<Stats>`**; a second block
  made every number the UI showed stay at zero.
- **A failed connect must stop the inbound** (`inbound.stop()`); setting the
  handle's shutdown flag does nothing to the listener's own flag.
- **WireGuard**: the pump thread exits when `shared.closed` is set, `WgStream`
  has a `Drop`, `poll_read` loops instead of returning an empty EOF, the up
  queue is capped (256 KB) with backpressure, and `poll_shutdown` only closes
  the write half.
- **DNS in async code uses `tokio::net::lookup_host`** (`outbound::resolve`) —
  blocking `getaddrinfo` on a 2-worker runtime froze every tunnel.
- **Jars live in `app.jars_dir`**, not `app.exe_dir`: the launcher's own folder
  when writable, else `<root>/browsers` (read-only installs such as the .deb in
  /usr/bin), or `settings.browsers_dir` when set.
- **Windows cannot rewrite a running exe's resources**: launcher self-recolor
  records `settings.launcher_icon_color` and `apply_pending_launcher_icon`
  stamps it at startup. The resource-update handle is closed by an RAII guard
  so an error path can never leave the exe locked (which used to cost the jar
  its family marker).
- **`build.rs` pins the resource language to 0x0409** — otherwise rc.exe uses
  the build host's LANGID and `swap_icon` adds a second group icon instead of
  replacing it.
- **The WebView2 loader DLL is installed atomically and validated by content**
  (two jars starting at once could `LoadLibrary` a half-written file).

## New invariants since v3.10.0

- **`Pending` from a custom `AsyncRead` may only be returned after the
  UNDERLYING stream returned Pending** (the waker must be registered with
  it). `ws.rs::step_head` used to return Pending after partial header
  progress — nobody ever woke the future and large frames deadlocked
  mid-header. Loop until the inner stream itself is Pending.
- **Post-`load_html` evals are lost**: WebView2 replaces the document
  asynchronously, so scripts evaluated right after `load_html` die with
  the OLD document (the fresh-jar toast/busy-clear/pulse vanished this
  way). Anything the reloaded page must know goes INTO the document
  (`reload_launcher(fresh)` injects `window.__jarbFresh`).
- **The chrome webview is CHROME_H (96px) tall and clips**: dropdown-style
  UI that must hang below the toolbar renders in the ACTIVE TAB webview
  (USER_JS `JarBrowser.suggest(...)` — the omnibox suggestion overlay),
  driven by IPC (`suggest`/`sugsel`/`sugclose`), clicks navigate from
  there. Overlay `mousedown` must `preventDefault()` so the omnibox keeps
  focus and the click lands (the blur-close race).
- **Suggestion network replies are stale-checked** (`Win.suggest_q`): the
  query moves on while the engine's autocomplete is in flight; replies for
  abandoned queries are dropped at the event handler.
- **Tests must not deadlock on duplex backpressure**: a 200KB write into a
  small `tokio::io::duplex` while the echo peer writes back blocks both
  sides — size the duplex ≥ both directions (see the ws roundtrip test).
- **Sub URLs are often only reachable THROUGH the tunnel** (region-blocked
  panels): `vpnsub` and `suggest` fetch via `http_get_via_socks` whenever
  a tunnel is connected — never silently fall back to direct (a routing
  surprise is worse than an honest error).
- **Dump tests must leave no state behind**: `set_theme` (and every other
  config-writer) PERSISTS to the sandbox profile; a dark-variant dump
  leaked `theme=dark` into every "light" page of the next run. Any test
  that mutates persisted state restores it before finishing.
- **Brand assets are optimized on the way in**: owner-supplied PNG
  banners land as ~240KB progressive JPEG (1280 wide), logos as ≤512px
  PNG — the repo's asset profile stays in the tens-of-KB range and the
  README loads fast. Always VLM-check that text survives compression.

## New invariants since v3.9.4

- **`bind()` is idempotent per document** (`doc.__jarbBound` guard in
  USER_JS). The launcher calls `JarBrowser.bind(document)` again after every
  `secload` / `refresh_launcher_vpn` — each extra call used to add ANOTHER
  click listener, so duplicate IPC per click COMPOUNDED with every VPN state
  change (connect → 3 listeners → 3 messages), and the second listener made
  the two-step delete confirm fire immediately on the first click. Never
  remove the guard: document-level delegation already covers DOM injected
  later, so one listener per document is all anyone needs.
- **Chrome toolbar clicks resolve `closest('button')`**, never the raw
  `e.target.id`: the toolbar controls carry inline SVG icons and clicks land
  on the `<svg>`/`<path>` — id-matching the raw target made every icon
  click dead (same bug class as the panel's `closest()` rule, shipped
  unfixed in 3.9.0's toolbar redesign because the old text-glyph buttons
  didn't exhibit it).
- **`BeginUpdateResourceW(handle, bDeleteExistingResources)`**: `true` wipes
  EVERY resource — version block, manifest — leaving restamped jars
  metadata-less. `false` merges: our icon ids + group overwrite, everything
  else survives.
- **Handle `ScaleFactorChanged`** or mixed-DPI multi-monitor setups keep
  the window-creation scale forever and mis-lay-out the chrome/webviews.
- **The dump pipeline embeds USER_JS into the HTML** (`<body><script>`),
  so `JARB_DUMP_PAGES` output is fully self-contained: open in any browser
  (or agent-browser) and every flow works — the IPC stub to install is
  `window.ipc = {postMessage: s => log.push(s)}`. `launcher_vpn` dumps with
  the seeded root (configs listed); the matrix script lives outside the repo
  at scripts/ui_matrix.sh of the sandbox (recreate if missing).
- **README editing warning**: brackets in markdown link syntax get eaten
  by display layers — verify link counts with byte-level greps, not by
  eyeballing terminal output (the FA/ZH/RU `history.md` links looked
  "fixed" for three sessions while missing their backticks).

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

## Versioning (the owner's standing rule)

The version number is **computed from the work**, not chosen:

- **every bug fix → `+0.0.1`** (the patch counter; no carry — 12 fixes in a
  release means the patch is 12);
- **every added feature → `+0.1.0`**;
- **when the owner says "add 1 version" / "make it N" → the major becomes N**
  (v4 was requested on 2026-12-05; the release that shipped it is 4.4.82 =
  4 + 4 features + 82 fixes).

Keep the arithmetic reproducible: `history.md` numbers every fix in the
release, and the count in the entry header must equal the patch number. Bump
`Cargo.toml` (build.rs derives the Windows file version from it), the README's
`.deb` filename in all four language sections, and the footer version string.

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
   `jarbrowser_X.Y.Z-1_amd64.deb` and generates default notes (the workflow
   fails when the tag and `Cargo.toml` disagree). Then polish it with
   `gh release edit vX.Y.Z --title ... --notes-file ...`. Notes MUST list:
   what's new, what's fixed, quality (tests / clippy / CI / UI matrix).
6. **Update `history.md` in the same commit**: one entry per release, under
   `## vX.Y.Z — title`, listing everything done in that release (features,
   fixes, quality). Newest first. This is part of the user's standing
   instructions: the file must be updated *exactly like AI_PROMPT.md* every
   time — a release that doesn't appear in history.md is not done.
7. Keep the README's four language sections in sync: the `.deb` filename, the
   version footer and the "what's new" teaser all name the version.
8. If a fix lands without a new tag, it doesn't exist to users — treat
   every user-visible change as a version bump.

## Build & run

```bash
# deps: libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev pkg-config (Debian 12+)
cargo test                            # 88 unit + 4 E2E green
cargo clippy --all-targets            # 0 warnings (Linux AND windows-gnu)
cargo build --release
JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump   # render every page for UI tests
node scripts/ui_matrix.mjs /tmp/pages              # 120 checks, needs `npm i playwright`
node scripts/ui_verify.mjs /tmp/pages              # 53 checks (window, favicons, hotkeys, theme, scrollbars, favorites)
node scripts/screenshots.mjs /tmp/pages /tmp/raw   # then: python3 scripts/screenshots.py
bash scripts/run_ui.sh Zephyr42 "" 10 /tmp/shot.png          # run the REAL window under Xvfb
bash scripts/test_window_linux.sh                            # caption buttons, drag, edge resize
# Windows type-check without a Windows box:
rustup target add x86_64-pc-windows-gnu
cargo check --target x86_64-pc-windows-gnu --all-targets   # needs mingw-w64 for aws-lc-sys
```

`scripts/env.sh` is optional and portable (`JARBROWSER_SYSROOT`); a plain
`apt install` of the webkit dev packages is enough on Debian/Ubuntu.

If the sandbox was recycled: rustup (user-level, no root) + the sysroot
(`apt-cache depends --recurse libwebkit2gtk-4.1-dev` → `apt-get download`
each → `dpkg -x` into `linux-root/sysroot`) — then `source scripts/env.sh`
creates the unversioned `.so` link stubs and everything above works again.
The Windows exe comes from CI (MSVC job) — no local cross toolchain is set
up in the 3.9.4-era sandbox.

Disk discipline: the sandbox has a 10G cap; `target/debug` alone is ~3G —
delete it before Windows builds (`rm -rf target/debug`) when `df -h /` shows
>90%. Never leave the disk full; the sandbox may fail to boot.

## Where things live

- CI artifacts: `dist/JarBrowser.exe` (Windows job) and
  `dist_deb/jarbrowser_<ver>-1_amd64.deb` (Debian job), both attached to the
  release
- `docs/*.png` — screenshots (keep them current per release)
- `scripts/` — all build/test/release scripts (persisted, re-runnable)
- `linux-root/sysroot` — GTK/WebKit sysroot for the Linux build (LOCAL only,
  never a deliverable; it is gitignored)
- GitHub Releases — what the user actually receives

## When you add a feature

1. Put every user-visible string in the page templates in ui.rs /
   vpn_page.rs (English).
2. Add the IPC command to `chrome_msg()` AND the whitelist in `tab_msg()`
   if it can ever fire from a tab.
3. Update the click matrix / tests before you call it done.
4. Rebuild BOTH platforms; zero warnings; zero console errors; then follow
   the RELEASE PROTOCOL above.

## Ideas backlog (parked, not rejected)

- VMess dialing (the parser + ws transport landed in 3.10.0; only the
  protocol encode/decode is missing).
- VLESS REALITY (security=reality parses but will NOT connect — needs a
  uTLS-style fingerprinted ClientHello).
- ss:// (Shadowsocks) parsing + AEAD ciphers.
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
- Reading list (favorites shipped in v4.15.187; a manager with folders /
  drag-reorder is still open).
- Per-jar favicon cache on the newtab grid.
- Light-theme chrome / accent-tinted chrome (dark mode per jar shipped in
  3.10.0; the browser chrome strip itself is always dark today).
- History page: date-range jump, per-day collapse, "most visited" view
  (per-jar history + Ctrl+H + toolbar clock shipped in 3.10.0).

## Hand-off notes from the v4.15.187 session (read this first)

**Owner request:** custom scrollbars instead of the Windows default, the theme
synced with Windows by default plus a "sync with Windows" option, a favorites
section, a loading animation while a site loads, a whole-code bug hunt, and a
README that stops reading like AI slop.

1. **Scrollbars** — `ui::SCROLLBAR_CSS` is injected by both shells. The rule
   that makes it render: no page may set `scrollbar-width` / `scrollbar-color`
   (three declarations were removed: the Edit panel body, the history body and
   the VPN dock strip). The tab strip keeps `scrollbar-width:none` on purpose.
2. **Theme sync** — `App::theme_pref()` is the raw choice (`light` / `dark` /
   `sync`, empty = sync) and `App::theme()` is what a page renders with.
   `os_theme()` caches for 3 s; `JARB_OS_THEME=dark|light` overrides it (the
   unit test and the dump test rely on that). Anything that persisted a theme
   must restore it (the dump test restores `sync`).
3. **Favorites** — `favorites.json` per jar, capped at 500, newest first.
   `favtoggle` / `favremove` / `favorites` are internal-only (token-gated);
   the star state rides in the `sync_tabs` payload (`fav` per tab) so the
   strip's "skip identical payloads" guard still works.
4. **Loading** — `UserEvent::TabLoad(hwnd, bool)` comes from
   `with_on_page_load_handler` (Started / Finished) and from `navigate`
   (optimistic). `Tab.loading` is in the same payload; the chrome strip paints
   a spinner in the favicon slot and a shimmer bar under the toolbar.
5. **The bug hunt** ran as three independent audits (main/lib/platform, UI,
   VPN engine) plus a full read of the tree; every claim was verified in the
   code before it was fixed. The two that mattered: the privileged-IPC race
   and `host_of`'s forged host. Both are now invariants (see above).
6. **README** was rewritten in all four languages: no emoji bullets, no
   inflated adjectives, the merged bullet and the stale Russian `.deb`
   filename fixed, the counts refreshed, and the tour screenshots regenerated
   (`docs/brands/`, including the new `shot-favorites.png`).

**What the next AI should look at first:**

- The ideas backlog is still valid (VMess dialing, REALITY, ss://, UDP/QUIC,
  WireGuard DNS in-tunnel, per-tab VPN, kill-switch, split tunneling,
  light-theme chrome, reading list).
- History / site stats are still written on the UI thread per navigation.
- The local inbound is still unauthenticated on predictable loopback ports;
  a per-process token in the webview proxy URL would close that.

## Hand-off notes from the v4.9.119 session (read this third)

**What this session did** (owner request: fix the VPN white-page bug, the
launcher logo, favicons on the left of the tabs, hotkeys on a Persian
keyboard, invisible typing on the dark theme, theme into Settings, a
Chrome-like title bar, a liquid UI, Linux support, a prettier README — plus a
general bug hunt):

1. **The VPN white-page bug was a WebView2 environment conflict** (see the
   invariants). The fix is structural: one local proxy per process, constant
   endpoint, route switched internally. Do NOT reintroduce per-tab proxy
   configuration or any tab rebuild on a VPN state change.
2. **WebKitGTK ignores/cancels SOCKS5 proxies** in this stack, so Linux now
   uses the inbound's HTTP front-end. Both front-ends share one route and one
   set of stats.
3. **The window is frameless.** Caption buttons, drag and maximize are IPC
   commands (`windrag`, `winmin`, `winmax`, `winclose`) answered by
   `chrome_msg` — and they are NOT in the tab allow-list, so a web page can
   never move or close the window.
4. **Verified on Linux for real**: the app runs under Xvfb
   (`scripts/run_ui.sh`), the window frame was driven with xdotool
   (`scripts/test_window_linux.sh`: maximize / restore / drag / left+bottom
   edge resize / minimize / close all pass), and the page load path through
   the local proxy was confirmed against a local HTTP server.
5. **The page-load probe that caught the Linux bug** — keep it around:
   run the app under Xvfb against an origin server on a NON-loopback address
   (WebKit bypasses proxies for 127.0.0.1), with a cache-busting URL, then
   check the origin's access log and the proxy's `[proxy]` trace:
   `JARB_DEBUG_PROXY=1` prints every dial; `JARB_NO_PROXY=1` gives the direct
   baseline. Kill every stale instance first — the app is single-instance per
   jar, and a leftover window makes a probe look like a failure.
6. **UI verification is two scripts now**: `ui_matrix.mjs` (92 checks, the
   old regression bar) and `ui_verify.mjs` (42 checks for the window, the
   favicons, the key mapping, the theme and the glass). Both need
   `PW_CHROME=/path/to/chrome` when the bundled Chromium is missing, and the
   launch flags `--headless=new --no-sandbox --disable-gpu`.
7. **Windows was cross-verified for real** on this machine:
   `cargo clippy --target x86_64-pc-windows-gnu --all-targets` is clean and
   `cargo build --release --target x86_64-pc-windows-gnu` links a working
   3.6 MB `jarbrowser.exe` (FileVersion 4.9.119.0, launcher icon in `.rsrc`).
   What is NOT covered by that: MSVC-specific behaviour and anything that
   needs a real Windows desktop (hit-testing of the resize gutter, the
   work-area maximize). If CI is red on Windows, start with `work_area()`
   and `set_undecorated_shadow`; if a user reports "I can't resize the
   window", check the gutter and `WM_NCHITTEST` first.

**What the next AI should look at first:**

- **VMess dialing** is still unimplemented (`dial()` returns a clear error);
  `ss://` is rejected at parse; REALITY is refused at parse time.
- **UDP / QUIC** through the tunnel is not supported (HTTP/3 falls back).
- **WireGuard DNS resolves out of tunnel** (the `DNS =` field is parsed and
  unused).
- **Linux VPN routing works** (v4.9.127): WebKitGTK loads pages through the
  HTTP front-end of the local proxy. The v4.9.120 note that said otherwise was
  wrong — its probes were hitting a proxy whose accept loops were never
  polled. If routing ever looks broken again, check the proxy first:
  `ss -ltn` for a growing `Recv-Q`, then `curl --socks5-hostname` /
  `curl -x http://` against both ports, then `JARB_DEBUG_PROXY=1` for the
  `[proxy] … via …` trace.
- **History / site stats are still written on the UI thread** per navigation.
- The ideas backlog is still valid (bookmarks, per-tab VPN, kill-switch,
  split tunneling, light-theme chrome, per-jar favicons for the newtab grid).

## Hand-off notes from the v4.4.82 session (read this second)

**What this session did** (context: continuing on the v3.10.1 tree):

1. Read every file, ran four independent deep reviews (main/lib, UI, VPN
   engine, platform/build) and verified each claim before fixing. 82 fixes +
   4 features; see `history.md` for the numbered list.
2. The two findings that mattered most were *silent feature deaths*, not
   crashes: the launcher's whole VPN manager (innerHTML never runs scripts)
   and every keyboard shortcut (focus lives in the tab, handlers in the
   chrome strip). Both are now covered by the UI matrix
   (`launcher_full.html` + the hotkey checks).
3. Security: privileged tab IPC is origin-gated, the vault host comes from
   the tab's URL, `allowInsecure=false` no longer disables verification,
   https→http sub redirects are refused, `vpn.json` is 0600.
4. VPN correctness: VLESS address types, plaintext `security=none`, shared
   stats, neutral probe target (WireGuard can finally connect), no leaked
   threads/listeners, WS mask panic, empty-frame EOF, chunk-size cap, async
   DNS, handshake timeouts, exact config keys.
5. Packaging: jars fall back to `<root>/browsers` when the exe dir is
   read-only (the .deb works again), correct `.deb` Depends, CI version guard,
   Windows resource language + RAII handle guard, atomic loader install.

**Second pass (v4.4.103):** a fresh review of the above found 21 more defects,
several caused by the first pass — the tab-state wrapper, the `suggest`
history leak, forgeable hotkeys, the dock swallowing shortcuts, the
anycast-only probe and the badge files reloading the launcher. All fixed; the
invariants above are the durable lessons.

**What the next AI should look at first:**

- **VMess dialing is still unimplemented** (the parser + ws transport exist;
  `dial()` returns a clear error). `ss://` is rejected at parse time. REALITY
  is now refused at parse time with a message.
- **UDP / QUIC through the tunnel** is not supported (SOCKS5 UDP_ASSOCIATE is
  refused); HTTP/3 falls back to TCP.
- **WireGuard DNS resolves out-of-tunnel** (the `DNS =` field is parsed and
  unused). A resolver inside the tunnel would need a UDP path.
- **The probe measures a CONNECT round-trip only**; throughput comes from the
  1 Hz counters (which is why the sparkline is honest).
- **History / site stats are still written on the UI thread** per navigation
  (a few ms; fine today, a background writer would be the next step).
- The UI matrix (`scripts/ui_matrix.mjs`) and the screenshot pipeline
  (`scripts/screenshots.mjs` + `.py`) are in the repo now — re-run both after
  any UI change and refresh `docs/brands/`.
- The ideas backlog above is still valid (bookmarks, per-tab VPN, kill-switch,
  split tunneling, light-theme chrome, per-jar favicons).
