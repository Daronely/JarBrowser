# JarBrowser — Release History

> One entry per release, exactly what changed. Update this file in the same
> commit as the release tag (see AI_PROMPT.md — the release protocol requires
> it). Newest first.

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
