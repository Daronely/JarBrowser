# JarBrowser — Release History

> One entry per release, exactly what changed. Update this file in the same
> commit as the release tag (see AI_PROMPT.md — the release protocol requires
> it). Newest first.

---

## v4.15.187 — scrollbars that belong to the app, a theme that follows Windows, favorites, and a loading bar

Four owner requests plus a bug hunt (55 fixes, numbered below).

### 🆕 What you asked for

1. **The scrollbars are ours now.** Every internal page (launcher, start page,
   passwords, history, favorites, settings, VPN) draws its own thin rounded
   thumb instead of the Windows default. Two rules made it work: no page may
   set `scrollbar-width` / `scrollbar-color` any more (Chromium drops
   `::-webkit-scrollbar` the moment one of them is present — that is why the
   tab strip grew a real bar under the "+" button in v4.9.123), and the thumb
   floats with padding inside a transparent track.
2. **The theme follows your computer out of the box.** A new jar starts in
   *sync* mode: dark when Windows is dark, light when it is light
   (`AppsUseLightTheme` in the per-user `Themes\Personalize` key; on Linux
   `GTK_THEME`, then `gsettings color-scheme`, then the GTK theme name). It is
   read at most every few seconds, so a theme switch shows up on the next
   page — no restart.
3. **A "Sync with Windows" option.** Settings → Appearance now has three
   chips: *Light*, *Dark* and *Sync with Windows*. The hint under them says
   which theme the system is on right now.
4. **Favorites.** The toolbar star (or `Ctrl+D`) stars the page in the active
   tab; starred pages appear on the start page with a *See all* link, and the
   Favorites page lists them with search and a two-step remove. Each jar keeps
   its own `favorites.json`.
5. **A loading animation.** A tab that is navigating spins in its favicon
   slot and a shimmer bar runs under the toolbar, driven by the webview's real
   Started / Finished load events (not a guess).

### 🔐 Security

6. **`host_of` cut the userinfo before the authority**, so a redirect to
   `https://evil.tld/x@victim.com` was keyed as `victim.com`: the vault
   autofilled the victim's login into the attacker's document, and history /
   site stats were filed under the wrong site.
7. **Privileged tab IPC was gated on "is the tab URL empty?"** — and
   `render_internal` clears that the instant you click Passwords / History /
   Settings, while the hostile document is still running and draining its
   queue. Every internal render now embeds a one-time 128-bit token that
   privileged messages must carry; a web page never sees one.
8. **A page could overwrite the vault entry for its own host** by posting
   `pwdsave` / `pwdnever` itself. Both now require the save bubble Rust
   actually offered (same host, same password).
9. **The hotkey proof could be forged from one observed `(n, t)` pair.** `n`
   must now rise by exactly one per document and the pad index is bound to
   the document id.
10. **`window.JarBrowser.ID` handed every website the jar's absolute profile
    path** (OS username, home directory, install layout).
11. **A percent-decoded CR/LF in a subscription's `path=` / `host=`** injected
    headers into the WebSocket upgrade.
12. **A redirect `Location` with a CR/LF** injected headers into the
    subscription / suggestion fetch.
13. **An `https://` absolute-URI request to the local HTTP front-end** was
    forwarded in cleartext to port 80.

### 🫙 Launcher and jars

14. **`list_instances` rewrote `instances.json` on every read** (lock + atomic
    write), and the shelf fingerprint hashed that file's mtime — so the
    launcher reloaded itself every two seconds and ate clicks. Reads no
    longer write, and the fingerprint only hashes family exes.
15. **A hand-copied jar (`My Jar.exe`) was listed under its raw stem** while
    it reads `profiles/My_Jar`: its badges showed 0 and Delete removed the
    wrong folder. Names are sanitized and the exe is resolved by scanning.
16. **`delete` / `rename` / `setcolor` accepted any IPC string as a jar name**;
    path-like names are refused.
17. **`www.` was stripped repeatedly** (`www.www.a.com` → `a.com`,
    `www.com` → `com`).
18. **Toasts fired right after a launcher reload were lost** — every rename,
    recolor and delete confirmation, and every error. They now ride inside the
    reloaded document.
19. **The resize gutter and the caption state survived an OS restore**
    (Win+Down, a tiling WM).
20. **"Restore" after an OS maximize re-applied the maximized geometry.**
21. **`CREATING` was only cleared on the success path**, so one panic killed
    "New jar" for the session.
22. **"Copy path" toasted success even when the clipboard write never
    happened.**

### 🎨 UI

23. **`VARC5` / `VARC8` were never substituted**: every jar card's accent
    halo, the glyph gradient and the launch glow were dropped by the CSS
    parser.
24. **The launcher VPN / Settings primary buttons hard-coded `#131318` on the
    accent** — about 2.6:1 contrast on the darker palette entries.
25. **`closeSug()` left the suggestion debounce timer running**, so Escape or
    Enter inside 160 ms re-opened the dropdown over the page you navigated to.
26. **History rows printed the timestamp twice.**
27. **History search could not match a URL** (the omnibox could).
28. **The jar name was HTML-escaped twice** in the start page and VPN titles.
29. **The vault's Add / Cancel buttons carried `data-cmd` attributes** no
    handler answers.
30. **Autofill's retry budget was a closure variable**: after seven
    password-less navigations an SPA never autofilled again.
31. **Autofill filled "new password" fields with the old password.**
32. **The Edit panel stayed in the tab order while closed** (an invisible
    "Delete this browser…" was reachable) and had no focus trap.
33. **The chrome strip's hotkey handler had no `isTrusted` / text-field
    guard.**
34. **`copytext` was missing from the tab IPC whitelist.**
35. **`favremove` was not two-step armed.**

### 🛰 VPN engine

36. **WireGuard's pump spun at 100% CPU (and leaked its thread)** when
    smoltcp's send buffer was full — `send_slice` returns `Ok(0)`.
37. **The pump closed the TCP socket on FIN before the queued browser bytes
    were flushed.**
38. **The tunnel→browser queue was unbounded**: a stalled tab grew it to
    hundreds of MB.
39. **A failed proxy self-test leaked both listeners and their ports** for
    the life of the process (`Inbound` had no `Drop`).
40. **A failed probe left the dead tunnel installed**, so the next
    network-mode change routed traffic into it.
41. **`vpn.json` was only `0600` when created**; an existing file kept its
    mode.
42. **A failed connect left the dock and the launcher section on
    "Connecting…" forever** — the error text was unreachable.
43. **`vpnsub` fetched the subscription in a jar tab and then dropped the
    result.**
44. **SOCKS5 handshake reads (methods, address, port) had no timeout.**
45. **The HTTP front-end and the upstream-proxy chain** read the head
    byte-by-byte with a per-read timeout only (slow-loris).
46. **SOCKS5 credentials longer than 255 bytes were truncated with `as u8`**,
    desyncing the auth frame.
47. **A SOCKS5 upstream that selects user/pass** was answered with empty
    credentials.
48. **DNS lookups ran outside every timeout.**
49. **The WebSocket upgrade had no timeout.**
50. **`poll_shutdown` could truncate the close frame** and shut the TCP write
    half down mid-frame; a queued pong could be stranded forever.
51. **`PersistentKeepalive = 0` was silently turned into 25.**
52. **A subscription serving a lower-cased WireGuard conf** imported
    "0 configs, 0 skipped".
53. **Port `:0` configs parsed cleanly** and could never connect.
54. **`NetMode::uses_local_proxy` was dead code** whose test asserted
    behaviour the app does not have.

### 🧱 Platform and build

55. **The WebView2 loader's retry path wrote the DLL in place** — two jars
    starting at once could map a half-written DLL.
56. **`workflow_dispatch` could never pass the tag/version guard.**
57. **`Cargo.toml` did not enable `Win32_System_Registry`** for code that
    already used it.
58. **`QUIT_REQUESTED` could never be observed.**
59. **The dump test's favorites seed toggled them off on the second run.**
60. **`rename_and_recolor_pipeline` ran against the real data root** (or
    whatever `JARBROWSER_HOME` the previous test leaked).

*(The patch counter is 55 because items 1–5 are the features.
`4.11.132` + 4 features + 55 fixes = `4.15.187`.)*

### 🧪 Quality

- **88 unit + 4 E2E green** (new: theme sync, favorites, `host_of` forgery,
  sanitized jar names, hotkey succession, port 0 / ws-injection parsing,
  `https://` absolute-URI refusal, lower-cased WireGuard sub), clippy 0
  warnings on Linux *and* for the Windows target, **120-check UI matrix +
  53-check verify suite** green.
- Screenshots in `docs/brands/` regenerated from the current pages.

---

## v4.11.132 — one launcher, a tray, and a network switch that actually switches

Three owner requests plus a bug hunt.

### 🪟 Opening the app twice

1. **A second copy no longer fails with a baffling error** — it says what is
   going on. Two processes shared one profile's WebView2 user-data folder with
   different browser arguments, which WebView2 refuses, so the second copy
   produced a window that could not build a tab (or nothing at all). There is
   now a per-profile single-instance lock (`profiles/<name>/instance.lock`
   holding the PID): the launcher says *"The launcher is already open — bring
   it to the front, or look for it in the system tray"*, a jar says *"The jar
   "X" is already open"*, and the launcher plus any number of different jars
   still run side by side.
2. **A crashed process cannot lock you out forever.** The lock is only
   honoured while its PID is alive; a dead PID is treated as stale and taken
   over. The liveness check distinguishes *no such process*
   (`ERROR_INVALID_PARAMETER`) from *access denied* — treating every failure
   as "alive" would have blocked startup permanently after a crash.

### 🧈 Closing the launcher

3. **The X button now puts the launcher in the system tray** (Windows): the
   window hides, the process keeps running, and the tray icon brings it back
   (left click) or quits for real (right click → Quit). Jar windows still
   close normally — that is how you close a browser. `JARB_NO_TRAY=1` keeps
   the old "close = quit".

### 🌐 "I switched the network mode and nothing happened until a restart"

4. **Switching the Network mode is instant now — no restart, ever.** All three
   modes run the *same* local proxy and differ only in the route inside it, so
   changing the mode applies to the very next connection and no window is
   rebuilt. The old "System internet needs a restart" caveat is gone.
5. **System internet really follows your computer.** It reads the OS proxy
   settings (Windows: the per-user `Internet Settings` key — `ProxyEnable`,
   `ProxyServer` incl. per-scheme entries, `ProxyBypass`; Linux: the `*_proxy`
   env vars) and chains through it with `CONNECT` (or SOCKS5 when the OS says
   socks), honouring the bypass list, loopback and `<local>`. With no proxy
   configured it dials directly, which still follows the system routing table
   — so a TUN-based system VPN is used either way. A PAC script is *not*
   evaluated (that needs a JS engine); `JARB_NO_PROXY=1` remains the escape
   hatch, since it leaves the webviews on the OS stack entirely.

### 🐛 Found while hunting

6. **`start_local_proxy` could deadlock inside a runtime** — the new
   "prove it serves" gate spawned work on the runtime and then blocked the
   calling thread waiting for it. It is `async` now (main drives it with
   `vpn_rt.block_on`, which is also what makes the binds land on the runtime
   that polls the accept loops).
7. **The network mode was applied before the proxy existed**, so the first
   connections ignored it — `start_local_proxy` now applies the mode the
   moment the listener is up, and a test asserts the mode→route mapping
   (`set_mode_switches_the_served_route_immediately`).
8. **Linux showed nothing when a second instance was refused** (stderr only,
   invisible from a `.desktop` launcher): it now also tries `zenity` and
   `notify-send`.

### 🧪 Quality

- **84 unit + 4 E2E green** (new: mode→route, OS-proxy parsing + bypass,
  chaining through an upstream proxy, stale-lock takeover), clippy 0 warnings
  on Linux *and* for the Windows target, 101-check UI matrix + 42-check verify
  suite green.
- Verified on a real window: a second launcher and a second copy of the same
  jar are both refused with the right sentence, a dead PID in the lock does
  not block startup, and in *System internet* mode the traffic really goes
  through the OS proxy (the fake upstream logged `CONNECT jarbtest2.local:8124`
  while the page loaded).

---

## v4.10.127 — three ways to reach the internet

**Owner request:** "when I hit VPN it does not connect to my *system* VPN — give
me a setting with three modes: (1) system internet, so my own VPN is used,
(2) no VPN like now, (3) the app's VPN for this browser only."

1. **A new Network setting with exactly those three modes**, shared by the
   launcher and every jar (it lives in the installation's `settings.json` and
   appears on both settings pages):
   - **System internet** — the app starts **no proxy of its own**, so the
     webviews use the OS network stack: a system VPN (TUN), a system proxy and
     PAC/WPAD are all honoured. This is the mode to pick when your VPN lives
     outside JarBrowser.
   - **No VPN** — our local proxy dials out directly and the webviews ignore
     the OS proxy: no VPN of any kind, not even the system's. (What the app
     always did.)
   - **Browser VPN** — a config from the VPN panel routes *this browser only*;
     the rest of the machine is untouched.
2. **Switching between "No VPN" and "Browser VPN" is instant** — both use the
   same local proxy, and only the route inside it changes (no window is ever
   rebuilt). Switching to or from **System internet** needs a restart, because
   the proxy endpoint is baked into every window; the app says so in a toast.
3. **A tunnel can only come up in "Browser VPN" mode.** Connecting from the
   panel in the other two modes is refused with a clear message instead of
   silently doing nothing, auto-connect is skipped, and switching *to* "No VPN"
   disconnects a tunnel that is still up.
4. `JARB_NO_PROXY=1` still forces the "system" behaviour for a single run.

**Verified on a real window, all three modes:**

| mode | local proxy | proxy traces | page |
|---|---|---|---|
| No VPN | up | yes | loads through it (`?cb=direct…` → 200) |
| Browser VPN | up | yes | loads through it (`?cb=tunnel…` → 200) |
| System internet | **not started** | none | loads on the OS stack (`?cb=system…` → 200) |

**Quality:** 81 unit + 4 E2E green (new: network-mode parse/default/round-trip),
clippy 0 warnings on Linux *and* for the Windows target, 101-check UI matrix
(the Network card must offer the three modes, exactly one active, and a click
must send `netmode`) + 42-check verify suite green.

---

## v4.9.127 — the proxy that was never listening (this is why "no internet")

**Reported:** "I have internet — my own browser works — but this browser says
*not responding* and has no internet, and I have not even turned the VPN on."

**That was the always-on local proxy, and it was dead on every platform since
v4.9.119.** On Windows every webview is pointed at it, so a dead proxy means
*no page ever loads* — while every other browser is fine. The cause is a
one-line runtime mistake:

1. **The listeners were bound on a throwaway runtime.** `start_local_proxy`
   created a temporary current-thread runtime just to `await` the binds, then
   spawned the accept loops on the VPN runtime. A `TcpListener` registers with
   the IO driver of the runtime it was created in — so both listeners were
   registered with a driver that was dropped the moment the function returned.
   `accept()` never became ready: connections piled up in the kernel backlog
   (verified: `Recv-Q` growing, `curl` through both front-ends timing out at
   12 s, **no** `[proxy]` trace ever printed) while a sibling timer task on
   the same runtime ticked happily. The binds now happen **on the runtime that
   drives the loops**.
2. **A bound port proves nothing — so the app now proves the proxy serves
   before any webview is pointed at it.** `Inbound::self_test` runs both
   front-ends end to end (SOCKS5 greeting + CONNECT + payload, HTTP CONNECT +
   payload, against a loopback echo target) and is **hard-bounded at 5 s**. If
   it fails, the app browses directly and logs why: a broken proxy can never
   take the browser offline again. Two tests cover it (it passes on a live
   inbound; it must fail on a listener nobody accepts, without hanging).

### 🐧 And the Linux "WebKitGTK can't use a proxy" story was wrong

3. **Linux windows use the local proxy again — VPN routing works on Linux.**
   Every probe behind the v4.9.120 conclusion was hitting the dead listener
   above (including the `http_proxy` env-var one). With a live proxy,
   WebKitGTK loads a page straight through the HTTP front-end: verified with a
   cache-busted URL against a real origin server (`GET /?cb=… → 200`, page
   painted, `[proxy] … via direct` in the trace) and `curl` through **both**
   front-ends returning 200. The v4.9.120 workaround (Linux browses direct,
   VPN Windows-only) is therefore gone, and `JARB_NO_PROXY=1` remains the
   opt-out.
4. The startup log now names the front-end the webviews actually use, and the
   "tunnel is up but this window browses directly" toast is gone with the
   limitation it described.

### 🧪 Quality

- **80 unit + 4 E2E green** (two new inbound tests for the self-test gate),
  clippy 0 warnings on Linux *and* for the Windows target, 97-check UI matrix
  + 42-check verify suite green.
- Verified on a real window under Xvfb: a page loads **through** the local
  proxy (origin log + proxy trace + painted page), and both front-ends answer
  `curl`.

---

## v4.9.123 — the jar that has to show up, and a start page that stops shouting

Three owner-reported things, all of them about the app getting in its own way.

### 🫙 A new jar has to appear in the launcher

**Reported:** "I add a jar, it never shows up in the launcher — but it *is* in
the jar folder, and it doesn't work."

On Linux this never reproduced (the jar was created, marked, listed and
launched, verified end to end under Xvfb), which is exactly the point: the
only Windows-specific step in the create flow is the **icon swap**, and that
step rewrites the exe — including the trailing family marker that *is* the
jar's membership in the launcher. Everything that could go wrong there is now
contained:

1. **`ensure_marker()`** — verify the marker, append it if it is missing, and
   retry for ~0.5 s (Windows can hold a just-rewritten exe for a moment). Used
   after every copy, every icon swap, every rename.
2. **`create_instance` verifies its own result** before it reports success: a
   jar that cannot be marked is removed and reported, never left behind as a
   phantom file.
3. **The icon swap can no longer cost the jar.** A failed swap is logged, the
   marker is re-verified, and if the exe is still unusable the jar is
   **resealed** from the known-good launcher exe — a jar with the default icon
   beats an invisible jar that refuses to start.
4. **`swap_icon` no longer double-closes its resource handle** (a committed or
   failed `EndUpdateResourceW` consumes the handle; the drop path used to call
   it again), and it now *returns an error* when the marker cannot be
   restored instead of silently reporting success.
5. **A registered jar whose marker read fails is still listed** — and repaired
   — instead of being hidden. The launcher exe itself is unmarked *by design*
   and is explicitly excluded, so it can never be mistaken for a damaged jar.

### ➕ No scrollbar under the "+" button

6. **The new-tab "+" lived inside the scrolling tab strip**, and Chromium
   ignores `::-webkit-scrollbar` the moment the standard `scrollbar-width` /
   `scrollbar-color` properties are set — so `scrollbar-width:thin` drew a real
   horizontal bar right under the button. The strip is now `scrollbar-width:
   none` (wheel/trackpad scrolling still works) and the **"+" moved out of the
   strip** into the caption row, so nothing can ever render under it and it can
   no longer scroll out of reach.

### 🧹 The start page stopped shouting

7. **Everything below the search bar on the new-tab page is gone**: the row of
   VPN / History / Passwords / Site data / Settings buttons, the "N logins
   saved" line and the "This jar lives at …" footer. What remains is the logo,
   the jar's name, the search bar, the engine chips and the most-visited
   tiles. Every removed action is still one click away in the toolbar.

### 🧪 Quality

- 78 unit + 4 E2E green, clippy **0 warnings** on Linux *and* for the Windows
  target, 97-check UI matrix + 42-check verify suite green (the matrix now
  asserts the "+" is outside the strip, that the strip has no scrollbar, and
  that the start page has no button row).
- Verified on a real window under Xvfb: create a jar → it appears in the
  shelf, its marker is at the tail, and it opens a **browser** window; the
  start page renders with no button row.

---

## v4.9.120 — Linux can browse again (the proxy that WebKitGTK refuses)

**One fix, and it is a bad one to have shipped: on Linux, v4.9.119 could not
open a single page.** The new always-on local proxy was handed to every
webview on every platform, and WebKitGTK cancels *every* page load the moment
any proxy is configured — so a Linux user got a browser that showed the URL
and nothing else.

1. **Linux windows no longer get a webview proxy at all.** The local listener
   still runs (the VPN engine, its stats and the dock are unchanged), but
   `proxy_config()` is only applied on Windows. Linux browses directly.
2. **A connect on Linux now says so out loud** instead of pretending to route:
   "Tunnel is up, but Linux WebKitGTK cancels page loads when a proxy is set —
   this window still browses directly."

**How it was found (and why the HTTP front-end was not the answer):** three
clean runs under Xvfb against a local origin server on a non-loopback address,
each from a fresh process:

> ⚠️ **Correction (v4.9.127): the diagnosis below was wrong.** WebKitGTK does
> *not* cancel loads when a proxy is configured — the local proxy itself was
> dead (its listeners were bound on a runtime that had already been dropped,
> so `accept()` never became ready). Every probe in this table was hitting a
> listener that never answered. With a live proxy, WebKitGTK loads pages
> through it perfectly, and Linux VPN routing works. See v4.9.127.

| configuration | origin request | proxy contacted | page |
|---|---|---|---|
| `JARB_NO_PROXY=1` (direct) | yes | – | renders |
| wry `ProxyConfig::Socks5` (v4.4 behaviour) | no | no | blank |
| wry `ProxyConfig::Http` (v4.9.119) | no | no | blank |
| `http_proxy` / `https_proxy` env (libsoup) | no | no | blank |

The proxy is never even dialled — the load dies inside WebKitGTK before any
socket is opened, with *both* schemes and with libsoup's own env-var resolver,
with and without a D-Bus session. An earlier "it works" reading was a cached
render; a cache-busted URL proved it. The startup log now states this, the
README's Linux FAQ says it plainly in all four languages, and the v4.9.119
release notes were corrected.

**Quality:** 78 unit + 4 E2E green, clippy 0 warnings on Linux *and* for the
Windows target, 92-check UI matrix + 42-check verify suite green, and the
Linux window was re-driven end to end (fresh, cache-busted page load
verified against a real origin server).

---

## v4.9.119 — the liquid release: your own window, real favicons, and a VPN that stops breaking tabs

**The owner asked for eleven specific things. All eleven are in. The one that
mattered most was a *silent feature death*: turning the VPN on made every new
tab fail to build, so the window went white and no tab could ever open again.**
Version math per the owner's standing rule: 5 features × 0.1.0 on top of the
previous minor (4 → 9), 15 fixes on top of patch 104 (→ 119).

### 🔴 The bug that should have been impossible

1. **"VPN on → white page, new tabs never open."** Every webview was created
   with a *different* WebView2 environment depending on the VPN state
   (`--proxy-server=socks5://…` vs. nothing), and WebView2 refuses a second
   environment for the same user-data folder with different browser arguments.
   So the moment the tunnel came up, `build_as_child` failed for every new
   tab — and the rebuild path had already cleared the old ones. There is now
   **one local proxy per process**, bound before the first webview, with an
   endpoint that never changes; the route (direct / tunnel) is switched
   *inside* the listener.
2. **Connecting no longer reloads a page.** Because the route flips inside the
   proxy, no tab is ever rebuilt: scroll position, forms and video state
   survive a connect, a disconnect and a failed attempt.
3. **The Linux VPN never worked** — WebKitGTK *cancels every page load* when
   it is handed a `socks5://` proxy URI (verified under Xvfb: the tab title
   arrives and the body never paints). This release added an **HTTP-proxy
   front-end** on the same route for Linux (Windows keeps SOCKS5, no DNS
   leak) — **which turned out not to be enough**: see v4.9.120, where the
   Linux webviews had to stop using the proxy altogether.
4. **A tab that fails to build says so** instead of vanishing (it used to be
   a line in `crash.log`).
5. **The chrome strip's initial bounds** were outside the new resize gutters
   (a one-frame layout glitch on every window).

### 🪟 The window is yours now

6. **Frameless, with our own caption row** — brand · tabs · `+` · drag area ·
   min / max / close, all in one row like Chrome. Drag it, double-click to
   maximize, resize from any edge or corner (a 6 px gutter around the
   webviews is where the OS hit-test lives — a child webview swallows the
   mouse, so the parent would never see it).
7. **Maximize fills the monitor's WORK area** on Windows (a frameless OS
   maximize covers the taskbar) and **restore drops the OS state first** —
   restoring without that did nothing at all on Linux (the WM ignores
   geometry on a maximized window).
8. **Wayland sessions could not start the app**: wry's WebKitGTK backend can
   only build X11 child webviews, so the chrome strip failed to exist. It now
   runs on X11 (XWayland on Wayland) unless you pick a backend yourself.

### 🖼 Tabs, keys and colours

9. **Real site favicons** in the tabs, left of the title — fetched through the
   same route as the page (i.e. through the tunnel when it is up), validated
   by magic bytes, cached per host, with the coloured letter tile as the
   fallback.
10. **Shortcuts work on any keyboard layout.** They were matched on `e.key`,
    which is the *character* the layout produces — on a Persian keyboard
    `Ctrl+H` arrives as "ه" and every shortcut silently died. They are bound
    to `e.code` (the physical key) now.
11. **The dark theme no longer swallows what you type.** Unstyled inputs
    default to black text; on the dark shell that was invisible. Every form
    control inherits the theme (placeholders and autofill included).
12. **The light/dark switch moved into Settings** (new *Appearance* card);
    the toolbar button and the start-page floating button are gone, and the
    `theme` command takes the wanted value instead of only toggling.
13. **A stale suggestion reply** no longer re-opens the omnibox dropdown over
    the page you just navigated to.
14. **`host_of` dropped the userinfo**: `https://user:pw@host/x` keyed the
    vault, the history and the site stats by "user".

### 🛰 VPN engine

15. **WireGuard retransmits its handshake.** The old counter only advanced
    when a *data* frame was encapsulated, and a connect attempt produces
    exactly one (the SYN) — a lost initiation was never retried and the tunnel
    hung. It is a real 2 s timer now.
16. **boringtun's queued packets go out**: `decapsulate` is repeated with an
    empty datagram, as its docs require, so the SYN that waited for the
    handshake is actually sent.
17. **WebSocket control frames are capped at 125 bytes** (a hostile peer could
    make us buffer a 16 MB "ping").
18. **The HTTP client's response head is bounded as a whole**, not per byte
    (a slow-loris peer kept the task alive forever).

### ✨ New

- 🪟 **Your own window chrome** (see above) — on both platforms.
- 🖼 **Real favicons** (see above).
- 💧 **Liquid glass UI** — translucent cards, nav and search, spring
  transitions, a sheened "New jar" button, a drifting aurora behind the
  launcher; internal pages animate too.
- 🎨 **Appearance in Settings** — the theme switch, where it belongs.
- 🔗 **Open a URL in a jar from the command line**: `Crimson7.exe
  https://example.com` (also what the launcher could use for "open link in
  this jar").

### 🧪 Quality

- 78 unit + 4 E2E tests green (new: direct-route roundtrip through the local
  proxy, HTTP CONNECT + absolute-URI GET, route switch keeps the listener
  alive, favicon link parsing and magic-byte validation, host_of userinfo).
- `cargo clippy --all-targets`: 0 warnings.
- Headless UI: **92-check matrix + 42-check verify suite, all green**, zero
  console errors.
- The real window was driven under Xvfb: maximize, restore, caption drag,
  left/bottom edge resize, minimize and close all verified
  (`scripts/test_window_linux.sh`).

---

## v4.4.104 — the second pass: regressions from the first, and the leaks behind them

**A fresh review of v4.4.82 found 22 more defects — several of them *caused by*
the first pass. All fixed. Version math: 82 + 22 fixes = patch 104 (4 features
in the minor, unchanged).**

### 🔴 Regressions the first pass introduced

1. **Ctrl+Tab / Ctrl+W from a page corrupted the tab state.** The new
   "act on the sending tab" wrapper restored `w.active` unconditionally, so a
   forwarded Ctrl+Tab switched the visible tab and then reverted the index
   (omnibox + navigation pointed at a hidden tab), and Ctrl+W on the last tab
   left `w.active` past the end — every toolbar button went dead. The wrapper
   now restores only when the command did not move the active tab, and clamps.
2. **`suggest` in the web-page allow-list leaked the jar's history.** The
   command answers with this jar's titles + URLs and evals them into the page,
   so a hostile site could dump the whole history by probing 2-char prefixes
   (and reading the reply). It is internal-only now.
3. **A page could forge hotkeys.** The forwarder accepted synthetic
   `keydown` events, so any site could open/close tabs and drive the dock. It
   now requires a trusted event; `vpnopen` is internal-only too.
4. **The VPN dock swallowed every shortcut.** It takes focus on open and has
   `USER_JS`, but its forwarded hotkeys had no handler — `chrome_msg` now has a
   `hotkey` arm (browser windows only).
5. **"Clear cookies" stopped removing parent-domain cookies** (the subdomain
   fix flipped the match and dropped the apex case). It now matches the host,
   its subdomains *and* its parent domain.
6. **The new probe made working configs fail**: it required reaching
   1.1.1.1/8.8.8.8/9.9.9.9, and one blackholed target ate the whole budget.
   Each target now has its own 6s timeout, the config's own server is the last
   resort, and the error says what actually went wrong.
7. **The launcher reloaded itself on every page load.** The badge files were
   added to the shelf fingerprint, and `sites.json` is rewritten on every
   navigation — so the 2s watcher reloaded the page (eating clicks, resetting
   the search box and the injected VPN section). Badges are now patched in
   place (`UserEvent::BadgesChanged`).
8. **Section re-injection stacked `<script>` nodes and wiped the sparkline**
   on every VPN state change. The previous injection's scripts are removed and
   the traffic history lives on `window`.
9. **The scoped CSS still shipped the ~100 KB `@font-face`** on every
   injection, and `scope_css` did not recurse into `@media` blocks (nor skip
   strings/comments while matching braces).
10. **`strip_at_rule` panicked** on the section CSS's typographic dashes
    (byte slicing) — introduced and fixed inside this release; the dump test
    now starts from a clean sandbox so a failed run cannot poison the next.

### 🛡 Deeper fixes

11. **WireGuard endpoints stay text** and are resolved on the pump thread.
    Resolving in `parse_config` meant a blocking `getaddrinfo` on the UI
    thread — once per saved row on *every* launcher/dock render.
12. **The VLESS address-type test now asserts on the bytes the dialer
    writes** (it used to check a throwaway copy — exactly how the swapped
    codes shipped green).
13. **A malformed VLESS UUID is refused** with a message instead of being sent
    as an all-zero uuid.
14. **`vpn.json` is created 0600** (the chmod-after-write left a
    world-readable window).
15. **`instances.json` read-modify-write is serialized** by a lock file: two
    jars starting together (or a background recolor racing the UI thread) could
    drop each other's entries and re-randomize a color.
16. **Case-only renames work on Windows** (the new "don't inherit a foreign
    profile" guard compared paths case-sensitively).
17. **Launch dedupe only records successful launches** (a failed attempt used
    to swallow the retry) and cannot poison-panic.
18. **`tabs_sent` is invalidated** when the chrome document is replaced.
19. **`on_accent` is byte-safe** (a 6-byte non-ASCII accent used to panic).
20. **The env-lock in tests no longer cascades**: one panicking test took seven
    unrelated tests down with it, and the read-only-folder test now skips when
    it runs as root (which is exactly how CI caught it).
21. **UI matrix additions**: synthetic-keydown rejection and dock hotkey
    forwarding (91 checks).
22. **Hotkeys now carry a capability proof.** `e.isTrusted` stops forged
    *events*, but `window.ipc` is reachable from page JS, so any site could
    still post `{cmd:'hotkey'}` directly — and `p` toggles the VPN tunnel
    while `w` closes the tab. Every document now proves a hotkey with a
    process-wide one-time pad that lives only inside the injected closure
    (`ui::user_js()`), with a per-document counter so a captured proof can
    neither be replayed nor extended. A bare post is refused and logged.

### 🧪 Quality

- 71 unit + 4 E2E green, clippy 0 on Linux and windows-gnu, UI matrix
  **91/91**, `cargo check --target x86_64-pc-windows-gnu --all-targets` clean.

---

## v4.4.82 — The hardening release: the bugs that were hiding in plain sight

**The user asked for a bug hunt, a UI polish pass and a version bump to 4. We
read every file, found 82 real defects — several of them *entire features
that silently did nothing* — and fixed all of them. Version math per the
owner's standing rule (see AI_PROMPT.md → "Versioning"): major 4 (owner's
"+1 version") + 4 features × 0.1.0 + 82 fixes × 0.0.1.**

### 🔴 The ones that should have been embarrassing

1. **The launcher's VPN manager was dead.** Sections are injected with
   `innerHTML`, and **scripts inserted that way never execute** — so "Connect
   & save", the subscription import, the auto-connect checkbox, `VpnUI.push`
   (live stats) and `SubDone` were all inert. You could not add a VPN config
   from the launcher *at all*. Sections now inject scoped CSS + script-free
   markup and re-create their scripts as real `<script>` elements.
2. **The injected section stylesheet restyled the whole launcher** (`body`,
   `:root`, `.card`, `.btn`, `.empty` landed in the parent document). Every
   section stylesheet is now scoped to `#sec-vpn` / `#sec-settings`
   (`ui::scope_css`), and a dump page (`launcher_full.html`) exercises the
   real injection path so the headless matrix covers it.
3. **"Show" on a saved password did nothing** — the reply was evaluated in the
   96px chrome strip, which has none of the vault's DOM. Same for "Copy",
   "Copy user" and the add-login error. They now answer in the tab that owns
   the page (and the clipboard path verifies the copy actually happened).
4. **Every VPN state change rebuilt every tab** — connect reloaded each page
   *twice* (connecting, then connected) and a failed attempt reloaded it
   again, destroying scroll position, forms and video state. Tabs are now
   rebuilt only when the SOCKS5 endpoint actually changes.
5. **Keyboard shortcuts were dead** unless the omnibox had focus: the handlers
   live in the chrome strip, but focus lives in the tab webview. `USER_JS`
   now forwards Ctrl+T/W/H/J/P/R/L, Ctrl+Tab and Alt+←/→ from the page.
6. **The `.deb` could not create jars** — the launcher installs into
   `/usr/bin`, so every shelf operation failed with EACCES. Jars now live in
   `<root>/browsers` whenever the launcher's own folder is not writable (and
   `settings.browsers_dir` is finally honored).
7. **A hostile web page could drive privileged commands.** `USER_JS` is in
   every tab, so any site could post `clearcookies`, `pwddel`, `clearhistory`,
   `vpndelete`, `vpnconnect` (route the browser through *its* server) or
   `pwdsave` for another host. Privileged commands now require an internal
   page, and the vault host always comes from the tab's own URL.
8. **VLESS never worked against a real server for domain targets** — the
   address-type bytes were swapped (2 = domain, 3 = IPv6 in the spec; the code
   sent the reverse). The E2E test server mirrored the same mistake, which is
   why CI was green.
9. **WireGuard configs could never connect**: the readiness probe
   TCP-connected to the config's own *UDP* endpoint. It now probes a neutral
   anycast target, with a timeout.
10. **VPN statistics were always zero** — the tunnel handle and the inbound
    each owned a separate counter block; only the inbound's was ever written.

### 🔐 Security

11. `allowInsecure=false` **disabled** certificate verification (the check was
    `v != "0"`), and the `insecure=1` alias panels emit was ignored.
12. Subscription fetches no longer follow an https → http redirect.
13. `vpn.json` (WireGuard private keys, trojan/socks passwords) is written
    0600 on Unix.
14. Privileged IPC is origin-gated (see #7) and blocked attempts are logged.
15. Handshake reads are bounded by timeouts — a silent peer can no longer park
    a socket forever.

### 🛰 VPN engine

16. VLESS `security=none` stays plaintext (it was always TLS-wrapped).
17. `security=reality` is refused at parse time with a real message instead of
    an opaque TLS error.
18. VLESS response addons are consumed (they used to leak into the payload).
19. A failed connect stops the inbound listener — the port and the accept
    loop used to leak forever.
20. Connect failures surface the real reason; the UI no longer sits on
    "Connecting…" forever.
21. `connect()` no longer parks its thread on `pending()` — every connect used
    to leak a thread and a runtime.
22. The WireGuard pump thread exits when its stream closes (it never did), and
    `WgStream` has a `Drop`.
23. `WgStream::poll_read` no longer reports a spurious EOF when data arrives
    between the queue check and the waker registration.
24. The browser→tunnel queue is capped (256 KB) with real backpressure.
25. A half-closed WireGuard stream keeps delivering the response direction.
26. An unresolvable WireGuard target errors instead of silently dialling
    127.0.0.1 inside the tunnel.
27. A masked WebSocket frame from a server no longer panics (`key[4]`) — with
    `panic = abort` that killed the whole app.
28. An empty WebSocket data frame no longer reads as EOF.
29. Queued pongs are flushed on an idle tunnel; the close frame is sent once.
30. A hostile chunk size is rejected before allocating (4 GB / capacity
    overflow).
31. A sub URL with a query but no path keeps its token (`GET /` → `GET /?…`).
32. Hosts longer than 255 bytes are refused instead of truncating the length
    byte (stream desync).
33. A non-UTF-8 subscription body imports lossily instead of failing.
34. Percent-decoding no longer panics on a `%` followed by a multibyte char.
35. Trojan/SOCKS credentials are percent-decoded (`p%40ss` → `p@ss`).
36. A malformed VLESS UUID no longer panics or silently becomes all-zero.
37. WireGuard endpoints may be hostnames (DDNS), and `.conf` files tolerate a
    BOM and lowercase `[interface]` / `[peer]`.
38. Subscriptions tolerate a BOM (a BOM made the base64 sniffer bail and
    imported zero configs).
39. DNS lookups use `tokio::net::lookup_host` — blocking `getaddrinfo` on a
    2-worker runtime froze every tunnel.
40. SOCKS5 greeting/request reads time out; an unknown ATYP gets a proper
    reply instead of a silent close.
41. Saved configs are addressed by their full `name:server:port` key: names
    containing `:` are no longer truncated and two servers sharing a name stay
    distinct (connect, delete and the "Connected" highlight).
42. The `allowInsecure` verifier advertises the full signature-scheme set
    (RSA-PSS / P-384 were missing, so TLS 1.3 with RSA certs failed).
43. A subscription import writes `vpn.json` once, not once per line.

### 🏗 Launcher, chrome and pages

44. Engine chips in a jar's Settings page no longer throw you back to New Tab.
45. The launcher Settings "Save" for the downloads folder actually saves (it
    sent no path and silently reset the setting); there is now a "Use system
    default" button.
46. Enter on a focused toolbar button fires once (it fired twice: back went two
    steps, the VPN dock opened and closed, the theme toggled back).
47. The suggestion overlay mirrors the local history hits into the chrome strip
    (arrow keys worked only after the network reply), a reply that arrives
    after Esc/blur no longer re-opens it, and Enter on a history row opens its
    URL instead of searching the title.
48. DuckDuckGo suggestions parse (its `[{phrase:…}]` shape was dropped).
49. The tab strip patches its nodes in place (a full rebuild between mousedown
    and mouseup ate the click) and identical syncs are skipped.
50. The edit panel's `--PC` is set — the panel glyph gradient and the name
    field's focus ring were invalid CSS.
51. The toolbar moon/sun shows the jar's *current* theme.
52. The jar button opens a new tab (its tooltip said "New tab"; it replaced the
    page you were on).
53. Tab favicons are visible (the letter sat on an undefined `--c` background)
    and each host gets a stable color.
54. Rename + recolor is one `editjar` command — the old two-message dance lost
    the color change whenever the rename was rejected.
55. Tabs get never-reused webview ids (`with_id`), so a queued event from a
    destroyed tab can't land on a new one.
56. The launcher's shelf fingerprint is initialized (the first focus always
    "changed" and reloaded the page mid-click).
57. Jar card badges (logins / sites) refresh when a jar saves a password.
58. `write_json_atomic` uses unique temp names — concurrent writers of
    `instances.json` could interleave into a truncated file and re-randomize
    every jar's color.
59. Config reads use the resolved data root (on Windows' `%LOCALAPPDATA%`
    fallback, engine and theme changes used to silently revert).
60. Renaming refuses to inherit a leftover profile folder (it used to delete it
    and hand the jar another jar's passwords).
61. Deleting a jar drops its registry entry before the fallible data wipe (no
    more ghost entries).
62. "Clear cookies" removes subdomain cookies too (the match was inverted) and
    toasts honestly when nothing was removed or the webview can't clear data.
63. A failed jar creation cleans up its half-written exe.
64. The injected overlay follows the jar's theme and engine label
    (`app_identity` omitted `dark` / `engineLabel`).
65. `clearsite` and `delneversave` join the two-step confirm list.
66. The suggestion overlay no longer leaks a scroll listener per render.
67. Double-clicking Launch opens one window (Rust drops the duplicate).
68. The dead `OpenVpn` path is gone (it would have opened a browser window with
    the *launcher's* own App).
69. Tabs are keyboard reachable (`role="tab"`, Enter/Space to switch, Delete to
    close, focus-visible ring).
70. The launcher edit panel is a real dialog: `aria-modal`, focus returns to
    the Edit button on close, swatches expose `aria-pressed`.
71. Icon-only controls and every search field carry accessible names.

### 🪟 Platform, packaging, CI

72. `.deb` dependencies are correct: `libwebkit2gtk-4.1-0` only (the
    `4.0` alternative satisfied dpkg and then failed to start),
    plus `libjavascriptcoregtk-4.1-0` and `libsoup-3.0-0`.
73. The release workflow takes the version from `Cargo.toml`, fails a tag that
    disagrees, builds `--locked`, and always generates release notes.
74. `Cargo.toml` declares `Win32_UI_Shell` itself (it compiled only because
    wry/tao happen to enable it), states `rust-version = 1.87`, and drops the
    unused `socket2`; `Cargo.lock` is committed again.
75. `build.rs` pins the resource language to en-US, so a recolor actually
    replaces the icon on a non-en-US build host, and derives the file version
    from `Cargo.toml`.
76. `win_icon` closes the resource-update handle on every path (an early
    return left the exe locked, so the family marker could not be restored and
    the jar vanished) and writes `planes = 1`.
77. The embedded WebView2 loader is installed atomically and validated by
    content — two jars starting at once could `LoadLibrary` a half-written DLL.
78. Launcher self-recolor on Windows records the wanted icon and stamps it on
    the next start (a running exe cannot be rewritten).
79. Window/webview failures on Windows show a dialog instead of dying silently
    in a console-less release build, with the correct WebView2 advice;
    `ShellExecuteW` failures are reported.
80. Linux: X11 is only forced when there is no Wayland session (a Wayland-only
    machine could not start), `xdg-open` is reaped instead of leaving zombies,
    and `crash.log` lands in the real data root.
81. `scripts/env.sh` no longer clobbers `HOME` and honors
    `JARBROWSER_SYSROOT`; the placeholder `.cargo-config-note.md` is gone.
82. The README's Persian logo link (broken by an earlier rename) is replaced by
    the owner's new Persian banner; MSRV documented.

### ✨ Features (0.1.0 each)

- **Accent-aware contrast** — text on a jar accent is now near-black or white
  by luminance, in both shells and the launcher (the dark shell hard-coded
  near-black and dropped to ~2.5:1 on the darker palette entries).
- **Per-config details** — every saved VPN row can expand to show its parsed
  type, server, transport (tcp / websocket path + host), TLS SNI (and whether
  verification is off), masked auth and WireGuard specifics, plus a
  **Copy link** button.
- **Live traffic sparkline** — the last 60 seconds of throughput drawn as an
  SVG line with a peak readout, in the launcher status card *and* the dock.
- **Most-visited tiles** on the start page — this jar's own top sites, with
  visit counts, one click to reopen.

### 🎨 UI/UX polish (same shape)

- Tabs are keyboard reachable and get a focus ring; the close button appears
  on `:focus-within`.
- Tab favicons carry a stable per-host color.
- The edit panel previews the picked jar color live.
- Accessible names on icon-only buttons and every search field; the panel is a
  proper modal dialog.
- All tour screenshots regenerated from the current build
  (`scripts/screenshots.mjs` + `scripts/screenshots.py`, re-runnable).

### 🧪 Quality

- **70 unit + 4 E2E tests green** (new: section splitting + CSS scoping,
  jar-folder fallback, rename profile guard, VLESS address types, plaintext
  `security=none`, `allowInsecure` parsing, percent-decoded credentials,
  percent-decode panic, BOM/lowercase WireGuard, hostname endpoints, exact
  config keys, masked + empty WebSocket frames, oversized chunk, URL query
  without path, WireGuard resolve failure).
- **Headless UI matrix: 88/88, zero console errors** — now including the
  injected-section page (the regression bar for the dead-script class), the
  sparkline, config details, top-site tiles, keyboard tabs, patch-in-place tab
  rendering and the hotkey forwarder.
- **clippy 0 warnings** on Linux *and* on `x86_64-pc-windows-gnu`;
  `cargo check --target x86_64-pc-windows-gnu --all-targets` clean.

---

## v3.10.1 — The polish & artwork release

**New brand art (made by the project's owner), a dump-test state leak fixed,
and one more liquid pass.**

### Artwork
- New **launcher logo** (neon glass jar with browser windows + globe, by the
  project owner) at the top of the README.
- New **per-language banners**: English ("Infinite Browsing, Reimagined")
  as the hero, plus Chinese and Russian banners in their sections. The
  Farsi banner keeps its previous design per the owner's instruction.
  Banners optimized to ~240KB progressive JPEG (from 1.9MB PNGs) — text
  verified crisp after compression.

### Fixes
- **Dump-pipeline state leak:** the dark-theme dump variants wrote
  `theme=dark` into the shared sandbox profile, so the next test run
  rendered every "light" page dark. The dump now restores the light theme
  after rendering; two consecutive runs verified identical output.
- Duplicate `#af-err` CSS rule in the vault page removed.
- History date math now unit-tested against Python's `datetime` (epoch,
  leap day, century edge, this release's date).

### Polish
- History day headers scroll under a glassy veil (`backdrop-filter:blur`
  + `--bg-veil` token in both shells); smooth scrolling + thin scrollbars.
- Launcher jar cards: `-webkit-backdrop-filter` prefix (older WebKitGTK)
  and a tactile press state; the fresh-jar pulse unchanged.

### Quality
- 51 unit + 4 E2E tests green, clippy 0, UI matrix 56/56, zero console
  errors; README link/anchor byte-check: 37 images, all resolve.

---

## v3.10.0 — The browsing release: subscriptions, history, dark mode, suggestions

**The user asked for five things and a polish pass: VPN subscriptions
(the links people actually have), a jar that appears in the launcher the
moment it's sealed, a centered close-button hover, a dark theme, history
with Ctrl+H, omnibox suggestions, and a more liquid UI. All shipped, plus
the transport layer real-world subs need.**

### VPN subscriptions (the big one)
- **Paste a sub URL, get every config.** The launcher's VPN section has a
  Subscription card: `vpnsub` fetches the URL (through the live tunnel when
  one is up — region-blocked panels are the norm), decodes the base64 wall
  (or plain link list), and imports every parsable config with dedupe by
  name·server·port. Re-import refreshes in place; the URL is remembered in
  settings.json for one-click refresh. Skipped lines (ss://, grpc,
  hysteria) are counted and reported honestly.
- **`type=ws` transport for VLESS/Trojan** — the CDN-friendly carrier most
  subscription links actually carry. `vpn/ws.rs` is a full RFC6455 client
  codec: masked client frames, deframed reads, fragmentation-transparent,
  pings swallowed and answered with queued pongs, close frame = EOF. E2E
  test covers upgrade → framed VLESS → echo roundtrip. grpc is rejected at
  parse time with a clear message.
- A hand-rolled async HTTP(S) client (`vpn/httpget.rs`) underpins both the
  sub fetch and the suggestions: Content-Length, chunked and EOF bodies,
  up-to-4 redirects, and a via-SOCKS5 mode that dials through the tunnel.

### The launcher that keeps itself honest
- **A sealed jar appears in the list the instant it's sealed.** The
  user-reported bug had two roots: post-`load_html` evals die with the old
  document (the toast/busy-clear/pulse vanished), and the list only
  refreshed on window focus. Now `reload_launcher(fresh)` embeds the
  celebration INTO the document, and a background shelf fingerprint runs
  every ~2s — jars created, renamed, recolored or deleted anywhere show up
  with no focus dance at all.

### History (Ctrl+H)
- Every finished page load lands in the jar's own `history.json`
  (revisits move to the top, cap 2000). The History page groups by day
  (Today / Yesterday / weekday / date), searches across title+URL+host,
  hides empty day headers, revisits on click, and clears behind a two-step
  confirm. Opens with Ctrl+H, the toolbar clock, or the start page button.
- Survives VPN rebuilds (restored by title like the other internal pages).

### Dark mode, per jar
- The moon/sun in the toolbar flips the jar's internal pages between the
  light studio look and an aurora dark theme (glassy start page, themed
  vault/settings/history/sitedata). Both shells share a design-token set,
  so pages theme for free; each jar remembers its choice in config.json.

### Omnibox suggestions
- Typing in the address bar (debounced 160ms) brings this jar's history
  hits plus the engine's autocomplete in a dropdown that hangs below the
  toolbar — rendered in the active tab's webview (the chrome strip is 96px
  and clips), arrow-key navigable, Enter to go. While the VPN is up,
  suggestion requests ride the tunnel. Stale network replies are dropped
  against the moved-on query.

### UI/UX polish
- **Tab close-button hover halo is centered** — the square was a
  `display:block` switch that killed the flex centering; it's flex now.
- Liquid pass: the toolbar is translucent glass (blur + saturate, solid
  fallback), the omnibox glow-pulses on focus, tab hovers lift, the start
  page gets a slowly drifting aurora and glassy quick buttons, the history
  rows animate in.

### Quality
- 48 unit + 4 E2E tests green (new: ws codec roundtrips, ws E2E, httpget
  local-server roundtrip, subscription parse/import, history dedupe/cap,
  theme persistence, transport parsing) — clippy 0 on both targets.
- Headless UI matrix: 56 checks, zero console errors (new flows: history
  search/two-step clear, theme toggle, Ctrl+H, suggestion debounce/stale
  drop/arrow-keys, overlay render/click/remove, sub import validation).

---

## v3.9.4 — The stealth-bug hunt: the bugs that hide in the happy path

**Every surface still worked — and every surface was quietly doing each job
several times, in the wrong places, with the wrong metadata. 8 real fixes
(plus 5 kindnesses), all verified by a headless UI matrix that asserts
exact IPC counts.**

### The compounding bug (one line of JS, three symptoms)
- **Every launcher click fired N duplicate IPC messages.** `USER_JS bind()`
  attached a fresh click listener every time the launcher re-bound the
  document — which happens after every `secload` and every
  `refresh_launcher_vpn` (i.e., on every VPN state change). One connect
  cycle later, the VPN section's buttons were each sending *three* messages
  per click; three cycles later, five. Symptom trails: double connects,
  double rebuilds, ghost state flips. `bind()` is now idempotent per
  document (`__jarbBound` guard) — document-level delegation already covers
  injected DOM, so one listener is all anyone needs.
- **The two-step delete confirm was broken by the same bug.** With two
  listeners bound, the second one saw the "armed" Delete button as ready
  and fired the command on the *first* click — the confirm UI lied.
- **`vpndelete` had no confirm at all.** One stray click permanently deleted
  a saved VPN config with zero warning (every other destructive control in
  the app arms first). It joins the two-step confirm list.

### The dead-click zone
- **Clicking directly on the toolbar icons did nothing.** The browser
  chrome's click handler matched `e.target.id` — but the toolbar buttons
  carry inline SVG icons, and a click on the glyph lands on the
  `<svg>`/`<path>`, not the button. Back/Forward/Reload/VPN/Passwords/
  Settings/New-tab were all dead on the icon itself (the exact bug class
  AI_PROMPT documents for the edit panel — shipped unfixed in 3.9.0's
  redesign because the old text-glyph buttons didn't exhibit it). The
  handler now resolves `closest('button')` first.

### The quiet metadata wipe (Windows)
- **Restamped jars lost their version info and manifest.** The icon swap
  passed `bDeleteExistingResources = true`, which deletes EVERY resource in
  the exe — version block, manifest, everything — then writes back only
  the icons. Merge mode (`false`) overwrites our icon ids and group and
  leaves the rest of the exe's resources intact.

### Layout & platform
- **Mixed-DPI multi-monitor setups broke the window layout**: webview
  bounds are computed from the scale captured at window creation, and
  `ScaleFactorChanged` was never handled — dragging a window between
  monitors with different DPI left the chrome the wrong size. Now handled:
  scale updated + relayout.
- **`192.168.1.4:8080` in the omnibox classified as a https domain.**
  IP-with-port is now recognized as a local address and routed `http://`.
- **Launcher refreshes did heavy disk churn on the UI thread**: each jar
  card badge ran a full `App::init` (4× create_dir_all + config read/write
  per jar) on every render. Badges now read the two profile JSONs directly.

### Semantics & kindnesses (same shape)
- **The New Tab "VPN" button toggled the dock closed.** It now opens the
  dock (`vpnopen`); the toolbar bolt remains the toggle. The launcher's VPN
  button also focuses the browser window it acts on.
- **Ctrl+Enter in the config textarea** = Connect & save (hint says so).
- **Wheel-scroll over the tab strip** scrolls it horizontally (Chrome
  behavior when tabs overflow).
- **The omnibox focus ring is accent-tinted** (`--jb-ring` token) instead
  of gray — every jar's toolbar now glows its own color.

### The dump pipeline learned to test itself
- `JARB_DUMP_PAGES` output now embeds USER_JS into every page — the dumps
  are fully self-contained HTML, so the headless UI matrix works again
  (and future AIs can click flows without wry). The matrix (26 checks,
  8 pages) asserts **exact IPC counts == 1** per flow — the regression bar
  for the double-bind class — plus zero console errors everywhere.

### README (the marketing surface had its own stealth bugs)
- **The language nav anchors were dead since 3.8.0** — `#-english`-style
  links pointed at headings that don't exist. Explicit anchors added;
  all four languages now actually navigate.
- **The FA/ZH/RU `history.md` links were missing their backticks since
  3.8.0** — rendered as bold junk instead of links. Fixed (and the lesson
  is in AI_PROMPT: verify markdown with byte-level greps, not eyeballs).
- A **What's-new teaser** line under the badges + version strings bumped.

### Quality
- **27 tests green** (24 unit + 3 E2E), clippy **0 warnings**
  (`--all-targets`), UI matrix **26/26 with zero console errors**, fresh
  screenshots verified visually. Build environment rebuilt from zero this
  session (rustup + webkit sysroot, no root) — `scripts/env.sh` is now in
  the repo.

---

## v3.9.3 — The full-code bug hunt: every file read, every bug fixed

**The whole codebase was read end to end (~7,700 lines). 25+ real bugs fixed —
five of them silent killers — plus a coat of polish that keeps the exact same
look.**

### The silent killers (you felt these, you couldn't name them)
- **The New jar button was invisible-ish.** The launcher's accent substitution
  replaced `VARACC` *before* `VARACCSH`/`VARACCL` — mangling them into invalid
  CSS (`#FFB020L`). The create-button gradient, the nav glow and the search
  focus ring were all silently dropped by the CSS parser. Longest tokens now
  substitute first; the gradient is back.
- **"Connect & save" in the launcher's VPN section never connected.** The
  generic binder only sends `data-*` attributes — the textarea's text was
  never attached, so every attempt died with "Paste a config first". The
  button now carries the raw config itself.
- **Recoloring a jar never changed its exe icon.** `EndUpdateResourceW`'s
  second parameter is *fDiscard* — the code passed `true` ("commit" in a
  backwards comment), throwing away every icon update. Now `false`: the
  icon actually lands.
- **Trojan configs could never work.** The dialer sent hex of the *raw*
  password plus a textual `host:port` — not the Trojan protocol. Now it's
  spec-compliant: `hex(SHA224(password)) CRLF CMD ATYP ADDR PORT CRLF`
  (new `sha2` dependency + a byte-level unit test).
- **Renaming a jar re-rolled its color.** The profile config was re-seeded
  *after* the folder rename with a fresh random color (and resurrected the
  old name in the registry). Rename now preserves color, engine and registry
  exactly; recolor no longer resets the search engine to Google; and color 0
  (amber) is settable again — the old merge guard treated it as "unset".

### The interaction bugs
- **Closing a tab left of the active one switched your tab.** Active index
  now follows the tab you were on.
- **Connecting/disconnecting the VPN wiped internal pages.** Passwords /
  Settings / Site Data tabs became New Tab on every proxy rebuild, and the
  active tab jumped to the last one. Rebuild now restores internal pages by
  title and keeps the active tab.
- **Edit-panel clicks on icons did nothing.** The X and Delete buttons carry
  SVG icons; clicks landed on the `<svg>` and the id-matching handler ignored
  them. Delegated `closest()` now catches the whole button.
- **Rename + recolor in one Save failed half-way.** The recolor was addressed
  to the OLD name (already renamed). It now targets the new name.
- **Double-clicking Launch opened three windows.** The card dblclick handler
  now ignores buttons.
- **The password-save bubble was unstyled** (`jb-save` id vs `#jbsave` CSS) —
  a bare div at the page bottom. Ids match now.
- **The "Sure?" confirm wiped button icons** (textContent → innerHTML).
- **Popups and dock commands could steer the wrong window** in multi-window
  sessions — both now carry their owning window/tab identity.
- **Manual vault entry mangled full URLs** ("https://https://…"). `host_of`
  handles bare hosts and URLs alike.
- **Deleting a jar froze the UI** (profile wipe on the UI thread) — now a
  background thread with a result event, same pattern as create/setcolor.
- **Recolor said "jar is ready — double-click to launch"** — it now says the
  color changed (dedicated event).

### Engine & platform fixes
- **The VPN inbound leaked its port after disconnect** — the accept loop
  blocked forever on `accept()`; shutdown now interrupts it and drops the
  listener (new regression test binds the port again after `stop()`).
- **A failed VPN probe left the inbound running** — error path now tears it
  down.
- **Read-only `C:\JarBrowser` no longer traps Windows** — the writability
  probe actually tests the write, so the %LOCALAPPDATA% fallback engages.
- **`JARBROWSER_HOME` vault key path** matched to the real data root (it was
  nested one folder too deep); tab crash logs land in the data root on both
  platforms.
- **Linux config reads** no longer probe a CWD-relative path; `1..2.3`-style
  input is a search, not a URL; `@` inside SOCKS passwords parses correctly;
  engine commands are validated against the engine list.
- **Emoji purged from pages** (📂 button, 🗑/🎉 toasts) — inline SVG / plain
  text per the house rule; dead `{{ }}` CSS rules in vault/settings/sitedata
  revived; the About card reads its version from the build, never stale.

### Polish (same shape, better feel)
- Tab strip scrolls when tabs overflow (they used to vanish off-edge).
- Long jar names ellipsize inside their card instead of a fixed 180px cut.
- Disconnect buttons are disabled when the tunnel is off (dock + launcher).
- Keyboard focus ring on color swatches; slim dark scrollbars in the panel;
  smoother engine-chip transitions; the panel save-row styles no longer
  stretch the header's New jar button.

### Tests
- **27 green** (24 unit + 3 E2E), clippy **0 warnings** (`--all-targets`).
- New regression tests: rename/recolor identity suite, color-0 recolor,
  Trojan request bytes, inbound port release, `1..2.3` classification.
- Headless UI matrix: **38/38 flows pass, zero console errors** (launcher
  12-flow matrix, VPN manager + dock, chrome tabs/omnibox, vault form).
- Tests that mutate `JARBROWSER_HOME` now serialize behind a lock — no more
  parallel-test root races.

---

## v3.9.2 — The vanishing-jar fix: three roots, one story

**User report:** *"clicking create freezes the page, the window closes after
the jar is made, the jar is in the folder but the shelf is empty, and every
jar is the same color."* Four symptoms — three real bugs, all connected.

### 1. The crash that looked like a freeze
The background-thread `create` from 3.9.1 called `current_proxy()` — a
**thread_local** proxy that only exists on the event-loop thread. On the
worker thread it unwrapped `None` and panicked; release builds are
`panic = abort`, so the whole app died **right after sealing the jar**.
The UI thread was frozen during it, the window closed on the abort — and
because the app died mid-`swap_icon`, the jar's family marker was never
re-appended. Fix: the proxy is **cloned into** the worker thread.

### 2. The invisible jar
`list_instances` only lists exes carrying the family marker; `swap_icon`
strips it, rewrites the icon, re-appends the marker — and the crash above
left it stripped forever, so the jar existed on disk but never appeared
after reopening. Fix: a `MarkerGuard` restores the marker on **every**
exit path (early-`?` returns, panics, everything) — a jar can never again
end up unlisted.

### 3. Every jar the same color
`rand::thread_rng()` on a fresh worker thread produced the same first
value every run (same OS-seeded fork pattern per session), so the shelf
filled with one color. Fix: `pick_shelf_color` — the new jar's color is
chosen from the **unused palette entries** first (avoiding the launcher's
own color when possible); fallback random only on a full rainbow.

### While we were in there
- `setcolor` moved off the UI thread too (same freeze class as create),
  with reload + toast when the worker finishes.
- **The launcher can recolor itself** now (its own exe + config, not just
  children) — "change my jar's color" is universal.
- **All 16 jar icons re-rendered** in the launcher's exact art style:
  metal lid, gradient body, white label, specular shine — at 16/32/48/256
  px for exe icons, Explorer, taskbar. The window icon (`rgba32`) is the
  same art, so the taskbar matches the shelf.

### Tests
- 22 unit tests green (incl. marker + shelf-signature suites), clippy 0.

---

## v3.9.1 — The bug hunt: click-storms, eaten clicks, and Chrome habits

**This one is entirely user-reported bugs, plus small kindnesses.**

### The create storm (three jars from one click)
- `create` now seals the jar on a **background thread** — the UI thread
  never freezes, so the button never looks dead.
- A `CREATING` atomic on the Rust side + a busy-lock in JS dedup *every*
  path: rapid double-clicks, Enter-hammering, or a click that lands right
  after a reload create exactly **one** jar.
- The busy button (with spinner) stays busy until the jar actually exists,
  not for a hardcoded 4 seconds; a `create-done` event clears it. The new
  jar lands with a pulse-highlight on its card.

### The eaten first click (why you pressed things twice)
- Focusing the launcher used to reload the whole page — and a reload
  mid-click swallows that click (classic WebView2). The launcher now keeps
  a `shelf_signature` fingerprint of the jar shelf and reloads **only when
  the shelf actually changed**; alt-tab in and out re-renders nothing.
- Internal pages (passwords / settings) and the VPN dock now take keyboard
  focus the moment they open — the first click after opening them lands
  where you aimed.

### Chrome muscle memory (new niceties)
- **Middle-click closes a tab** (autoscroll default swallowed).
- `Esc` in the omnibox restores the active tab's URL instead of leaving
  your half-typed text behind.
- Double-click in the omnibox selects the whole field.
- Toolbar buttons respond to Enter/Space with a visible focus ring
  (`:focus-visible`) — keyboard users are first-class now.

### Tests
- New `shelf_signature_changes_on_new_jar` unit test; 22 green, clippy 0.
- E2E (headless browser): middle-click→closetab, storm→exactly one
  `create`, busy cleared by `create-done`, Esc restore, Enter-on-button.

---

## v3.9.0 — The polish release: dark shell, docked VPN, ghosts begone

**The UI grows up, and the process learns to die properly.** Three user
complaints, three fixes — plus a full coat of paint.

### The browser gets a design system (dark, like the cellar)
- Chrome strip rewritten in the launcher's dark theme: dark tabs with the
  jar-color underline on the active one, real SVG icons for
  back/forward/reload/settings (no more text glyphs), pill omnibox with
  focus glow, and an `.on` state on the VPN bolt.
- The launcher itself got deeper polish: accent-gradient primary button,
  hover lift + halo bloom on cards, glyph tilt on hover, smoother
  slide-over panel, spinner placeholders for lazy sections.

### VPN: an extension, not a tab
- The browser's VPN quick page is now a **slim dock at the bottom of the
  window** (132px): toolbar bolt or `Ctrl+P` toggles it, page content
  shrinks to make room, tabs are never touched. `vpnclose` button inside.
- Launcher's VPN section stays the full control room; the two share
  vpn.json.
- Launcher VPN section now has section-loading spinner placeholders.

### Bugs (user-reported)
- **Ghost processes after closing** — closing the last window left
  WebView2 child processes alive in Task Manager, eating RAM. The app now
  exits hard (`process::exit`) when the last window closes, taking the
  whole child tree with it. Closed means closed.
- Launcher sections' lazy "Loading…" placeholders flashed visible on
  first paint in some skins; hidden by default now.

### Brand
- New 3D glassy jar icons (16 colors + default): 16/32/48/256 entries
  with liquid, shine, lid and an embossed browser window — regenerated
  via Pillow pipeline (`scripts/new_icons.py`), verified per-size.
- New screenshots across the board (dark chrome, dock, launcher, VPN
  control room, settings, vault); fresh hero composites.
- README: contact (phone + Telegram) in all four languages; the docked
  VPN story with screenshots; "closes when you close it" bullet; new tour
  images.

---

## v3.8.0 — The marketing release: quadrilingual, beautiful, cited

**The repo learns to present itself.** The heaviest presentation upgrade in
the project's history — JarBrowser now speaks four languages, looks like a
product, and carries its own philosophy paper.

### README, in four languages
- **English · فارسی · 中文 · Русский** — every language a full hand-crafted
  translation (not machine filler): 60-second tour, highlights, install,
  privacy, build, paper, contribute.
- Each language gets **its own logo** — `docs/brands/logo-{en,fa,zh,ru}.png`
  (fa: جَربِرَوزِر in Vazirmatn; zh: 罐子浏览器 in Noto Sans SC) — plus a shared
  hero banner with the six-jar shelf.
- A real **60-second tour**: four annotated screenshots (launcher, VPN
  manager, settings, newtab) in every language section.
- **The paper is now part of the identity**: *The Jar Hypothesis: An
  Exploration of Reality, Existence, and the Universe Within a Jar*
  (Ghoddousi, A., 2026; DOI 10.5281/zenodo.24743692) opens every language
  with the same hook — "you don't just read about a universe in a jar, you
  download one." A DOI badge sits next to the CI badge.
- **Vibe-code invitation** — a dedicated section telling newcomers (in their
  own language) to come contribute: AI_PROMPT.md as the on-ramp, history.md
  as the story, "even the wish itself is a contribution."

### Release-notes rule (AI_PROMPT.md)
New standing order recorded: release notes are a **marketing moment** —
headline naming the release, outcomes before code, user-reported fixes
framed as "you said it, we fixed it", the quality bar up front, warm
close. Future releases keep the feel-good standard.

### Brand assets
- `docs/brands/`: 4 language logos, hero banner, 6 fresh hi-res
  screenshots (1440px) of every major surface — all programmatically
  verified (non-blank, real glyphs).

### Housekeeping
- Stale failed CI runs deleted (the repo's Actions history is clean now).

---

## v3.7.0 — Launcher sections: Jars / VPN / Settings

**The big launcher redesign + two reported bugs fixed.**

### Fixed (user-reported)
- **New jar not appearing in the launcher.** Two causes, both fixed:
  1. The Windows icon restamp could leave a jar's exe *without* the family
     marker (a failed resource update aborted before the marker was
     re-appended) — the jar then silently vanished from the list. Resource
     updates now commit-or-discard atomically and the marker is only written
     on success.
  2. The list only refreshed on explicit actions. The launcher now re-reads
     the folder **every time its window is focused**, so jars created while
     it was in the background (or copied by hand) appear without a restart.
- **Vault / VPN not opening in a standalone jar.** Internal-page commands
  arriving from a tab were missing from the `tab_msg` whitelist for several
  pages; the whitelist now covers every internal command, and the browser
  VPN panel routes through the same path. Verified via the page-dump UI
  matrix (0 console errors on every page).

### Launcher redesign — three sections
- **Jars** — the familiar cellar (cards, edit panel, create).
- **VPN** — the *full* manager now lives in the launcher itself: paste/add
  configs, connect & save, delete, live ping/speed/uptime/traffic, an
  **auto-connect on startup** toggle. Rendered inside the launcher window
  (no browser window needed), refreshes live on connect/disconnect.
- **Settings** — browsers folder (reveal + copy path), **downloads folder**
  (custom path, saved for every jar), default search engine, about card.

### Browser VPN — now a minimal quick panel
The browser window keeps only: config picker, connect/disconnect,
ping/speed/uptime. No config management, no clutter — full control lives in
the launcher, exactly as requested.

### Other changes
- VPN configs moved to the data root (`vpn.json` at the installation root):
  shared by every jar, managed from the launcher.
- **Downloads**: every tab's downloads now land in the configured downloads
  folder (was the webview's default); a toast confirms each completed file.
- `list_instances()` reads `instances.json` once per scan instead of once per
  file (launcher refresh is faster with many jars).
- New tests: settings round-trip + launcher sections render + quick-panel
  minimality (21 unit tests total, 3 E2E).
- Clippy: 0 warnings both platforms.

---

## v3.6.0 — VPN, but working everywhere

3.5 shipped the VPN engine; 3.6 was the bugfix round that made it work in
every flow, plus persistence and repo hygiene.

### Fixed (found in code review)
- **The VPN page was IPC-dead when opened as a tab** — its commands weren't
  in the tab-message whitelist, so Connect/Disconnect silently no-oped. All
  VPN commands now route correctly from tabs.
- **Tabs never picked up the proxy on connect** — the rebuild signal only
  fired on disconnect. Every state transition now rebuilds tabs so webviews
  get (or drop) the SOCKS5 routing exactly when the tunnel changes.
- **Configs were lost on restart** — persisted to `vpn.json` per profile.
- **The connect probe leaked a temporary inbound** and measured a different
  path than the browser uses; it now probes through the real inbound port.
- **Stats could underflow** (u64 wrap) after a counter reset mid-reconnect —
  speed math is saturating now.
- **The VPN tab died on rebuild** — internal pages lost their identity when
  tabs were recreated; preserved now.
- Dead code removed; clippy at 0 warnings on both platforms.

### Quality
- 22 tests green (19 unit + 3 E2E: full SOCKS5 chain, VLESS roundtrip,
  WireGuard two-peer handshake + data).
- Repo tidy: build junk accidentally committed to git (mingw .deb
  toolchains, dist_deb, a 277 MB sysroot) untracked and gitignored.
- `AI_PROMPT.md` rewritten as the full project hand-off: history,
  VPN architecture map, hard-won rules, the release protocol.

---

## v3.5.0 — Built-in VPN

The headline release: a **userspace VPN inside the browser**.

- **Engines**: WireGuard (boringtun + smoltcp), Trojan and VLESS over TLS
  (rustls), SOCKS5 chaining. VMess parses but its dialer says "not
  supported yet".
- **How it routes**: a local SOCKS5 inbound; when a tunnel is up, tab
  webviews are rebuilt with `with_proxy_config(Socks5)` — only JarBrowser's
  windows go through the tunnel, the rest of the system stays direct.
- **VPN tab**: status card, ping/speed/uptime/traffic stats (1 Hz updates),
  paste-a-config, saved-config list.
- Entry points: launcher header button, newtab shortcut, browser toolbar.
- 3 end-to-end tests: SOCKS5 chain roundtrip, VLESS roundtrip with a local
  server, WireGuard two-peer handshake + data.

---

## v3.4.1 — CI + binary size

- CI fixed: `contents:write` permission + Debian-12 container for the .deb
  (links against bookworm glibc; installs on Debian 12+, Ubuntu 24, Mint…).
- Release profile: lto/strip/opt=s — the Windows binary went 4.8 MB → 1.5 MB.
- Race-safe tab handling (tab-close vs IPC), clippy-clean.

---

## v3.4.0 — UX round

- "Add manually" flow fix, Ubuntu SIGABRT fix (WebKitGTK env workarounds +
  graceful exits with crash.log).
- Duplicate tab, Ctrl+Tab tab cycling, copy username from the vault.
- UI polish: focus rings, hover lifts, launcher logo + banner.

---

## v3.3.1 — Vault + polish

- Manual password entry in the vault (not just capture).
- Pointer cursors on every control, real button tab controls, copy polish.
- `AI_PROMPT.md` born — the hand-off document for the next AI.

---

## v3.3.0 — Cross-platform rewrite

- One binary, two platforms: Windows (tao + wry on WebView2, DPAPI vault)
  and Linux (tao + wry on WebKitGTK, AES-256-GCM vault).
- Launcher + browser split roles; per-jar data dirs under `profiles/<name>`.
- Icon restamping on Windows (each jar gets its color icon in the exe).

---

## v3.2.0 — Passwords

- Chrome-style save bubble, autofill, reveal/copy/delete, never-save list.

---

## v3.1.0 — Tabs

- Multi-tab windows, per-tab history, address bar + search, popups as tabs.

---

## v3.0.0 — The launcher

- The cellar UI: jar cards, create/launch/rename/recolor/delete.

---

## v2.0.0 — Instances

- The copy-self-with-marker mechanism (`JARBROWSER-INSTANCE-MARKER-v1`):
  each browser is a copy of the same binary with its own identity.

---

## v1.0.0 — First browser

- Basic wry window, navigation.

---

## v0.1.0-build.9 — Prototype

- Proof of concept: can a Rust binary clone itself and detect the clone?
  (Yes — that became JarBrowser.)
