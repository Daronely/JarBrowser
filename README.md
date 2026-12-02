# JarBrowser

<div dir="rtl">

## JarBrowser چیست؟

JarBrowser یک مرورگر کوچک و سبک برای ویندوز است که با زبان **Rust** نوشته شده و فلسفه‌اش این است:

> فقط برای جستجو، ذخیرهٔ گذرواژه و نگه‌داشتن سشن‌ها — نه وبگردی و امکانات اضافه.

### ایدهٔ اصلی

- **یک فایل exe = یک مرورگر.** هر exe — هر جای هر پوشه‌ای که باشد — یک مرورگر کامل است و تا ابد فایل اجرایی می‌ماند (منقضی نمی‌شود).
- **همهٔ داده‌ها همیشه در درایو C** در مسیر `C:\JarBrowser\profiles\<نام exe>` ذخیره می‌شود؛ کوکی‌ها، سشن‌ها، گذرواژه‌ها و تنظیمات. یعنی exe را هر جا ببری، داده‌ها سر جای خودشان در C هستند.
- **هر مرورگر کاملاً مستقل است:** سشن و کوکی‌های هر exe جدا از بقیه است؛ پس می‌توانی چند اکانت را کنار هم باز نگه داری.
- **کنترل پنل:** از داخل خود مرورگر می‌توانی مرورگر جدید بسازی (exe تازه با اسم و رنگ تصادفی در همان پوشه) یا مرورگرها را پاک کنی.

### امکانات

| امکان | توضیح |
|---|---|
| جستجو | با انتخاب موتور جستجو: Google, Bing, DuckDuckGo, YouTube, ویکی‌پدیای فارسی |
| ذخیرهٔ گذرواژه | هنگام ورود به سایت‌ها پیشنهاد ذخیره می‌شود؛ در صفحهٔ «گذرواژه‌ها» قابل مدیریت است |
| ورود خودکار | در صفحه‌های ورود، کاربر و گذرواژه به‌طور خودکار پر می‌شوند |
| سشن‌های جددا | هر مرورگر پوشهٔ دادهٔ مخصوص خودش را دارد — چند اکانت کنار هم |
| کنترل پنل | ساخت / اجرا / حذف مرورگرهای جدید با اسم و رنگ تصادفی |
| پنجرهٔ جدید | Ctrl+T یا از منوی شیشه‌ای |
| میان‌برها | Backspace / Alt+◀ ▶ برگشت و جلو — Ctrl+L جستجوی جدید — F5 بارگذاری مجدد |
| منوی شیشه‌ای | دکمهٔ گرد شیشهٔ جار پایین همهٔ صفحه‌ها برای دسترسی سریع |

### نصب

فایل `JarBrowser.exe` را از [Releases](../../releases) دانلود کن، هر پوشه‌ای که دوست داری بگذار و اجرایش کن. نصب و راه‌اندازی ندارد؛ در اولین اجرا پوشهٔ `C:\JarBrowser` ساخته می‌شود.

**پیش‌نیاز:** ویندوز ۱۰/۱۱ (x64) و WebView2 Runtime (در ویندوزهای جدید از پیش نصب است).

### نکات فنی

- هستهٔ نمایش صفحات همان WebView2 (هستهٔ Chromium) ویندوز است؛ یعنی همهٔ سایت‌ها مثل کروم رندر می‌شوند.
- `WebView2Loader.dll` داخل خود exe جاسازی شده و در اولین اجرا در `C:\JarBrowser\bin` قرار می‌گیرد؛ پس exe به‌تنهایی قابل حمل است.
- هر exe با کلید نام فایل خودش، پوشهٔ دادهٔ خودش را می‌سازد؛ کپی دستی یک exe (تغییر نام) هم به‌طور خودکار یک مرورگر جدید مستقل می‌سازد!
- فایل‌های exe خانوادهٔ JarBrowser با یک نشان انتهایی (marker) شناسایی می‌شوند.

### محدودیت‌های شناخته‌شده

- تب به‌معنای کروم ندارد؛ به‌جایش پنجره‌های جدید (با سشن مشترک همان مرورگر) باز می‌شوند.
- پاپ‌آپ‌های سایت‌ها در پنجرهٔ جدید باز می‌شوند (نه در تب).
- ذخیرهٔ گذرواژه‌ها در فایل JSON در پوشهٔ داده است (رمزنگاری ندارد)؛ محرمانگی در برابر بدافزار تضمین نمی‌شود.

</div>

---

## English

JarBrowser is a tiny Rust browser for Windows built around one idea: **one exe = one browser**, with all data on `C:\JarBrowser`, sessions/cookies fully isolated per exe, a built-in control panel to create/delete new browsers (random name + random colored jar logo), and a minimal search-first UI. See the Persian section above for the full feature table.

```
C:\JarBrowser\
├── instances.json        # registry: name, color, created
├── bin\WebView2Loader.dll
└── profiles\
    ├── JarBrowser\        # default browser: config, passwords, wv2 (cookies/sessions)
    ├── Lynx482\           # a "created" browser - fully isolated
    └── ...
```

### Build from source

```
cargo build --release --target x86_64-pc-windows-gnu   # or msvc on Windows
```

The only Windows APIs used are the WebView2 COM stack via [wry](https://crates.io/crates/wry)/[tao](https://crates.io/crates/tao), `UpdateResourceW` (per-instance icon swap), `LoadLibraryW` (embedded loader DLL) and `MessageBoxW`.

### License

MIT
