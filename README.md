<div align="center">

<a id="english"></a>

# 🫙 JarBrowser

<img src="docs/brands/banner-en.jpg" alt="JarBrowser — one executable, many isolated browsers" width="880"/>

**One executable, as many isolated browsers as you want, with a VPN built in. No installer, no admin rights.**

[![Release](https://img.shields.io/github/v/release/Daronely/JarBrowser?color=FFB020&label=download)](../../releases/latest)
[![CI](https://github.com/Daronely/JarBrowser/actions/workflows/build-release.yml/badge.svg)](../../actions/workflows/build-release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![DOI](https://img.shields.io/badge/DOI-10.5281%2Fzenodo.24743692-8A2BE2.svg)](https://doi.org/10.5281/zenodo.24743692)

`Windows` · `Debian / Ubuntu (.deb)` · `Rust + WebView` · `~3 MB exe` · `no telemetry`

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Download_for_Windows-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="Download JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Download_for_Linux-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="Download the .deb"/></a>

**New in v4.15:** the scrollbars are the app's own instead of Windows', a new jar follows your system theme (and Settings has a *Sync with Windows* chip), the toolbar star saves favorites, and a tab that is loading says so. This release also fixes 55 bugs, two of them security holes in how pages are kept away from your vault. [Release notes](../../releases/latest)

📞 **+98 999 996 0295** · ✈️ Telegram: **[@daronelydev](https://t.me/daronelydev)** — questions, ideas, jars.

**English** · [فارسی](#farsi) · [中文](#chinese) · [Русский](#russian)

</div>

---

## What is this?

`JarBrowser.exe` copies itself to make a new browser. Each copy (a *jar*) keeps its own cookies, passwords, history, favorites, icon and color. There is no VM and no container involved, and nothing is installed system-wide: you end up with a folder of exes, each one a separate browser.

They are all the same program. That idea turned into a philosophy paper, [*The Jar Hypothesis*](https://zenodo.org/records/24743692) (DOI [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)). This repository is the working version of the thought experiment.

## 60-second tour

<table>
<tr><td width="440">

**The launcher**<br/>
<sub>Every jar on one shelf, searchable, each with its own color and icon. Double-click to open. "New jar" is `fs::copy(self)` plus a marker at the end of the file.</sub>

</td><td>

<img src="docs/brands/shot-launcher.png" width="440"/>

</td></tr>
<tr><td width="440">

**A real browser in every jar**<br/>
<sub>Tabs with site favicons, an address bar that decides between a URL and a search, a password vault, favorites, and a window with no OS title bar: the min / max / close buttons sit level with the tabs.</sub>

</td><td>

<img src="docs/brands/shot-browser-full.png" width="440"/>

</td></tr>
<tr><td width="440">

**Favorites**<br/>
<sub>The star in the toolbar (or `Ctrl+D`) keeps the page. Starred pages show up on the start page, and the Favorites page lists them with a search box.</sub>

</td><td>

<img src="docs/brands/shot-favorites.png" width="440"/>

</td></tr>
<tr><td width="440">

**VPN that behaves like an extension**<br/>
<sub>The bolt (or `Ctrl+P`) docks a panel at the bottom: pick a config, connect, watch the numbers. It is not a tab, so the page you were reading stays where it was.</sub>

</td><td>

<img src="docs/brands/shot-vpn-dock.png" width="440"/>

</td></tr>
<tr><td width="440">

**The launcher's VPN manager**<br/>
<sub>WireGuard, VLESS, Trojan and SOCKS5 tunnels run inside the app and route only JarBrowser windows. Configs, auto-connect, live stats.</sub>

</td><td>

<img src="docs/brands/shot-vpn-launcher.png" width="440"/>

</td></tr>
<tr><td width="440">

**Subscriptions in one paste**<br/>
<sub>Drop a subscription URL into the VPN section. It is fetched (through the tunnel when one is up), decoded, and every config it can read is imported. Importing again refreshes the list.</sub>

</td><td>

<img src="docs/brands/shot-subscription.png" width="440"/>

</td></tr>
<tr><td width="440">

**History per jar**<br/>
<sub>`Ctrl+H` opens this jar's history: grouped by day, searchable, one click to go back. Jars do not share it.</sub>

</td><td>

<img src="docs/brands/shot-history.png" width="440"/>

</td></tr>
<tr><td width="440">

**Light, dark, or whatever Windows is doing**<br/>
<sub>Settings → Appearance has three chips. A new jar starts on *Sync with Windows* and switches with the system theme; web pages keep their own colors.</sub>

</td><td>

<img src="docs/brands/shot-newtab-dark.png" width="440"/>

</td></tr>
<tr><td width="440">

**Settings that change something**<br/>
<sub>Browsers folder, downloads folder, default search engine, network mode: shared by every jar of the installation.</sub>

</td><td>

<img src="docs/brands/shot-settings-launcher.png" width="440"/>

</td></tr>
</table>

## Who is it for?

- **Several accounts on one machine.** Five clients, five logins, no shared cookies. Each jar is a separate identity.
- **QA and frontend work.** A clean profile per test run, made in one click and deleted with its data.
- **Privacy without a VM.** Nothing is installed system-wide and no admin rights are needed. The VPN routes only JarBrowser windows.
- **People who like small tools.** About 3 MB, no telemetry, no account, and source you can read in an afternoon.

## What it does

- **Its own window frame.** No OS title bar: the jar name, the tabs and the min / max / close buttons share one row. Drag it, double-click to maximize, resize from any edge.
- **Self-cloning browsers.** A new jar is the binary copying itself with a marker appended; the marker is how jars recognize each other.
- **Real isolation.** Each jar has its own profile, cookie store, vault (DPAPI on Windows, AES-256-GCM on Linux) and an icon stamped into the exe.
- **A userspace VPN.** WireGuard (boringtun + smoltcp), VLESS and Trojan over TLS (rustls) including `type=ws`, SOCKS5 chaining. A local proxy routes the browser's webviews, so there is no TUN adapter and nothing changes for the rest of the machine.
- **Connecting does not disturb a page.** The proxy switches routes internally, so no tab is rebuilt: scroll position, forms and video state survive.
- **Three ways to reach the internet.** Settings → Network: *System internet* (chain through your own proxy, or dial and follow the system routing table), *No VPN* (dial directly, ignore the system proxy) and *Browser VPN* (a config routes this browser only). Switching is instant.
- **Favorites, history and a password vault per jar.** Star a page, search your history, save logins with a Chrome-style bubble and autofill them on the way back.
- **A theme that follows the system.** New jars sync with Windows; you can pin a jar to light or dark.
- **Shortcuts that survive your keyboard layout.** `Ctrl+T / W / H / J / P / R / L / D`, `Ctrl+Tab` and `Alt+←/→` are bound to physical keys, so a Persian, Arabic or Cyrillic layout gets them too.
- **Omnibox suggestions** from your history and the search engine's autocomplete, with arrow-key navigation.
- **Downloads go where you told them to**, with a toast when they finish.
- **Opening the app twice says so.** Closing the launcher hides it in the system tray (left click shows it, right click → Quit); `JARB_NO_TRAY=1` keeps close = quit.
- **Pages are kept away from your data.** A website cannot reach the vault, cookies, history, favorites, downloads folder, VPN configs or the window controls; those commands only answer JarBrowser's own pages, and only with a one-time token that page was given.
- **It exits when you close it.** No WebView processes left behind in Task Manager.

## Why not just…?

| | JarBrowser | Chrome profiles | Firefox containers | a VM |
|---|---|---|---|---|
| Isolated cookies / logins | ✅ per jar | ⚠️ same browser process | ⚠️ same process | ✅ |
| Runs from a USB stick, no install | ✅ | ❌ | ❌ | ❌ |
| VPN for the browser only | ✅ | ❌ | ❌ | ⚠️ |
| Size | ~3 MB | ~300 MB | ~80 MB | GBs |
| Admin rights needed | ❌ | ❌ | ❌ | ✅ |
| One click for a new identity | ✅ | ⚠️ | ⚠️ | ❌ |

## Install

| OS | How |
|---|---|
| **Windows** | Download **`JarBrowser.exe`** from [Releases](../../releases/latest), put it anywhere, run it. That is the whole install. *(Needs the WebView2 Runtime, which ships with Windows 10/11.)* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_4.15.187-1_amd64.deb` |

The first run creates the data root (`C:\JarBrowser` on Windows, `~/.local/share/jarbrowser` on Linux):

```
C:\JarBrowser\
├── JarBrowser.exe          ← the launcher (can live anywhere)
├── Crimson7.exe            ← a browser you created
├── Bolt9.exe               ← …and another
└── profiles\
    ├── Crimson7\           ← cookies, sessions, passwords, favorites, settings
    │   └── wv2\            ← WebView2 user-data folder
    └── Bolt9\
```

Move an exe wherever you like: a browser always reads its data from the fixed root. Deleting a jar from the launcher removes its exe and its profile folder.

Installed from the `.deb`? The launcher sits in `/usr/bin`, which your user cannot write to, so jars are created in `~/.local/share/jarbrowser/browsers` instead. The shelf works the same way and never needs `sudo`.

**Open a link in a jar from anywhere:** `Crimson7.exe https://example.com` starts that jar on that page, which is handy as a "default browser" for a second identity.

## Contributing

Much of JarBrowser was written by AI agents working in this codebase, feature by feature, starting from conversations rather than specs. If you have never contributed to anything, this is a forgiving place to start:

- Read **[`AI_PROMPT.md`](AI_PROMPT.md)** first. It is the hand-off document: architecture, the release protocol, and the rules that were learned the hard way.
- Read **[`history.md`](history.md)** for what each release changed.
- Small tasks that are real and self-contained:
  - add a search engine to `ENGINES` in `src/lib.rs` (one line, plus its autocomplete endpoint in `main.rs`);
  - add a word to the jar-name generator in `src/names.rs`;
  - translate one internal page (the strings are in `src/ui.rs`);
  - add a stat to the VPN status card;
  - write a unit test for something you found.
- Run it: `cargo test`, then `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump`, then `node scripts/ui_verify.mjs /tmp/pages` (needs `npm i playwright`). The UI scripts assert the exact IPC payloads and zero console errors, so a change cannot silently break a click.

Issues, pull requests and half-formed ideas are all welcome.

## FAQ

**Is it really one binary?** Yes. The launcher and every browser are the same exe; a jar is a copy with a family marker and a color icon.

**Does the VPN touch my whole system?** No. The tunnel runs in userspace behind a local proxy that only JarBrowser's webviews use.

**What happens to my pages when I connect?** Nothing. The route changes inside the proxy; no tab is rebuilt.

**Does it work on Linux?** Yes: Debian 12+ and Ubuntu 24+ (`.deb`), on X11 (XWayland on a Wayland session), including the VPN. `JARB_NO_PROXY=1` opts out and browses directly.

**Can a website see my other jars?** No. Each jar has its own WebView profile directory, and privileged commands only answer internal pages.

**Where are my passwords?** In the jar's profile, sealed with Windows DPAPI or AES-256-GCM on Linux. Nothing is uploaded.

## The paper

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

The paper argues the metaphysics; the binary demonstrates the mechanics.

## Build from source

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

Rust 1.87+. Every tag runs the [build-release workflow](../../actions/workflows/build-release.yml), which attaches the Windows exe and the `.deb` to the release. The suite is 88 unit tests, 4 end-to-end tests, and 173 headless UI checks, green on both platforms.

**Dev loop:** `scripts/ui_matrix.mjs` and `scripts/ui_verify.mjs` (headless UI checks) · `scripts/screenshots.mjs` + `scripts/screenshots.py` (regenerate the tour images) · `scripts/run_ui.sh` + `scripts/test_window_linux.sh` (drive the real window under Xvfb).

## Privacy

- Passwords are sealed with DPAPI (Windows) or AES-256-GCM (Linux), per user, and never leave the disk.
- No telemetry, no accounts, no network calls of its own.
- The launcher never renders web content; browsers never manage other browsers.

## License

MIT. Do whatever, no warranty.

<div align="center">
<sub>If a jar made you smile somewhere, star the repo. 🫙</sub>
</div>

---
---

<div dir="rtl" align="center">

<a id="farsi"></a>
<img src="docs/brands/banner-fa.jpg" alt="جَربِرَوزِر — یک فایل، بی‌نهایت مرورگر" width="880"/>

# جَربِرَوزِر

**یک فایل اجرایی، هر چند تا مرورگرِ ایزوله که بخوای، با وی‌پی‌ان داخلی. بدون نصب، بدون دسترسی ادمین.**

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_دانلود_ویندوز-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="دانلود JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_دانلود_لینوکس-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="دانلود deb"/></a>

**جدید در v4.15:** اسکرول‌بارها دیگه مالِ خودِ برنامه‌ست نه ویندوز، شیشه‌ی جدید با تمِ سیستم بالا میاد (و توی تنظیمات گزینه‌ی «سینک با ویندوز» هست)، ستاره‌ی تولبار صفحه‌های محبوب رو نگه می‌داره، و تبی که داره لود می‌شه نشون می‌ده. این نسخه ۵۵ باگ هم درست کرده که دوتاشون حفره‌ی امنیتی توی فاصله‌گرفتنِ صفحه‌های وب از خزانه‌ی پسورد بودن. [یادداشت ریلیز](../../releases/latest)

📞 **+98 999 996 0295** · ✈️ تلگرام: **[@daronelydev](https://t.me/daronelydev)** — سؤال، ایده، شیشه.

[English](#english) · **فارسی** · [中文](#chinese) · [Русский](#russian)

</div>

<div dir="rtl">

## این چیه؟

`JarBrowser.exe` از خودش کپی می‌گیره و یه مرورگر جدید می‌سازه. هر کپی — یه **شیشه** — کوکی‌ها، پسوردها، تاریخچه، محبوب‌ها، آیکون و رنگ خودش رو داره. نه ماشین مجازی، نه کانتینر، نه چیزی که روی سیستم نصب بشه: یه پوشه از exeها که هر کدوم یه مرورگرِ جداست.

و همه‌شون یه برنامه‌ان. همین ایده تبدیل شد به یه مقاله‌ی فلسفی، [*The Jar Hypothesis*](https://zenodo.org/records/24743692) (DOI [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)). این ریپو نسخه‌ی کارکردیِ همون آزمایش فکریه.

## تور ۶۰ ثانیه‌ای

| | |
|---|---|
| **لانچر** — همه‌ی شیشه‌ها روی یه قفسه، قابل جستجو، هر کدوم رنگ و آیکون خودش. دابل‌کلیک = باز شدن. «شیشه‌ی جدید» یعنی باینری داره خودش رو کپی می‌کنه. | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **یه مرورگرِ کامل داخل هر شیشه** — تب‌ها با لوگوی واقعی سایت‌ها، نوار آدرس (آدرس یا جستجو)، خزانه‌ی پسورد، محبوب‌ها، و پنجره‌ای بدون نوار عنوان ویندوز: دکمه‌های مینیمایز/ماکسیمایز/بستن هم‌سطح تب‌ها نشستن. | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **محبوب‌ها** — ستاره‌ی تولبار (یا `Ctrl+D`) صفحه رو نگه می‌داره. صفحه‌های ستاره‌خورده میان توی صفحه‌ی شروع، و صفحه‌ی Favorites با کادر جستجو فهرستشون می‌کنه. | <img src="docs/brands/shot-favorites.png" width="440"/> |
| **وی‌پی‌ان مثل یه اکستنشن** — آیکون صاعقه (یا `Ctrl+P`) یه پنل باریک پایین پنجره باز می‌کنه: کانفیگ رو انتخاب کن، وصل شو، آمار رو ببین. تب نیست، پس صفحه‌ای که می‌خوندی سر جاش می‌مونه. | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **مدیریت وی‌پی‌ان توی لانچر** — تانل‌های WireGuard، VLESS، Trojan و SOCKS5 داخل خود برنامه اجرا می‌شن و فقط پنجره‌های جَربِرَوزِر ازشون رد می‌شن. کانفیگ‌ها، اتصال خودکار، آمار زنده. | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **سابسکریپشن با یه paste** — لینک ساب رو بنداز توی بخش وی‌پی‌ان؛ خودش می‌گیره (اگه تونل وصل باشه از توی تونل)، دیکد می‌کنه و هر کانفیگی که بتونه بخونه وارد می‌کنه. | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **هیستوری مخصوص هر شیشه** — `Ctrl+H` هیستوری همین شیشه رو باز می‌کنه: گروه‌بندی روزانه، قابل جستجو، یه کلیک تا بازگشت. | <img src="docs/brands/shot-history.png" width="440"/> |
| **لایت، دارک، یا هر چی ویندوز می‌گه** — تنظیمات → Appearance سه تا گزینه داره. شیشه‌ی جدید روی «سینک با ویندوز» شروع می‌کنه و با تم سیستم عوض می‌شه؛ صفحه‌های وب رنگ خودشون رو نگه می‌دارن. | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **تنظیماتی که واقعاً کار می‌کنن** — پوشه‌ی مرورگرها، پوشه‌ی دانلودها، موتور جستجوی پیش‌فرض، حالت شبکه؛ مشترک بین همه‌ی شیشه‌های نصب. | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |

## به درد کی می‌خوره؟

- **چند تا اکانت روی یه سیستم.** پنج تا مشتری، پنج تا لاگین، بدون کوکی مشترک. هر شیشه یه هویت جداست.
- **تست و فرانت‌اند.** برای هر بار تست یه پروفایل تمیز، با یه کلیک ساخته می‌شه و با داده‌هاش پاک می‌شه.
- **حریم خصوصی بدون ماشین مجازی.** چیزی روی سیستم نصب نمی‌شه و ادمین نمی‌خواد. وی‌پی‌ان فقط پنجره‌های جَربِرَوزِر رو مسیریابی می‌کنه.
- **کسایی که ابزار کوچیک دوست دارن.** حدود ۳ مگابایت، بدون تله‌متری، بدون اکانت، و سورسی که می‌شه توی یه بعدازظهر خوندش.

## چه کارهایی می‌کنه

- **پنجره‌ی خودمون.** بدون نوار عنوان ویندوز: اسم شیشه، تب‌ها و دکمه‌های مینیمایز/ماکسیمایز/بستن توی یه ردیف. بکش، دابل‌کلیک کن، از هر لبه‌ای سایزش رو عوض کن.
- **مرورگرهای خودتکثیرشونده.** شیشه‌ی جدید یعنی باینری خودش رو با یه نشانگر کپی می‌کنه؛ همون نشانگر باعث می‌شه شیشه‌ها همدیگه رو بشناسن.
- **ایزوله‌ی واقعی.** هر شیشه پروفایل، کوکی، خزانه (DPAPI در ویندوز / AES-256-GCM در لینوکس) و آیکونِ حک‌شده توی exe خودش رو داره.
- **وی‌پی‌ان فضای کاربر.** WireGuard (boringtun + smoltcp)، VLESS و Trojan روی TLS (rustls) همراه با `type=ws`، زنجیره‌ی SOCKS5. یه پروکسی محلی فقط وب‌ویوهای مرورگر رو مسیریابی می‌کنه؛ نه TUN، نه ادمین، و بقیه‌ی سیستم دست‌نخورده.
- **وصل شدن هیچ صفحه‌ای رو تکون نمی‌ده.** مسیر داخل پروکسی عوض می‌شه و هیچ تبی دوباره ساخته نمی‌شه: اسکرول، فرم‌ها و ویدیو سر جاشون می‌مونن.
- **سه راه برای رسیدن به اینترنت.** تنظیمات → Network: «اینترنت سیستم» (از پروکسی خودت رد می‌شه، وگرنه مستقیم می‌زنه)، «بدون وی‌پی‌ان» (مستقیم، پروکسی سیستم نادیده گرفته می‌شه) و «وی‌پی‌ان مرورگر» (فقط همین مرورگر). عوض کردنش فوریه.
- **محبوب‌ها، هیستوری و خزانه‌ی پسورد برای هر شیشه.** صفحه‌ها رو ستاره بزن، تاریخچه‌ت رو بگرد، پسوردها با حبابِ سبک کروم ذخیره و موقع برگشت پر می‌شن.
- **تمی که با سیستم هماهنگه.** شیشه‌های جدید با ویندوز سینک می‌شن؛ می‌تونی یه شیشه رو روی لایت یا دارک قفل کنی.
- **شورت‌کات‌هایی که با کیبورد فارسی هم کار می‌کنن.** `Ctrl+T / W / H / J / P / R / L / D`، `Ctrl+Tab` و `Alt+←/→` روی کلید فیزیکی بسته شدن، نه روی حرفِ چیدمان.
- **پیشنهاد توی نوار آدرس** از هیستوری و تکمیل خودکار موتور جستجو، با کلیدهای جهت‌نما.
- **دانلودها می‌رن همون‌جا که گفتی**، با اعلان پایان دانلود.
- **باز کردن دوباره‌ی برنامه پیام واضح می‌ده.** بستن لانچر می‌برتش توی System Tray (کلیک چپ = نمایش، کلیک راست → Quit)؛ با `JARB_NO_TRAY=1` بستن یعنی خروج.
- **صفحه‌های وب به داده‌هات دسترسی ندارن.** یه سایت نمی‌تونه به خزانه، کوکی، هیستوری، محبوب‌ها، پوشه‌ی دانلود، کانفیگ‌های وی‌پی‌ان یا کنترل‌های پنجره دست بزنه؛ این دستورها فقط از صفحه‌های خودِ برنامه قبول می‌شن، اون هم با یه توکن یک‌بارمصرف که همون صفحه گرفته.
- **بستی یعنی بسته شد.** هیچ پروسه‌ی WebView توی تسک‌منیجر جا نمی‌مونه.

## نصب

| سیستم | روش |
|---|---|
| **ویندوز** | `JarBrowser.exe` رو از [ریلیزها](../../releases/latest) بگیر، هر جا خواستی بذار و اجرا کن. همین و تمام. *(نیاز به WebView2 Runtime — روی وین ۱۰/۱۱ از قبل هست.)* |
| **دبیان / اوبونتو / مینت** | `sudo apt install ./jarbrowser_4.15.187-1_amd64.deb` |

> اولین اجرا ریشه‌ی داده رو می‌سازه (`C:\JarBrowser` در ویندوز / `~/.local/share/jarbrowser` در لینوکس). exe رو هرجا ببری، مرورگر داده‌ش رو از ریشه‌ی ثابت می‌خونه. پاک کردن یه شیشه از لانچر، exe و پوشه‌ی پروفایلش رو با هم حذف می‌کنه.
>
> از `.deb` نصب کردی؟ لانچر توی `/usr/bin` زندگی می‌کنه که کاربرت اجازه‌ی نوشتن نداره؛ شیشه‌ها خودکار توی `~/.local/share/jarbrowser/browsers` ساخته می‌شن. قفسه دقیقاً مثل قبل کار می‌کنه و هیچ‌وقت `sudo` نمی‌خواد.

## مشارکت

بخش بزرگی از جَربِرَوزِر رو ایجنت‌های هوش مصنوعی توی همین کدبیس نوشتن؛ هر فیچری که بالا می‌بینی از یه گفتگو شروع شد، نه از یه سند رسمی. اگه تا حالا به هیچ پروژه‌ای کد ندادی، این‌جا جای راحتیه برای شروع:

- اول **[`AI_PROMPT.md`](AI_PROMPT.md)** رو بخون: معماری، پروتکل ریلیز، و قواعدی که با بدبختی به دست اومدن.
- **[`history.md`](history.md)** رو بخون تا ببینی هر نسخه چی عوض کرده.
- کارهای کوچیک و واقعی:
  - یه موتور جستجو به `ENGINES` توی `src/lib.rs` اضافه کن (یه خط، به‌علاوه‌ی اندپوینت autocomplete توی `main.rs`)؛
  - یه کلمه به مولد اسم شیشه‌ها توی `src/names.rs` اضافه کن؛
  - یه صفحه‌ی داخلی رو ترجمه کن (رشته‌ها توی `src/ui.rs` هستن)؛
  - یه آمار جدید به کارت وضعیت وی‌پی‌ان اضافه کن؛
  - برای چیزی که پیدا کردی یه تست واحد بنویس.
- اجراش کن: `cargo test`، بعد `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump`، بعد `node scripts/ui_verify.mjs /tmp/pages` (نیاز به `npm i playwright`). اسکریپت‌های UI تعداد دقیق پیام‌های IPC و صفر خطای کنسول رو چک می‌کنن، پس تغییرت نمی‌تونه بی‌صدا یه کلیک رو خراب کنه.

ایشو، PR و ایده‌های نصفه همه خوش‌اومدن.

## مقاله

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

مقاله فلسفه‌ش رو می‌گه؛ باینری مکانیکش رو نشون می‌ده.

<div dir="rtl" align="center">
<sub>اگه یه شیشه‌ای لبخند رو لبات آورد، به ریپو ستاره بده. 🫙</sub>
</div>

---
---

<div align="center">

<a id="chinese"></a>
<img src="docs/brands/banner-zh.jpg" alt="JarBrowser — 一个可执行文件 · 无数浏览器" width="720"/>

# 罐子浏览器

**一个可执行文件，想开多少个隔离浏览器就开多少个，内置 VPN。免安装、免管理员权限。**

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_下载_Windows-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="下载 JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_下载_Linux-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="下载 deb"/></a>

**v4.15 新增：** 滚动条换成应用自己的样式（不再是 Windows 默认那条）；新建的罐子默认跟随系统主题，设置里多了「Sync with Windows」；工具栏的星标可以收藏页面；标签页加载时会有动画。这一版还修了 55 个 bug，其中两个是网页与密码库之间的安全漏洞。[发布说明](../../releases/latest)

📞 **+98 999 996 0295** · ✈️ Telegram：**[@daronelydev](https://t.me/daronelydev)** — 问题、想法、罐子，欢迎来聊。

[English](#english) · [فارسی](#farsi) · **中文** · [Русский](#russian)

</div>

## 这是什么？

`JarBrowser.exe` 会复制自己，生成一个新的浏览器。每一份拷贝（一个*罐子*）都有独立的 cookie、密码、历史、收藏、图标和配色。不需要虚拟机和容器，也不会往系统里装任何东西：最后你得到的是一文件夹的 exe，每一个都是独立的浏览器。

它们全是同一个程序。这个想法后来变成了一篇哲学论文 [*The Jar Hypothesis*](https://zenodo.org/records/24743692)（DOI [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)），这个仓库就是那个思想实验的可运行版本。

## 60 秒速览

| | |
|---|---|
| **启动器**：所有罐子在一个架子上，可搜索，各有配色和图标。双击打开。「新建罐子」就是二进制在复制自己。 | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **每个罐子里都是完整浏览器**：带网站图标的标签页、地址栏（网址或搜索）、密码库、收藏，以及没有系统标题栏的窗口——最小化 / 最大化 / 关闭与标签页同高。 | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **收藏**：工具栏的星标（或 `Ctrl+D`）把页面存下来。收藏的页面会出现在起始页，收藏页带搜索框。 | <img src="docs/brands/shot-favorites.png" width="440"/> |
| **像扩展一样的 VPN**：闪电按钮（或 `Ctrl+P`）在窗口底部停靠一条面板——选配置、连接、看实时数据。它不是标签页，所以正在读的页面不会动。 | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **启动器里的 VPN 管理**：WireGuard、VLESS、Trojan、SOCKS5 隧道在应用内部运行，只有 JarBrowser 的窗口走隧道。配置、自动连接、实时统计。 | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **订阅一步导入**：把订阅链接粘进 VPN 区，程序自己抓取（隧道在线时走隧道）、解码，并导入所有能解析的配置。 | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **属于这个罐子的历史**：`Ctrl+H` 打开本罐自己的历史，按天分组、可搜索、点一下就回去。 | <img src="docs/brands/shot-history.png" width="440"/> |
| **浅色、深色，或者跟随 Windows**：设置 → Appearance 有三个选项。新建的罐子默认「Sync with Windows」，随系统主题切换；网页保持自己的配色。 | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **真正生效的设置**：浏览器文件夹、下载文件夹、默认搜索引擎、网络模式，整个安装的所有罐子共享。 | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |

## 适合谁

- **一台机器上要登好几个账号**：五个客户、五个登录，cookie 互不相通。
- **测试与前端**：每次测试一个干净的配置，一键创建，连数据一起删除。
- **不想要虚拟机又要隐私**：不装系统级组件，不需要管理员权限，VPN 只路由 JarBrowser 的窗口。
- **喜欢小工具的人**：约 3 MB，没有遥测，没有账号，源码一个下午能读完。

## 它能做什么

- **自己的窗口边框**：没有系统标题栏，罐子名、标签页和最小化 / 最大化 / 关闭在同一行。可拖动、双击最大化、任意边缘调整大小。
- **自我复制的浏览器**：新建罐子就是二进制复制自己并附加一个标记，罐子靠这个标记互相识别。
- **真正的隔离**：每个罐子有自己的 profile、cookie、密码库（Windows 用 DPAPI，Linux 用 AES-256-GCM），图标直接写进 exe。
- **用户态 VPN**：WireGuard（boringtun + smoltcp）、VLESS / Trojan over TLS（rustls，含 `type=ws`）、SOCKS5 链。本地代理只路由浏览器的 webview，没有 TUN 适配器，不影响系统其他部分。
- **连接 VPN 不会打扰页面**：路由在本地代理内部切换，不重建任何标签页，滚动位置、表单和视频状态都保留。
- **三种上网方式**：设置 → Network：*系统网络*（走你自己的代理，没有就直接拨号）、*不使用 VPN*（直接拨号，忽略系统代理）、*浏览器 VPN*（只有这个浏览器走隧道）。切换即时生效。
- **每个罐子的收藏、历史和密码库**：星标页面、搜索历史、像 Chrome 一样弹窗保存登录并在下次自动填充。
- **跟随系统的主题**：新罐子与 Windows 同步，也可以单独固定为浅色或深色。
- **不怕键盘布局的快捷键**：`Ctrl+T / W / H / J / P / R / L / D`、`Ctrl+Tab`、`Alt+←/→` 绑定在物理按键上，波斯语、阿拉伯语、西里尔布局同样可用。
- **地址栏建议**：来自历史记录和搜索引擎自动补全，可用方向键选择。
- **下载去你指定的地方**，完成时提示。
- **重复打开会明确提示**。关闭启动器会收进系统托盘（左键显示，右键 → Quit）；`JARB_NO_TRAY=1` 保留「关闭即退出」。
- **网页碰不到你的数据**：网站无法访问密码库、cookie、历史、收藏、下载目录、VPN 配置或窗口控制；这些命令只接受 JarBrowser 自己的页面，而且要带上那个页面拿到的一次性令牌。
- **关了就是关了**：任务管理器里不会残留 WebView 进程。

## 安装

| 系统 | 方式 |
|---|---|
| **Windows** | 从 [Releases](../../releases/latest) 下载 **`JarBrowser.exe`**，放任意位置直接运行，即装即用。*（需要 WebView2 Runtime，Win 10/11 已预装。）* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_4.15.187-1_amd64.deb` |

> 首次运行建立数据根目录（Windows: `C:\JarBrowser`；Linux: `~/.local/share/jarbrowser`）。exe 放哪里都行，浏览器永远从固定根目录读数据。从启动器删除一个罐子，会连 exe 和它的 profile 一起删掉。
>
> 用 `.deb` 安装的？启动器在 `/usr/bin`，普通用户写不了，所以罐子会建在 `~/.local/share/jarbrowser/browsers`，全程不需要 `sudo`。

## 参与

JarBrowser 相当一部分是 AI 智能体在这个代码库里写出来的，上面每个功能都始于一次对话而不是规格书。如果你从没给开源项目贡献过代码，这里是个轻松的起点：

- 先读 **[`AI_PROMPT.md`](AI_PROMPT.md)**：架构、发布协议，以及那些来之不易的规则。
- 读 **[`history.md`](history.md)** 了解每个版本改了什么。
- 一些独立的小任务：
  - 给 `src/lib.rs` 的 `ENGINES` 加一个搜索引擎（一行，加上 `main.rs` 里的自动补全接口）；
  - 给 `src/names.rs` 的罐子名字生成器加一个词；
  - 翻译一个内部页面（字符串在 `src/ui.rs`）；
  - 给 VPN 状态卡加一项统计；
  - 为你发现的问题写一个单元测试。
- 跑起来：`cargo test`，然后 `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump`，再 `node scripts/ui_verify.mjs /tmp/pages`（需要 `npm i playwright`）。UI 脚本会断言 IPC 消息和零控制台错误，所以改动不会悄悄弄坏一个点击。

issue、PR、半成形的点子都欢迎。

## 论文

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

论文讲形而上学，二进制演示机制。

<div align="center">
<sub>如果哪个罐子让你笑了，给仓库点个 star。🫙</sub>
</div>

---
---

<div align="center">

<a id="russian"></a>
<img src="docs/brands/banner-ru.jpg" alt="JarBrowser — Один файл. Много браузеров." width="720"/>

# JarBrowser

**Один бинарник, сколько угодно изолированных браузеров и встроенный VPN. Без установки и прав администратора.**

<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Скачать_Windows-JarBrowser.exe-FFB020?style=for-the-badge&logo=windows&logoColor=black" alt="Скачать JarBrowser.exe"/></a>
<a href="../../releases/latest"><img src="https://img.shields.io/badge/⬇_Скачать_Linux-.deb_/_Debian_12+-2b313a?style=for-the-badge&logo=linux&logoColor=white" alt="Скачать deb"/></a>

**Новое в v4.15:** полосы прокрутки теперь свои, а не виндовые; новая банка по умолчанию следует системной теме (в настройках есть пункт «Sync with Windows»); звёздочка на панели сохраняет страницу в избранное; вкладка показывает, что она грузится. В этой версии также исправлено 55 ошибок, две из них — дыры в защите между веб-страницами и хранилищем паролей. [Заметки о релизе](../../releases/latest)

📞 **+98 999 996 0295** · ✈️ Telegram: **[@daronelydev](https://t.me/daronelydev)** — вопросы, идеи, банки.

[English](#english) · [فارسی](#farsi) · [中文](#chinese) · **Русский**

</div>

## Что это?

`JarBrowser.exe` копирует сам себя, чтобы получить новый браузер. У каждой копии (*банки*) свои cookies, пароли, история, избранное, иконка и цвет. Никаких виртуалок и контейнеров, ничего не ставится в систему: в итоге у вас папка с exe-файлами, и каждый — отдельный браузер.

И всё это одна программа. Идея дошла до философской статьи [*The Jar Hypothesis*](https://zenodo.org/records/24743692) (DOI [`10.5281/zenodo.24743692`](https://doi.org/10.5281/zenodo.24743692)), а этот репозиторий — работающая версия того мысленного эксперимента.

## Тур на 60 секунд

| | |
|---|---|
| **Лаунчер**: все банки на одной полке, с поиском, у каждой свой цвет и иконка. Двойной клик — запуск. «Новая банка» — это бинарник копирует сам себя. | <img src="docs/brands/shot-launcher.png" width="440"/> |
| **Внутри каждой банки — полноценный браузер**: вкладки с иконками сайтов, адресная строка (URL или поиск), хранилище паролей, избранное и окно без системного заголовка — кнопки свернуть / развернуть / закрыть стоят вровень с вкладками. | <img src="docs/brands/shot-browser-full.png" width="440"/> |
| **Избранное**: звёздочка на панели (или `Ctrl+D`) сохраняет страницу. Сохранённые страницы видны на стартовой, а на странице «Favorites» есть поиск. | <img src="docs/brands/shot-favorites.png" width="440"/> |
| **VPN как расширение**: болт (или `Ctrl+P`) пристыковывает к низу окна тонкую панель — выбрал конфиг, подключился, смотришь статистику. Это не вкладка, поэтому страница остаётся на месте. | <img src="docs/brands/shot-vpn-dock.png" width="440"/> |
| **Управление VPN в лаунчере**: туннели WireGuard, VLESS, Trojan и SOCKS5 работают внутри приложения, через них идут только окна JarBrowser. Конфиги, автоподключение, живая статистика. | <img src="docs/brands/shot-vpn-launcher.png" width="440"/> |
| **Подписка одним вставлением**: вставьте ссылку в разделе VPN — приложение скачает её (через туннель, если он поднят), декодирует и импортирует все читаемые конфиги. | <img src="docs/brands/shot-subscription.png" width="440"/> |
| **История, принадлежащая банке**: `Ctrl+H` открывает историю именно этой банки — по дням, с поиском, один клик и вы вернулись. | <img src="docs/brands/shot-history.png" width="440"/> |
| **Светлая, тёмная или как в Windows**: Настройки → Appearance, три пункта. Новая банка стартует на «Sync with Windows» и переключается вместе с системой; веб-страницы сохраняют свои цвета. | <img src="docs/brands/shot-newtab-dark.png" width="440"/> |
| **Настройки, которые правда работают**: папка браузеров, папка загрузок, поисковик по умолчанию, режим сети — общие для всех банок установки. | <img src="docs/brands/shot-settings-launcher.png" width="440"/> |

## Кому пригодится

- **Несколько аккаунтов на одной машине**: пять клиентов, пять логинов, cookies не смешиваются.
- **Тестирование и фронтенд**: чистый профиль на каждый прогон, создаётся одним кликом и удаляется вместе с данными.
- **Приватность без виртуальной машины**: ничего не ставится в систему, права администратора не нужны, VPN маршрутизирует только окна JarBrowser.
- **Тем, кто любит маленькие инструменты**: около 3 МБ, без телеметрии, без аккаунта, исходники читаются за вечер.

## Что он умеет

- **Своя рамка окна**: никакого системного заголовка — имя банки, вкладки и кнопки свернуть / развернуть / закрыть в одной строке. Перетаскивайте, двойной клик — развернуть, размер меняется за любой край.
- **Самоклонирующиеся браузеры**: новая банка — это бинарник, который копирует себя с маркером в конце; по маркеру банки узнают друг друга.
- **Настоящая изоляция**: у каждой банки свой профиль, свои cookies, своё хранилище паролей (DPAPI на Windows, AES-256-GCM на Linux) и иконка, вшитая в exe.
- **VPN в user-space**: WireGuard (boringtun + smoltcp), VLESS и Trojan поверх TLS (rustls, включая `type=ws`), цепочки SOCKS5. Локальный прокси маршрутизирует только webview браузера: без TUN-адаптера, без админа, система не затрагивается.
- **Подключение VPN не трогает страницы**: маршрут меняется внутри прокси, ни одна вкладка не пересоздаётся — прокрутка, формы и видео остаются на месте.
- **Три способа выйти в интернет**: Настройки → Network: *системный интернет* (через ваш прокси, а если его нет — напрямую), *без VPN* (напрямую, системный прокси игнорируется) и *VPN браузера* (только для этого браузера). Переключение мгновенное.
- **Избранное, история и пароли у каждой банки**: отмечайте страницы звёздочкой, ищите по истории, сохраняйте логины всплывающим окном в духе Chrome.
- **Тема, которая следует за системой**: новые банки синхронизируются с Windows, но можно закрепить светлую или тёмную.
- **Горячие клавиши, которым не мешает раскладка**: `Ctrl+T / W / H / J / P / R / L / D`, `Ctrl+Tab`, `Alt+←/→` привязаны к физическим клавишам, поэтому персидская, арабская и кириллическая раскладки тоже работают.
- **Подсказки в адресной строке** из истории и автодополнения поисковика, с управлением стрелками.
- **Загрузки падают туда, куда вы сказали**, с уведомлением о завершении.
- **Повторный запуск понятно сообщает, что программа уже открыта.** Закрытие лаунчера сворачивает его в системный трей (левый клик — показать, правый → Quit); `JARB_NO_TRAY=1` оставляет «закрыл — значит вышел».
- **Веб-страницы не достают до ваших данных**: сайт не может тронуть хранилище паролей, cookies, историю, избранное, папку загрузок, конфиги VPN или управление окном — эти команды принимаются только от собственных страниц JarBrowser и только с одноразовым токеном, который такой странице выдали.
- **Закрыл — закрылось**: фантомных WebView-процессов в диспетчере задач не остаётся.

## Установка

| ОС | Как |
|---|---|
| **Windows** | Скачайте **`JarBrowser.exe`** из [Releases](../../releases/latest), положите куда угодно и запустите. Это вся установка. *(Нужен WebView2 Runtime — на Win 10/11 уже стоит.)* |
| **Debian / Ubuntu / Mint** | `sudo apt install ./jarbrowser_4.15.187-1_amd64.deb` |

> Первый запуск создаёт корень данных (`C:\JarBrowser` на Windows / `~/.local/share/jarbrowser` на Linux). exe можно переносить куда угодно — браузер всегда читает данные из фиксированного корня. Удаление банки из лаунчера убирает и exe, и её папку профиля.
>
> Ставили из `.deb`? Лаунчер лежит в `/usr/bin`, куда обычному пользователю писать нельзя, поэтому банки создаются в `~/.local/share/jarbrowser/browsers` — без `sudo`.

## Как поучаствовать

Большую часть JarBrowser написали AI-агенты прямо в этом репозитории, фича за фичей, начиная с разговоров, а не со спецификаций. Если вы никогда не контрибьютили — это удобное место, чтобы начать:

- Сначала прочитайте **[`AI_PROMPT.md`](AI_PROMPT.md)**: архитектура, релизный протокол и правила, которые достались тяжёлым опытом.
- Прочитайте **[`history.md`](history.md)** — что менял каждый релиз.
- Небольшие самостоятельные задачи:
  - добавить поисковик в `ENGINES` в `src/lib.rs` (одна строка плюс эндпоинт автодополнения в `main.rs`);
  - добавить слово в генератор имён банок (`src/names.rs`);
  - перевести одну внутреннюю страницу (строки лежат в `src/ui.rs`);
  - добавить метрику в карточку статуса VPN;
  - написать юнит-тест на найденную проблему.
- Запустить: `cargo test`, затем `JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump`, затем `node scripts/ui_verify.mjs /tmp/pages` (нужен `npm i playwright`). UI-скрипты проверяют точные IPC-сообщения и отсутствие ошибок в консоли, так что изменение не сломает клик незаметно.

Issues, PR и полуидеи — всё welcome.

## Статья

> **The Jar Hypothesis: An Exploration of Reality, Existence, and the Universe Within a Jar**
> Ghoddousi, A. (2026). Zenodo. DOI: [10.5281/zenodo.24743692](https://doi.org/10.5281/zenodo.24743692)

Статья разбирает метафизику; бинарник демонстрирует механику.

<div align="center">
<sub>Если какая-то банка заставила вас улыбнуться — поставьте star. 🫙</sub>
</div>

---

<div align="center">
<sub>🫙 JarBrowser v4.15.187 · <a href="../../releases">Releases</a> · <a href="AI_PROMPT.md">AI_PROMPT.md</a> · <a href="history.md">history.md</a> · paper: <a href="https://doi.org/10.5281/zenodo.24743692">10.5281/zenodo.24743692</a></sub>
</div>
