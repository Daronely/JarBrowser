<div align="center">

<a id="english"></a>
<img src="docs/brands/launcher-logo.png" alt="JarBrowser" width="132"/>

# 🫙 JarBrowser

<img src="docs/brands/banner-en.jpg" alt="JarBrowser — Infinite Browsing, Reimagined. One executable, infinite browsers." width="880"/>

**One binary. Infinite isolated browsers. A built-in userspace VPN. No install, no admin rights.**

[![Release](https://img.shields.io/github/v/release/Daronely/JarBrowser?color=FFB020&label=download)](../../releases/latest)
[![CI](https://github.com/Daronely/JarBrowser/actions/workflows/build-release.yml/badge.svg)](../../actions/workflows/build-release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![DOI](https://img.shields.io/badge/DOI-10.5281%2Fzenodo.24743692-8A2BE2.svg)](https://doi.org/10.5281/zenodo.24743692)

`Windows` · `Debian / Ubuntu (.deb)` · `Rust + WebView` · `~3 MB exe` · `no telemetry`

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Download_for_Windows-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="Download JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Download_for_Linux-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="Download the .deb"/></a>

**🆕 v4.9 — the liquid release:** the window is now **frameless with its own min / max / close** sitting level with the tabs (drag it, double-click it, resize it from any edge), tabs show **real site favicons**, the whole UI is **liquid glass**, and the light/dark switch moved into **Settings**. Under the hood: turning the VPN on no longer breaks tab creation (that was the "white page, no new tab" bug), connecting never reloads a page again, keyboard shortcuts work on **Persian / Arabic / Cyrillic** layouts, the dark theme no longer swallows what you type, WireGuard actually retransmits its handshake, and **the local proxy is finally alive** — v4.9.119 shipped a proxy whose listeners were never polled, so on Windows *no page loaded at all* ("not responding", no internet). The app now proves the proxy serves before any window uses it, and **VPN routing works on Linux too**. New: a **Network** setting with three modes — *System internet* (your own VPN/proxy is followed), *No VPN*, and *Browser VPN* (this browser only) — switching instantly. Opening the app twice now says so, and closing the launcher hides it in the **system tray**. [Full release notes →](../../releases/latest)

📞 **+98 999 960 295** · ✈️ Telegram: **[@daronelydev](https://t.me/daronelydev)** — questions, ideas, jars.

**English** · [فارسی](#farsi) · [中文](#chinese) · [Русский](#russian)

</div>

---

## What is this?

Every copy of `JarBrowser.exe` **clones itself** into a new browser. Each copy — a *jar* — gets its own cookies, passwords, history, icon and color. No virtual machines, no containers, no admin rights: a folder of exes, each one a sealed universe.

**And they're all one program.** That idea got weird enough that it became a philosophy paper — [*The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar*](https://zenodo.org/records/24743692) (DOI: [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)). This repo is the working artifact behind the thought experiment: you don't just read about a universe in a jar — you download one.

## ⚡ 60-second tour

<table>
<tr><td width="440">

**The launcher — your "cellar"**<br/>
<sub>Every jar on the shelf, searchable, each with its own color and icon. Double-click to launch. `New jar` is literally `fs::copy(self)` + a family marker — the binary multiplying.</sub>

</td><td>

<img src="docs/brands/shot-launcher.png" width="440"/>

</td></tr>
<tr><td width="440">

**A real browser inside every jar**<br/>
<sub>Tabs with real favicons, an omnibox (URL vs. search), a Chrome-style password vault — and a window with no OS title bar: the three caption buttons live level with the tabs.</sub>

</td><td>

<img src="docs/brands/shot-browser-full.png" width="440"/>

</td></tr>
<tr><td width="440">

**VPN like an extension**<br/>
<sub>The bolt (or `Ctrl+P`) docks a slim panel at the bottom: pick a config, connect, watch live stats. No tab, no clutter — close it and it takes zero space. Your page never loses its place.</sub>

</td><td>

<img src="docs/brands/shot-vpn-dock.png" width="440"/>

</td></tr>
<tr><td width="440">

**The launcher's VPN control room**<br/>
<sub>WireGuard / VLESS / Trojan / VMess / SOCKS5 tunnels run inside the app and route **only** JarBrowser windows. Configs, auto-connect, live telemetry.</sub>

</td><td>

<img src="docs/brands/shot-vpn-launcher.png" width="440"/>

</td></tr>
<tr><td width="440">

**Subscriptions in one paste**<br/>
<sub>Drop a sub URL into the VPN section: it fetches (through the tunnel when one is up), decodes, and imports every parsable config — re-import refreshes in place.</sub>

</td><td>

<img src="docs/brands/shot-subscription.png" width="440"/>

</td></tr>
<tr><td width="440">

**History that belongs to the jar**<br/>
<sub>`Ctrl+H` opens *this* jar's history: grouped by day, searchable, one click to revisit. Nothing leaks between jars.</sub>

</td><td>

<img src="docs/brands/shot-history.png" width="440"/>

</td></tr>
<tr><td width="440">

**Dark mode per jar**<br/>
<sub>Settings → Appearance flips this jar's own pages to a dark aurora theme; every jar remembers its choice. Web pages keep their own colors.</sub>

</td><td>

<img src="docs/brands/shot-newtab-dark.png" width="440"/>

</td></tr>
<tr><td width="440">

**Settings that do something**<br/>
<sub>Browsers folder, downloads folder, default search engine, appearance — shared by every jar of the installation.</sub>

</td><td>

<img src="docs/brands/shot-settings-launcher.png" width="440"/>

</td></tr>
</table>

## 🎯 Who is it for?

- **Many accounts, one machine** — five clients, five logins, zero cookie bleed. Each jar is a sealed identity.
- **QA / frontend work** — a clean profile per test run, created in one click, deleted with its data.
- **Privacy without a VM** — no containers, no admin rights, nothing installed system-wide. Only the jars you open see the network; the VPN routes *only* JarBrowser windows.
- **People who like small, honest tools** — ~3 MB, no telemetry, no account, one binary you can read the source of in an afternoon.

## ✨ Highlights

- 🪟 **Your own window chrome** — no OS title bar: the brand, the tabs and the min / max / close buttons share one row, like Chrome. Drag it, double-click to maximize, resize from any edge or corner.
- 🖼 **Real favicons** — every tab shows the site's own logo (fetched through the same route as the page, cached per host), with a colored letter tile as the fallback.
- 💧 **Liquid glass UI** — translucent cards and toolbars, spring transitions, a sheened "New jar" button, an aurora that drifts behind the launcher.
- 🫙 **Self-cloning browsers** — a new jar is the binary copying itself with a trailing marker; the marker is how jars recognize family. One exe → a whole shelf of isolated browsers.
- 🔐 **Real isolation** — each jar: own profile, own cookie store, own vault (DPAPI on Windows / AES-256-GCM on Linux), own color icon stamped *into the exe*.
- 🛰 **Userspace VPN, docked like an extension** — WireGuard (boringtun + smoltcp), VLESS / Trojan over TLS (rustls), including `type=ws` transports (the CDN-friendly kind subscriptions love), SOCKS5 chaining; a local proxy routes only the browser's webviews. No TUN adapter, no admin, nothing system-wide.
- 🔌 **Connecting never disturbs a page** — the local proxy switches routes *inside* the listener, so a VPN connect or disconnect doesn't rebuild a single tab: scroll position, forms and video state survive.
- 📥 **Subscription import** — paste a sub URL in the launcher's VPN section; every parsable config lands in your list (dedupe by name·server·port, re-import refreshes). Fetched through the tunnel when one is already up.
- 🕰 **Per-jar history** — `Ctrl+H`: day-grouped, searchable, one click to revisit; each jar's trail is its own.
- ⌨️ **Shortcuts that survive your keyboard layout** — `Ctrl+T / W / H / J / P / R / L`, `Ctrl+Tab`, `Alt+←/→` are bound to *physical* keys, so a Persian, Arabic or Cyrillic layout gets them too.
- 🔎 **Omnibox suggestions** — typing brings your history hits and the engine's autocomplete in a dropdown under the address bar (arrow keys + Enter); while the VPN is up, suggestion requests ride the tunnel too.
- 🔑 **Chrome-style password vault** — save bubble on login, autofill on revisit, per-site data pages.
- ⬇️ **Downloads land where you chose** — one configured folder for every jar, completion toasts.
- 🪶 **Tiny & static** — ~3 MB exe, ~1 MB deb. No installer; runs from any folder.
- 🚪 **Closes when you close it** — no WebView ghost processes left in Task Manager; the last window shutting means the whole jar is gone from RAM.
- 📈 **Live VPN telemetry** — ping, throughput, uptime, sent/received and a rolling traffic sparkline in both the dock and the launcher; every saved config can show its parsed server / transport / TLS details.
- 🧭 **Most-visited tiles** on the start page- 🪟 **One launcher, and it lives in your tray** — opening the app twice says so in one sentence instead of failing, and closing the launcher (X) hides it into the **system tray** (left click brings it back, right click → Quit). `JARB_NO_TRAY=1` keeps close = quit.
- 🌐 **Three ways to reach the internet** — a Network setting (Settings → Network) with **System internet** (follows your computer: system VPN, system proxy or PAC), **No VPN** (dial out directly, ignore the system proxy) and **Browser VPN** (a config routes *this browser only*). Switching is instant — no restart, nothing reloads.
 — this jar's own top sites, one click away.
- 🛡 **Hardened against the web** — a page can never touch your vault, cookies, history, downloads folder, VPN configs or the window itself; those commands only answer internal pages.
- 🧪 **Tested like it matters** — 78 unit + 4 E2E tests (WireGuard two-peer handshake, VLESS roundtrip incl. `type=ws`, SOCKS5 chain, local-proxy roundtrips) plus a 42-check headless UI matrix, all green in CI on both platforms.

## 🆚 Why not just…?

| | JarBrowser | Chrome profiles | Firefox containers | a VM |
|---|---|---|---|---|
| Isolated cookies / logins | ✅ per jar | ⚠️ same browser process | ⚠️ same process | ✅ |
| Runs from a USB stick, no install | ✅ | ❌ | ❌ | ❌ |
| Built-in VPN for the browser only | ✅ | ❌ | ❌ | ⚠️ |
| Size | ~3 MB | ~300 MB | ~80 MB | GBs |
| Admin rights needed | ❌ | ❌ | ❌ | ✅ |
| One click to make a new identity | ✅ | ⚠️ | ⚠️ | ❌ |

## 📥 Install

| OS | How |
|---|---|
| **Windows** | Download **`JarBrowser.exe`** from [Releases](../../releases/latest) — put it anywhere, run it. That's the whole install. *(WebView2 Runtime — preinstalled on Win 10/11 — required.)* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_4.11.132-1_amd64.deb` |

First run creates the data root (`C:\JarBrowser` on Windows, `~/.local/share/jarbrowser` on Linux):

```
C:\JarBrowser\
├── JarBrowser.exe          ← the launcher (can live anywhere)
├── Crimson7.exe            ← a browser you created
├── Bolt9.exe               ← …and another
└── profiles\
    ├── Crimson7\           ← cookies, sessions, passwords, settings
    │   └── wv2\            ← WebView2 user-data folder
    └── Bolt9\
```

Move any exe anywhere — a browser always reads its data from the fixed root, so nothing ever breaks. Deleting a jar from the launcher removes its exe **and** its profile folder.

Installed from the `.deb`? The launcher lives in `/usr/bin`, which your user can't write to, so jars are created in `~/.local/share/jarbrowser/browsers` instead — the shelf works exactly the same, no `sudo` ever.

**Open a link in a jar from anywhere:** `Crimson7.exe https://example.com` starts that jar on that page — handy as a "default browser" for a second identity.

## 🤝 Join in — this project *wants* your vibe-code

A lot of JarBrowser was **built by AI agents vibing with the codebase** — every feature above (tabs, vault, VPN, the frameless window, the launcher sections) started as a conversation, not a spec. If you've never contributed to a project before, this repo is a deliberately good place to lose that fear:

- 🧠 Read **[`AI_PROMPT.md`](AI_PROMPT.md)** — the complete hand-off document: architecture, the release protocol, every hard-won rule. Written so *you* (or an AI working for you) can pick up any task cold.
- 📜 Read **[`history.md`](history.md)** — every release since v0.1.0, one entry each. That's the whole story of this repo.
- 🌱 **Good first vibes** (each one is a real, self-contained task):
  - add a search engine to `ENGINES` in `src/lib.rs` (one line + its autocomplete endpoint in `main.rs`);
  - add a jar name word to `src/names.rs`;
  - translate one internal page (the strings live in `src/ui.rs`);
  - add one more stat to the VPN status card;
  - write a unit test for something you found — the suite is fast and friendly.
- 🧪 **Run it in 60 seconds:** `cargo test` · `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump` · `node scripts/ui_verify.mjs /tmp/pages` (needs `npm i playwright`). Every check asserts exact IPC payloads and zero console errors, so your change can't silently break a click.
- 💬 Open an issue saying what you'd love to see — the wish itself is a contribution.

**Come vibe-code your jar into existence.** Issues, PRs, half-formed ideas — all welcome. There's room in this jar.

## ❓ FAQ

**Is it really one binary?** Yes. The launcher and every browser are the same exe; a jar is a byte-identical copy with a family marker and a color icon. The launcher's icon is the README logo, the jars' icons are jars.

**Does the VPN touch my whole system?** No. The tunnel is userspace and the proxy is local: only JarBrowser's own webviews go through it. No TUN adapter, no admin rights, no system proxy.

**What happens to my pages when I connect?** Nothing. The route flips inside the local proxy — no tab is rebuilt, nothing reloads.

**Does it work on Linux?** Yes: Debian 12+ / Ubuntu 24+ (`.deb`), running on X11 (XWayland on a Wayland session) — including the VPN: Linux windows route through the local proxy's HTTP front-end. (`JARB_NO_PROXY=1` opts out and browses directly.)

**Can a website see my other jars?** No. Each jar is a separate WebView profile directory, and privileged IPC (vault, cookies, history, VPN, window controls) only answers internal pages.

**Where are my passwords?** In the jar's own profile, sealed with Windows DPAPI or AES-256-GCM on Linux. Nothing is uploaded, ever.

## 📜 The paper

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

If a browser can be a sealed universe, what does that say about the one you're reading this in? The paper explores the metaphysics; this binary demonstrates the mechanics. Cite it, argue with it, or just keep both open in different jars.

## 🔨 Build from source

**Windows**

```bash
cargo build --target x86_64-pc-windows-gnu --release   # or msvc
cargo test
```

**Debian 12 / Ubuntu 24+**

```bash
sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev
cargo build --release
cargo test
```

Rust 1.87+. On Windows the WebView2 loader DLL is embedded in the exe; on Linux the binary links against Debian 12's glibc, so the .deb installs on Debian 12 and newer. Every tag push runs the [build-release workflow](../../actions/workflows/build-release.yml): exe (MSVC) + .deb (Debian 12 container), both attached to the release.

**Dev loop:** `scripts/env.sh` (optional build env) · `scripts/ui_verify.mjs` (headless UI matrix) · `scripts/screenshots.mjs` + `scripts/screenshots.py` (regenerate the tour images) · `scripts/run_ui.sh` + `scripts/test_window_linux.sh` (drive the real window under Xvfb).

## Privacy

- Passwords sealed with **DPAPI** (Windows) / **AES-256-GCM** (Linux) — per-user, never leave your disk
- No telemetry, no accounts, no network calls of its own
- The launcher never renders web content; browsers never manage other browsers

## License

MIT — do whatever, no warranty.

<div align="center">
<sub>If a jar made you smile somewhere, star the repo — it genuinely helps others find it. 🫙✨</sub>
</div>

---
---

<div dir="rtl" align="center">

<a id="farsi"></a>
<img src="docs/brands/banner-fa.jpg" alt="جَربِرَوزِر — یک فایل، بی‌نهایت مرورگر" width="880"/>

# جَربِرَوزِر

**یک فایل اجرایی. بی‌نهایت مرورگرِ ایزوله. وی‌پی‌ان داخلی. بدون نصب، بدون دسترسی ادمین.**

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_دانلود_ویندوز-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="دانلود JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_دانلود_لینوکس-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="دانلود deb"/></a>

**🆕 v4.9 — ریلیزِ لیکویید:** پنجره دیگه نوارِ ویندوزی نداره؛ **دکمه‌های مینیمایز/ماکسیمایز/بستن هم‌سطحِ تب‌ها** نشستن (بکش، دابل‌کلیک کن، از هر لبه‌ای تغییر سایز بده)، تب‌ها **لوگوی واقعیِ سایت‌ها** رو نشون می‌دن، کل رابط کاربری **شیشه‌ای و نرم** شده و سوییچِ دارک/لایت رفت توی **تنظیمات**. زیرِ کاپوت: روشن‌کردن وی‌پی‌ان دیگه تب‌ساختن رو نمی‌شکنه (همون باگِ «صفحه سفید، تب جدید باز نمی‌شه»)، اتصال دیگه هیچ صفحه‌ای رو ری‌لود نمی‌کنه، **شورت‌کات‌ها با کیبورد فارسی/عربی/روسی هم کار می‌کنن**، توی تم تیره دیگه متنِ تایپ‌شده گم نمی‌شه، WireGuard بالاخره هندشیکش رو دوباره می‌فرسته و و **پروکسی محلی بالاخره کار می‌کنه** — نسخه‌های قبلی پروکسی‌ای داشتن که اصلاً کانکشن قبول نمی‌کرد و روی ویندوز هیچ صفحه‌ای باز نمی‌شد («نات ریسپانینگ»، بدون اینترنت). الان قبل از استفاده، خودِ برنامه سالم‌بودن پروکسی رو تست می‌کنه و **مسیریابی وی‌پی‌ان روی لینوکس هم کار می‌کنه**. جدید: تنظیم **Network** با سه حالت — «اینترنت سیستم» (وی‌پی‌ان/پروکسی خودت هم اعمال می‌شه)، «بدون وی‌پی‌ان» و «وی‌پی‌ان مرورگر» (فقط برای همین مرورگر) — که فوری عوض می‌شه. باز کردن دوباره برنامه حالا پیام واضح می‌ده و بستن لانچر می‌برتش توی **System Tray**. [یادداشت کامل ریلیز ←](../../releases/latest)

📞 **+98 999 960 295** · ✈️ تلگرام: **[@daronelydev](https://t.me/daronelydev)** — سؤال، ایده، شیشه.

[English](#english) · **فارسی** · [中文](#chinese) · [Русский](#russian)

</div>

<div dir="rtl">

## 🫙 این چیه؟

هر نسخه از `JarBrowser.exe` **خودش رو کپی می‌کنه** و یه مرورگر جدید می‌سازه. هر کپی — یه **شیشه (jar)** — کوکی‌ها، پسوردها، تاریخچه، آیکون و رنگ خودش رو داره. بدون ماشین مجازی، بدون کانتینر، بدون ادمین: یه پوشه از exeها، هر کدوم یه **کیهانِ دربسته**.

و همه‌ش فقط **یک برنامه‌ست.** این ایده اون‌قدر عجیب شد که رسید به یه مقاله‌ی فلسفی — [*The Jar Hypothesis: جهانِ داخل یک شیشه*](https://zenodo.org/records/24743692) (DOI: [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)). این ریپو خودِ اون آزمایش فکریه: کیهانِ داخل شیشه رو نه فقط می‌خونی — **دانلودش هم می‌کنی.**

## ⚡ تور ۶۰ ثانیه‌ای

| | |
|---|---|
| **لانچر — «سردابِ» شما** — همه‌ی شیشه‌ها روی قفسه، قابل جستجو، هر کدوم رنگ و آیکون خودش. دابل‌کلیک = اجرا. «شیشه‌ی جدید» یعنی باینری داره خودش رو کپی می‌کنه. | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **یه مرورگرِ کامل داخل هر شیشه** — تب‌ها، نوار آدرس (آدرس یا جستجو)، خزانه‌ی پسورد به سبک کروم، شلِ تیره‌ی بومی. کل پنجره = کل شیشه. | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **وی‌پی‌ان مثل یه اکستنشن** — آیکون صاعقه توی تولبار (یا `Ctrl+P`) یه پنل باریک پایینِ پنجره داک می‌کنه — کانفیگ رو انتخاب کن، وصل شو، آمار زنده رو ببین — و صفحه‌ت جاش رو گم نمی‌کنه. بدون تب، بدون شلوغی: بستیش صفر فضا می‌گیره. | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **اتاق کنترلِ وی‌پی‌انِ لانچر** — تانل‌های WireGuard / VLESS / Trojan / SOCKS5 داخل خودِ برنامه اجرا می‌شن و فقط پنجره‌های جَربِرَوزِر ازشون رد می‌شن. کانفیگ‌ها، اتصال خودکار، آمار زنده. | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **سابسکریپشن با یه paste** — لینک ساب رو توی بخش وی‌پی‌ان بنداز؛ خودش می‌گیره (اگه تونل وصل باشه از توی تونل)، دیکد می‌کنه و همه‌ی کانفیگ‌های قابل‌پارس رو وارد می‌کنه. | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **هیستوری مخصوصِ هر شیشه** — `Ctrl+H` هیستوری خودِ همین شیشه رو باز می‌کنه — گروه‌بندی روزانه، قابل جستجو، یه کلیک تا بازگشت. | <img src="docs/brands/shot-history.png" width="440"/> |
| **دارک‌مود، برای هر شیشه** — ماهِ تولبار همه‌ی صفحه‌های داخلی رو به تم تیره‌ی آرورا می‌بره؛ هر شیشه انتخاب خودش رو یادش می‌مونه. | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **تنظیماتِ واقعی** — پوشه‌ی مرورگرها، پوشه‌ی دانلودها، موتور جستجوی پیش‌فرض؛ مشترک بین همه‌ی شیشه‌های نصب. | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |
| **تله‌متری زنده‌ی وی‌پی‌ان** — پینگ، سرعت، آپ‌تایم، ارسال/دریافت و یه نمودار خطیِ ترافیک؛ هر کانفیگِ ذخیره‌شده جزئیاتِ پارس‌شده‌ش (سرور، ترنسپورت، TLS) رو نشون می‌ده. | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |

## ✨ چرا جذابه؟

- 🪟 **پنجره با طراحیِ خودمون** — بدون نوار عنوان ویندوز: اسمِ شیشه، تب‌ها و دکمه‌های مینیمایز/ماکسیمایز/بستن توی یه ردیف، مثل کروم. بکش، دابل‌کلیک کن، از هر لبه‌ای سایزش رو عوض کن.
- 🖼 **لوگوی واقعیِ سایت‌ها توی تب‌ها** — سمتِ چپِ عنوان، از همون مسیری که صفحه لود می‌شه گرفته و کش می‌شه.
- 💧 **رابط کاربریِ لیکویید** — کارت‌ها و تولبارِ شیشه‌ای، ترنزیشن‌های فنری، دکمه‌ی «شیشه‌ی جدید» با برقِ متحرک، آرورای پس‌زمینه.
- ⌨️ **شورت‌کات‌هایی که با کیبورد فارسی هم کار می‌کنن** — `Ctrl+T / W / H / J / P / R / L` روی کلیدِ فیزیکی بسته شدن، نه روی حرفِ چیدمان.
- 🔌 **اتصالِ وی‌پی‌ان هیچ صفحه‌ای رو ری‌لود نمی‌کنه** — مسیر داخلِ پروکسیِ محلی عوض می‌شه؛ اسکرول، فرم‌ها و ویدیو سرِ جاشون می‌مونن.
- 🫙 **مرورگرهای خودتکثیرشونده** — «شیشه‌ی جدید» یعنی باینری خودش رو با یه نشانگر (marker) کپی می‌کنه؛ همون نشانگر باعث می‌شه شیشه‌ها خانواده‌شون رو بشناسن. یک exe → یه قفسه کامل مرورگرهای ایزوله.
- 🔐 **ایزوله‌ی واقعی** — هر شیشه: پروفایل خودش، کوکی‌های خودش، خزانه‌ی خودش (DPAPI در ویندوز / AES-256-GCM در لینوکس)، و آیکونِ رنگی خودش که مستقیم *توی exe* حک می‌شه.
- 🛰 **وی‌پی‌ان فضای کاربر، داک‌شده مثل اکستنشن** — WireGuard (boringtun + smoltcp)، VLESS / Trojan روی TLS (rustls)، زنجیره‌ی SOCKS5؛ یه ورودی SOCKS5 محلی فقط ترافیک وب‌ویوهای مرورگر رو مسیریابی می‌کنه. پنل پایینِ پنجره داک می‌شه (`Ctrl+P`)، نه یه تب: بستیش هیچ فضایی نمی‌گیره. بدون TUN، بدون ادمین، سیستم دست‌نخورده.
- ⬇️ **دانلودها کجا می‌رن؟ جایی که خودت گفتی** — یه پوشه برای همه‌ی شیشه‌ها + اعلان پایان دانلود.
- 🪶 **سبک و بدون نصب** — exe حدود ۳ مگابایت، deb حدود ۱ مگابایت؛ از هر پوشه‌ای اجرا می‌شه.
- 🚪 **بستی یعنی بسته شد** — هیچ پروسه‌ی شبحِ WebView توی تسک‌منیجر نمی‌مونه؛ بسته‌شدن آخرین پنجره یعنی کل شیشه از رم پاک شد.
- 📈 **آمار زنده‌ی وی‌پی‌ان** — پینگ، سرعت، آپ‌تایم، ارسال/دریافت و نمودار خطیِ ترافیک، هم توی داک و هم توی لانچر؛ هر کانفیگ جزئیاتِ پارس‌شده‌ش رو نشون می‌ده.
- 🧭 **کاشی‌های پربازدید** توی صفحه‌ی شروع — سایت‌های پراستفاده‌ی همین شیشه، با یه کلیک.
- 🛡 **مقاوم در برابر وب** — یه صفحه‌ی وب هیچ‌وقت نمی‌تونه به خزانه، کوکی، هیستوری، پوشه‌ی دانلود یا کانفیگ‌های وی‌پی‌انِ تو دست بزنه؛ این دستورها فقط از صفحه‌های داخلی قبول می‌شن.
- 🧪 **تست‌شده مثل اینکه مهمه** — ۷۸ تست واحد + ۴ تست E2E (هندشیک دوطرفه‌ی WireGuard، رفت‌وبرگشت VLESS حتی با `type=ws`، زنجیره‌ی SOCKS5) و یه ماتریسِ ۴۲تایی UI، همه سبز توی CI هر دو پلتفرم.

## 📥 نصب

| سیستم | روش |
|---|---|
| **ویندوز** | `JarBrowser.exe` رو از [ریلیزها](../../releases/latest) بگیر — هر جا دلت خواست بذار، اجرا کن. همین و تمام. *(نیاز به WebView2 Runtime — روی وین ۱۰/۱۱ از قبل نصبه.)* |
| **دبیان / اوبونتو / مینت** | `sudo apt install ./jarbrowser_4.11.132-1_amd64.deb` |

> اولین اجرا ریشه‌ی داده رو می‌سازه (`C:\JarBrowser` در ویندوز / `~/.local/share/jarbrowser` در لینوکس). exe رو هرجا ببری، مرورگر داده‌ش رو همیشه از ریشه‌ی ثابت می‌خونه — هیچی به هم نمی‌ریزه.
>
> از `.deb` نصب کردی؟ لانچر توی `/usr/bin` زندگی می‌کنه که کاربرت اجازه‌ی نوشتن نداره؛ شیشه‌ها خودکار توی `~/.local/share/jarbrowser/browsers` ساخته می‌شن — قفسه دقیقاً مثل قبل کار می‌کنه، بدون `sudo`.

## 🤝 بیا شریک بشی — این پروژه دنبال vibe-code توئه

بیشترِ جَربِرَوزِر رو **ایجنت‌های هوش مصنوعی با کدبیس وایب کردن** ساختن — هر فیچری که بالا می‌بینی (تب‌ها، خزانه، وی‌پی‌ان، بخش‌های لانچر) از یه گفتگو شروع شد، نه یه سند رسمی. اگه تا حالا به هیچ پروژه‌ای کد ندادی، این ریپو دقیقاً جاییه که ترس رو جا بذاری:

- 🧠 **[AI_PROMPT.md](AI_PROMPT.md)** رو بخون — سند کاملِ تحویل پروژه: معماری، پروتکل ریلیز، و همه‌ی قواعد سخت‌گیرانه. طوری نوشته شده که *تو* (یا هوش‌مصنوعی که برات کار می‌کنه) بتونی سرِ سرد هر کاری رو بگیری.
- 📜 **[`history.md`](history.md)** رو بخون — همه‌ی ریلیزها از v0.1.0 تا امروز، دونه‌دونه؛ کل داستان این ریپو.
- 🌱 **وایب‌های اولِ خوب** (هر کدوم یه تسکِ واقعی و مستقله):
  - یه موتور جستجو به `ENGINES` توی `src/lib.rs` اضافه کن (یه خط + اندپوینتِ autocomplete توی `main.rs`)؛
  - یه کلمه‌ی جدید به اسمِ شیشه‌ها توی `src/names.rs` اضافه کن؛
  - یه صفحه‌ی داخلی رو ترجمه کن (رشته‌ها توی `src/ui.rs` هستن)؛
  - یه آمار جدید به کارتِ وضعیت وی‌پی‌ان اضافه کن؛
  - برای چیزی که پیدا کردی یه تست واحد بنویس — سوئیت سریعه و مهربونه.
- 🧪 **در ۶۰ ثانیه اجراش کن:** `cargo test` · `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump` · `node scripts/ui_verify.mjs /tmp/pages` (نیاز به `npm i playwright`). هر چک، تعداد دقیق پیام‌های IPC و صفر خطای کنسول رو assert می‌کنه، پس تغییرت نمی‌تونه بی‌صدا یه کلیک رو خراب کنه.
- 💬 ایشو بزن و بگو چی دوست داری ببینی — حتی خودِ آرزو هم یه مشارکته.

**بیا شیشه‌ی خودت رو با وایب‌کد خلق کن.** ایشو، PR، حتی ایده‌ی نصفه — همه خوش‌اومدن. توی این شیشه جا هست.

## 📜 مقاله

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

اگه یه مرورگر می‌تونه یه کیهانِ دربسته باشه، پس کیهانی که داری این متن رو توش می‌خونی چیه؟ مقاله فلسفه‌ش رو می‌کَنده؛ باینری مکانیکش رو نشون می‌ده. مقاله رو ذکر کن، باهاش بحث کن، یا هر دو رو توی دو شیشه‌ی جدا باز نگه دار. 😉

<div dir="rtl" align="center">
<sub>اگه یه شیشه‌ای لبخند رو لبات آورد، به ریپو ستاره بده — واقعاً کمک می‌کنه بقیه پیداش کنن. 🫙✨</sub>
</div>

---
---

<div align="center">

<a id="chinese"></a>
<img src="docs/brands/banner-zh.jpg" alt="JarBrowser — 一个可执行文件 · 无数浏览器" width="720"/>

# 罐子浏览器

**一个程序。无限个隔离浏览器。内置用户态 VPN。免安装、免管理员权限。**

**🆕 v4.9 — 液态版：** 窗口不再使用系统标题栏——**最小化 / 最大化 / 关闭三个按钮与标签页同高**（可拖动、双击最大化、任意边缘可调整大小），标签页显示**网站真实图标**，整套界面**液态玻璃化**，深浅色切换移入**设置**。底层修复：开启 VPN 不再导致标签页创建失败（即「白屏、新标签页打不开」），连接时不再重载任何页面，**波斯语 / 阿拉伯语 / 西里尔键盘布局下快捷键照常可用**，深色主题不再吞掉输入的文字，WireGuard 终于会重发握手，**本地代理终于真正可用**——此前版本的代理监听器从未被轮询，Windows 上**任何页面都打不开**（“未响应”、无网络）。现在程序会先自检代理是否真的能转发数据，并且 **VPN 路由在 Linux 上同样可用**。新增 **Network** 设置，三种模式：*系统网络*（遵循你系统自带的 VPN/代理）、*不使用 VPN*、*浏览器 VPN*（仅本浏览器），切换即时生效。重复打开程序会给出明确提示；关闭启动器会最小化到 **系统托盘**。[完整发布说明 →](../../releases/latest)

📞 **+98 999 960 295** · ✈️ Telegram：**[@daronelydev](https://t.me/daronelydev)** — 问题、想法、罐子，欢迎来聊。

[English](#english) · [فارسی](#farsi) · **中文** · [Русский](#russian)

</div>

## 🫙 这是什么？

`JarBrowser.exe` 的每一份拷贝都能**自我复制**出一个新浏览器。每个拷贝——一个*罐子*——拥有独立的 cookie、密码、历史、图标与配色。不需要虚拟机、不需要容器、不需要管理员权限：一个文件夹里的几个 exe，每一个都是一个封闭的小宇宙。

而它们**全部是同一个程序**。这个想法足够离奇，最终成了一篇哲学论文——[*The Jar Hypothesis: 罐中之宇宙的实在性探索*](https://zenodo.org/records/24743692)（DOI: [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)）。这个仓库就是那个思想实验的可运行实体：罐中之宇宙，不止能读到——**还能下载**。

## ⚡ 60 秒速览

| | |
|---|---|
| **启动器——你的「地窖」**：所有罐子陈列在架子上，可搜索，各自拥有配色与图标。双击启动。「新建罐子」就是二进制在复制自己。 | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **每个罐子里都是完整浏览器**：多标签、地址栏（网址或搜索）、Chrome 式密码库、原生深色外壳。整个窗口就是整个罐子。 | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **像扩展一样的 VPN**：工具栏的闪电按钮（或 `Ctrl+P`）在窗口底部停靠一条纤细的 VPN 面板——选配置、连接、看实时统计——页面位置一动不动。不是标签页，零占位：关掉就消失。 | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **启动器的 VPN 控制室**：WireGuard / VLESS / Trojan / SOCKS5 隧道在应用内部运行，只有 JarBrowser 的窗口走隧道。配置、自动连接、实时统计。 | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **订阅一步导入** — 把订阅链接粘进 VPN 区：程序自动抓取（隧道在线时走隧道）、解码 base64 墙、导入所有能解析的配置，重复导入原地刷新。 | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **属于这个罐子的历史** — `Ctrl+H` 打开本罐自己的历史：按天分组、可搜索、一键回访。 | <img src="docs/brands/shot-history.png" width="440"/> |
| **每罐一主题** — 工具栏的月亮把所有内置页面切换成极光暗色主题，每个罐子各自记住自己的选择。 | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **真正生效的设置**：浏览器文件夹、下载文件夹、默认搜索引擎——整个安装的所有罐子共享。 | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |

## ✨ 亮点

- 🪟 **自己的窗口外观** — 没有系统标题栏：罐子名、标签页与最小化 / 最大化 / 关闭按钮同处一行，就像 Chrome。可拖动、双击最大化、从任意边缘调整大小。
- 🖼 **真实网站图标** — 每个标签页显示站点自己的 logo（与页面同一条路由获取，按主机缓存）。
- 💧 **液态玻璃界面** — 半透明卡片与工具栏、弹簧式过渡、带流光的「新建罐子」按钮、背景极光。
- ⌨️ **不怕键盘布局的快捷键** — `Ctrl+T / W / H / J / P / R / L` 绑定在物理按键上，波斯语、阿拉伯语、西里尔布局同样可用。
- 🔌 **连接 VPN 不会打扰页面** — 路由在本地代理内部切换，不重建任何标签页，滚动位置、表单与视频状态都保留。
- 🫙 **自我复制的浏览器**——新建罐子即二进制自拷贝并附加家族标记；标记让罐子们认出彼此。一个 exe → 一整架子隔离浏览器。
- 🔐 **真隔离**——每个罐子：独立 profile、独立 cookie、独立密码库（Windows 用 DPAPI / Linux 用 AES-256-GCM），还有直接烧进 exe 的彩色图标。
- 🛰 **用户态 VPN，扩展式停靠**——WireGuard（boringtun + smoltcp）、VLESS / Trojan over TLS（rustls）、SOCKS5 链式；本地 SOCKS5 入站只路由浏览器自身的 webview。面板停靠在窗口底部（`Ctrl+P`），不是标签页：关掉后不占任何空间。没有 TUN、没有管理员、系统不受影响。
- ⬇️ **下载去你指定的地方**——全部罐子共用一个下载文件夹，完成时弹提示。
- 🪶 **小巧免安装**——exe 约 3 MB，deb 约 1 MB，放哪都能跑。
- 🚪 **关了就是关了**——任务管理器里不会残留 WebView 幽灵进程；最后一个窗口关掉，整个罐子就从内存里消失。
- 📈 **实时 VPN 遥测**——延迟、吞吐、在线时长、收发字节与滚动流量曲线（面板与启动器都有）；每条配置可展开查看解析后的服务器 / 传输 / TLS 细节。
- 🧭 **起始页「常访站点」磁贴**——本罐子自己的高频站点，一键直达。
- 🛡 **对网页加固**——任何网页都无法触碰你的密码库、cookie、历史、下载目录或 VPN 配置；这些命令只接受内部页面。
- 🧪 **认真测试**——78 个单元 + 4 个 E2E（WireGuard 双端握手、VLESS 往返含 `type=ws`、SOCKS5 链）与 42 项无头 UI 矩阵，双平台 CI 全绿。

## 📥 安装

| 系统 | 方式 |
|---|---|
| **Windows** | 从 [Releases](../../releases/latest) 下载 **`JarBrowser.exe`**——放在任意位置直接运行，即装即用。*（需要 WebView2 Runtime——Win 10/11 已预装。）* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_4.11.132-1_amd64.deb` |

> 首次运行建立数据根目录（Windows: `C:\JarBrowser`；Linux: `~/.local/share/jarbrowser`）。exe 放到哪里都行——浏览器永远从固定根目录读数据，怎么搬都不会坏。

## 🤝 来参与——这个项目期待你的 vibe-code

JarBrowser 的相当一部分是 **AI 智能体与代码库「共鸣」出来的**——你看到的每个功能（标签页、密码库、VPN、启动器分区）都始于一次对话而非一份规格书。如果你从未给任何项目贡献过代码，这个仓库就是为克服恐惧而生的好地方：

- 🧠 读 **[AI_PROMPT.md](AI_PROMPT.md)**——完整的项目交接文档：架构、发布协议、每一条来之不易的规则。写它的目的就是让*你*（或替你干活的 AI）能零上下文接手任意任务。
- 📜 读 **[`history.md`](history.md)**——从 v0.1.0 至今的每一次发布，逐条记录。这就是本仓库的全部故事。
- 🌱 好的上手 vibe：罐子名字生成器、再加一个搜索引擎、更好看的空状态、一个新的 VPN 统计项、再翻译一个页面。开个 issue 说说你想看到什么——愿望本身就是贡献。

**来把你的罐子 vibe 出来吧。** issue、PR、半成型的点子——全都欢迎。罐子里还有位置。

## 📜 论文

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

如果一个浏览器可以是一个封闭宇宙，那你正用来阅读这段文字的这个又是什么？论文探讨形而上学；二进制演示机制。引用它、反驳它，或者干脆把两个各开在一个罐子里。

<div align="center">
<sub>如果哪个罐子让你笑了，给仓库点个 star——真的能帮更多人找到它。🫙✨</sub>
</div>

---
---

<div align="center">

<a id="russian"></a>
<img src="docs/brands/banner-ru.jpg" alt="JarBrowser — Один файл. Бесконечные браузеры." width="720"/>

# JarBrowser

**Один бинарник. Бесконечно изолированных браузеров. Встроенный VPN в user-space. Без установки и прав администратора.**

**🆕 v4.9 — «жидкий» релиз:** у окна больше нет системного заголовка — **кнопки свернуть / развернуть / закрыть стоят вровень с вкладками** (перетаскивайте, двойной клик — развернуть, размер меняется за любой край), во вкладках **настоящие иконки сайтов**, весь интерфейс стал **«жидким стеклом»**, а переключатель темы переехал в **Настройки**. Под капотом: включение VPN больше не ломает создание вкладок (тот самый «белый экран, новая вкладка не открывается»), подключение больше не перезагружает ни одной страницы, **горячие клавиши работают при персидской / арабской / кириллической раскладке**, тёмная тема больше не «съедает» вводимый текст, WireGuard наконец повторяет рукопожатие, а **локальный прокси наконец-то жив** — в прошлых версиях его слушатели никогда не опрашивались, и в Windows **не открывалась ни одна страница** («не отвечает», нет интернета). Теперь приложение сначала проверяет, что прокси реально передаёт данные, и **маршрутизация VPN работает и в Linux**. Новое: настройка **Network** с тремя режимами — *системный интернет* (учитывается ваш системный VPN/прокси), *без VPN* и *VPN браузера* (только для этого браузера), переключение мгновенное. Повторный запуск теперь понятно сообщает, что программа уже открыта, а закрытие лаунчера сворачивает его в **системный трей**. [Полные заметки о релизе →](../../releases/latest)

📞 **+98 999 960 295** · ✈️ Telegram: **[@daronelydev](https://t.me/daronelydev)** — вопросы, идеи, банки, welcome.

[English](#english) · [فارسی](#farsi) · [中文](#chinese) · **Русский**

</div>

## 🫙 Что это?

Каждая копия `JarBrowser.exe` **клонирует саму себя** в новый браузер. Каждая копия — *банка (jar)* — получает собственные cookies, пароли, историю, иконку и цвет. Никаких виртуалок, контейнеров и прав администратора: папка с exe-файлами, где каждый — замкнутая вселенная.

**И всё это — одна программа.** Идея дошла до того, что стала философской статьёй — [*The Jar Hypothesis: исследование реальности, существования и вселенной внутри банки*](https://zenodo.org/records/24743692) (DOI: [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)). Этот репозиторий — работающий артефакт мысленного эксперимента: вселенную в банке не просто читают — **её скачивают**.

## ⚡ Тур на 60 секунд

| | |
|---|---|
| **Лаунчер — ваш «погреб»**: все банки на полке, с поиском, у каждой свой цвет и иконка. Двойной клик — запуск. «Новая банка» — это бинарник копирует сам себя. | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **Внутри каждой банки — полноценный браузер**: вкладки, адресная строка (URL или поиск), хранилище паролей в стиле Chrome, тёмный нативный шелл. Всё окно = вся банка. | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **VPN как расширение**: болт на панели (или `Ctrl+P`) пристыковывает к низу окна тонкую VPN-панель — выбрал конфиг, подключился, смотри живую статистику — а страница остаётся на месте. Не вкладка, не мусор: закрыл — занимает ноль места. | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **Пульт VPN в лаунчере**: туннели WireGuard / VLESS / Trojan / SOCKS5 работают внутри приложения, через них идут только окна JarBrowser. Конфиги, автоподключение, живая статистика. | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **Подписка в один встав** — вставьте ссылку подписки в разделе VPN: приложение само скачает её (через туннель, если он поднят), декодирует base64-стену и импортирует все читаемые конфиги. | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **История, принадлежащая банке** — `Ctrl+H` открывает историю именно этой банки: по дням, с поиском, клик — и вы вернулись. | <img src="docs/brands/shot-history.png" width="440"/> |
| **Тёмная тема для каждой банки** — луна на панели переключает все внутренние страницы в тёмную «полярную» тему; выбор запоминается у каждой банки свой. | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **Настройки, которые правда работают**: папка браузеров, папка загрузок, поисковик по умолчанию — общие для всех банок установки. | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |

## ✨ Что цепляет

- 🪟 **Своё оформление окна** — никакого системного заголовка: имя банки, вкладки и кнопки свернуть / развернуть / закрыть стоят в одну линию, как в Chrome. Перетаскивайте, двойной клик — развернуть, размер меняется за любой край.
- 🖼 **Настоящие иконки сайтов** — каждая вкладка показывает логотип сайта (берётся тем же маршрутом, что и страница, кэшируется по хосту).
- 💧 **«Жидкое стекло»** — полупрозрачные карточки и панели, пружинные переходы, кнопка «Новая банка» с бликом, полярное сияние на фоне.
- ⌨️ **Горячие клавиши, которым не мешает раскладка** — `Ctrl+T / W / H / J / P / R / L` привязаны к физическим клавишам: персидская, арабская и кириллическая раскладки тоже работают.
- 🔌 **Подключение VPN не трогает страницы** — маршрут переключается внутри локального прокси, ни одна вкладка не пересоздаётся: прокрутка, формы и видео остаются на месте.
- 🫙 **Самоклонирующиеся браузеры** — «новая банка» = бинарник копирует себя с маркером в конце; по маркеру банки узнают семью. Один exe → целая полка изолированных браузеров.
- 🔐 **Настоящая изоляция** — у каждой банки: свой профиль, свои cookies, своё хранилище паролей (DPAPI на Windows / AES-256-GCM на Linux), свой цветной значок, вшитый прямо в exe.
- 🛰 **VPN в user-space, пристыкован как расширение** — WireGuard (boringtun + smoltcp), VLESS / Trojan поверх TLS (rustls), цепочки SOCKS5; локальный SOCKS5-вход маршрутизирует только webview браузера. Панель пристыковывается к низу окна (`Ctrl+P`), а не занимает вкладку: закрыли — ноль места. Без TUN-адаптера, без админа, система не затрагивается.
- ⬇️ **Загрузки падают туда, куда вы сказали** — одна папка для всех банок + уведомления о завершении.
- 🪶 **Крошечный, без установки** — exe ~3 МБ, deb ~1 МБ, запускается из любой папки.
- 🚪 **Закрыл — закрылось** — фантомных WebView-процессов в диспетчере задач не остаётся; закрытие последнего окна выгружает банку из памяти целиком.
- 📈 **Живая телеметрия VPN** — пинг, скорость, аптайм, отправлено/получено и бегущий спарклайн трафика (и в доке, и в лаунчере); у каждой конфигурации можно раскрыть разобранные сервер / транспорт / TLS.
- 🧭 **Плитки «часто посещаемых»** на стартовой странице — топ сайтов именно этой банки в один клик.
- 🛡 **Защита от веба** — страница никогда не сможет тронуть ваше хранилище паролей, cookies, историю, папку загрузок или конфиги VPN: эти команды принимаются только от внутренних страниц.
- 🧪 **Тесты на серьёзках** — 78 unit + 4 E2E (двухсторонний WireGuard handshake, roundtrip VLESS включая `type=ws`, цепочка SOCKS5) и headless UI-матрица из 42 проверок, всё зелёное в CI на обеих платформах.

## 📥 Установка

| ОС | Как |
|---|---|
| **Windows** | Скачайте **`JarBrowser.exe`** из [Releases](../../releases/latest) — положите куда угодно и запустите. Это вся установка. *(Нужен WebView2 Runtime — на Win 10/11 уже стоит.)* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_3.10.1-1_amd64.deb` |

> Первый запуск создаёт корень данных (`C:\JarBrowser` на Windows / `~/.local/share/jarbrowser` на Linux). exe можно переносить куда угодно — браузер всегда читает данные из фиксированного корня, ничего не ломается.

## 🤝 Присоединяйтесь — проект ждёт ваш vibe-code

Значительная часть JarBrowser написана **AI-агентами, «вайбившими» с кодовой базой** — каждая фича выше (вкладки, хранилище, VPN, секции лаунчера) начиналась как разговор, а не спека. Если вы никогда не контрибьютили — этот репозиторий специально хорошее место сбросить страх:

- 🧠 Прочитайте **[AI_PROMPT.md](AI_PROMPT.md)** — полный документ передачи проекта: архитектура, релизный протокол, все выстраданные правила. Написан так, чтобы *вы* (или работающий на вас AI) могли взять любую задачу с нуля.
- 📜 Прочитайте **[`history.md`](history.md)** — каждый релиз от v0.1.0 до сегодня, по одной записи. Это вся история репозитория.
- 🌱 Хорошие первые вайбы: генератор имён банок, ещё одна поисковая система, красивый empty-state, новая VPN-метрика, перевод ещё одной страницы. Откройте issue с тем, чего бы хотелось — даже само желание уже вклад.

**Завайбкóдьте свою банку в существование.** Issues, PR, полуидеи — всё welcome. В банке есть место.

## 📜 Статья

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

Если браузер может быть замкнутой вселенной — что тогда та, в которой вы читаете этот текст? Статья разбирает метафизику; бинарник демонстрирует механику. Цитируйте, спорьте, или держите обе открытыми в разных банках.

<div align="center">
<sub>Если какая-то банка заставила вас улыбнуться — поставьте star: это правда помогает другим найти проект. 🫙✨</sub>
</div>

---

<div align="center">
<sub>🫙 JarBrowser v4.11.132 · <a href="../../releases">Releases</a> · <a href="AI_PROMPT.md">AI_PROMPT.md</a> · <a href="history.md">history.md</a> · paper: <a href="https://doi.org/10.5281/zenodo.24743692">10.5281/zenodo.24743692</a></sub>
</div>
