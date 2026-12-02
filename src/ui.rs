//! All HTML/CSS/JS for JarBrowser pages: start page, control panel, vault,
//! and the user script (injected into every page: floating jar pill, keyboard
//! shortcuts, password capture, autofill).

use crate::profile::{InstanceInfo, Profile, ENGINES, PALETTE};
use crate::selfrep;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Small colored jar SVG used in headers. `color` = fill hex.
fn jar_svg(color: &str, size: u32) -> String {
    format!(
        r##"<svg class="jb-logo" width="{size}" height="{size}" viewBox="0 0 64 64" aria-hidden="true">
<rect x="14" y="12" width="36" height="8" rx="2" fill="#8A93A0"/>
<rect x="16" y="7" width="32" height="6" rx="2" fill="#C6CDD8"/>
<rect x="17" y="20" width="30" height="6" fill="{color}" opacity="0.75"/>
<rect x="12" y="26" width="40" height="32" rx="5" fill="{color}"/>
<rect x="18" y="34" width="5" height="16" rx="2.5" fill="#FFFFFF" opacity="0.45"/>
<rect x="20" y="38" width="24" height="10" rx="2" fill="#FFFFFF" opacity="0.85"/>
<rect x="26" y="40" width="12" height="6" rx="1.5" fill="{color}"/>
</svg>"##,
        size = size,
        color = color
    )
}

fn engine_chips(current: &str) -> String {
    let mut s = String::new();
    for (k, label, _url) in ENGINES.iter() {
        let sel = if *k == current { " sel" } else { "" };
        s.push_str(&format!(
            r#"<span class="jb-eng{sel}" data-cmd="engine" data-engine="{k}">{label}</span>"#
        ));
    }
    s
}

// ---------------------------------------------------------------- START PAGE

pub fn start_body(p: &Profile) -> String {
    let color = PALETTE[p.color % 16];
    let engine = p.engine();
    format!(
        r#"<div class="jb-start">
  <div class="jb-start-inner">
    <div class="jb-start-logo">{logo}</div>
    <h1 class="jb-start-name">{name}</h1>
    <div class="jb-searchwrap">
      <input id="jb-q" type="text" placeholder="جستجو یا نشانی وب..." autocomplete="off" />
      <div class="jb-engines" id="jb-engines">{chips}</div>
    </div>
    <div class="jb-quick">
      <span class="jb-btn" data-cmd="panel">کنترل پنل</span>
      <span class="jb-btn" data-cmd="vault">گذرواژه‌ها</span>
      <span class="jb-btn" data-cmd="newwindow">پنجرهٔ جدید</span>
    </div>
    <p class="jb-foot">داده‌ها در {data} ذخیره می‌شوند — کوکی و سشن این مرورگر مستقل است</p>
  </div>
</div>"#,
        logo = jar_svg(color, 88),
        name = esc(&p.name),
        chips = engine_chips(&engine),
        data = esc(p.data_dir.to_string_lossy().as_ref()),
    )
}

// ---------------------------------------------------------------- PANEL PAGE

pub fn panel_body(p: &Profile, instances: &[InstanceInfo]) -> String {
    let color = PALETTE[p.color % 16];
    let mut rows = String::new();
    for inst in instances {
        let c = selfrep::color_hex(inst.color);
        let self_badge = if inst.is_self {
            r#"<span class="jb-badge">همین مرورگر</span>"#
        } else {
            ""
        };
        let run_cmd = if inst.is_self {
            r#"<span class="jb-mini" data-cmd="newwindow">اجرا</span>"#
        } else {
            r#"<span class="jb-mini ok" data-cmd="launch" data-name="{n}">اجرا</span>"#
        };
        let del_btn = if inst.is_self {
            String::new()
        } else {
            r#"<span class="jb-mini warn" data-cmd="delete" data-name="{n}">حذف</span>"#.to_string()
        };
        let open_data =
            r#"<span class="jb-mini" data-cmd="openfolder" data-name="{n}">پوشهٔ داده</span>"#;
        rows.push_str(&format!(
            r#"<div class="jb-row">
  <span class="jb-dot c{ci}"></span>
  <span class="jb-row-logo">{logo}</span>
  <div class="jb-row-info">
    <div class="jb-row-name">{n} {self_badge}</div>
    <div class="jb-row-path">{exe}</div>
  </div>
  <div class="jb-row-actions">{run_cmd}{del_btn}{open_data}</div>
</div>"#,
            ci = inst.color % 16,
            logo = jar_svg(c, 34),
            n = esc(&inst.name),
            self_badge = self_badge,
            exe = esc(inst.exe_path.to_string_lossy().as_ref()),
            run_cmd = run_cmd.replace("{n}", &esc(&inst.name)),
            del_btn = del_btn.replace("{n}", &esc(&inst.name)),
            open_data = open_data.replace("{n}", &esc(&inst.name)),
        ));
    }
    let warn = if p.base_fallback {
        r#"<p class="jb-warn">درایو C در دسترس نبود؛ داده‌ها در مسیر جایگزین ذخیره می‌شود.</p>"#
    } else {
        ""
    };
    format!(
        r#"<div class="jb-panel">
<div class="jb-panel-head">
  <div class="jb-ph-left">{logo} <h2>کنترل پنل JarBrowser</h2></div>
  <span class="jb-btn" data-cmd="home">بازگشت به جستجو</span>
</div>
<div class="jb-card jb-cur">
  <div class="jb-cur-name"><span class="jb-dot c{ci}"></span> {name} <span class="jb-badge">همین مرورگر</span></div>
  <div class="jb-cur-meta">
    <div>فایل اجرایی: <code>{exe}</code></div>
    <div>پوشهٔ داده: <code>{data}</code></div>
  </div>
  <div class="jb-row-actions">
    <span class="jb-mini" data-cmd="openfolder" data-name="{nm}">پوشهٔ داده</span>
    <span class="jb-mini" data-cmd="newwindow">پنجرهٔ جدید</span>
    <span class="jb-mini" data-cmd="vault">گذرواژه‌ها</span>
  </div>
  {warn}
</div>
<div class="jb-card">
  <h3>مرورگرهای خانواده ({count})</h3>
  <p class="jb-hint">هر مرورگر یک exe مستقل با اسم و رنگ دلخواه است؛ کوکی‌ها، سشن‌ها و گذرواژه‌هایش کاملاً جدا نگه داشته می‌شود. چند اکانت را می‌توانی کنار هم باز نگه داری.</p>
  <div class="jb-list">{rows}</div>
</div>
<div class="jb-card jb-create">
  <span class="jb-big" data-cmd="create">مرورگر جدید بساز</span>
  <p class="jb-hint">یک exe تازه با اسم تصادفی و رنگ تصادفی همین‌جا ساخته می‌شود — سشن‌هایش از همهٔ مرورگرهای دیگر جداست.</p>
</div>
<div class="jb-foot2">JarBrowser نسخهٔ 1.0 — همهٔ داده‌ها در <code>{base}</code></div>
</div>"#,
        logo = jar_svg(color, 40),
        name = esc(&p.name),
        ci = p.color % 16,
        exe = esc(p.exe_path.to_string_lossy().as_ref()),
        data = esc(p.data_dir.to_string_lossy().as_ref()),
        nm = esc(&p.name),
        warn = warn,
        count = instances.len(),
        rows = rows,
        base = esc(p.base_dir.to_string_lossy().as_ref()),
    )
}

// ---------------------------------------------------------------- VAULT PAGE

pub fn vault_body(p: &Profile) -> String {
    let color = PALETTE[p.color % 16];
    let vault = p.vault();
    let mut rows = String::new();
    if vault.is_empty() {
        rows.push_str(r#"<div class="jb-empty">هنوز گذرواژه‌ای ذخیره نشده است.<br>وقتی در سایتی وارد شوی، پیشنهاد ذخیرهٔ گذرواژه نمایش داده می‌شود.</div>"#);
    }
    for (i, e) in vault.iter().enumerate() {
        rows.push_str(&format!(
            r#"<div class="jb-vrow" data-search="{host} {user} {title}">
  <div class="jb-vrow-info">
    <div class="jb-vrow-host">{host}</div>
    <div class="jb-vrow-sub">{title} — کاربر: {user}</div>
  </div>
  <input class="jb-pass" type="password" readonly value="{pass}" />
  <div class="jb-row-actions">
    <span class="jb-mini" data-cmd="__showpass">نمایش</span>
    <span class="jb-mini" data-cmd="__copypass">کپی</span>
    <span class="jb-mini warn" data-cmd="pwddel" data-idx="{i}">حذف</span>
  </div>
</div>"#,
            host = esc(&e.host),
            title = esc(&e.title),
            user = esc(&e.user),
            pass = esc(&e.pass),
            i = i,
        ));
    }
    format!(
        r#"<div class="jb-panel">
<div class="jb-panel-head">
  <div class="jb-ph-left">{logo} <h2>گذرواژه‌ها</h2></div>
  <span class="jb-btn" data-cmd="home">بازگشت به جستجو</span>
</div>
<div class="jb-card">
  <input id="jb-filter" class="jb-vfilter" placeholder="جستجو در گذرواژه‌ها..." />
  <div class="jb-list">{rows}</div>
  <p class="jb-hint">در صفحه‌های ورود، کاربر و گذرواژه به‌طور خودکار پر می‌شوند.</p>
</div>
</div>"#,
        logo = jar_svg(color, 40),
        rows = rows,
    )
}

// ---------------------------------------------------------------- CSS

pub fn page_css(p: &Profile) -> String {
    let accent = PALETTE[p.color % 16];
    format!(
        r##":root {{ --jb: {accent}; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: Tahoma, 'Segoe UI', sans-serif; direction: rtl; background: #f4f6fa; color: #1c2430; }}
code {{ font-family: Consolas, monospace; direction: ltr; unicode-bidi: embed; background: #eef1f6; padding: 1px 5px; border-radius: 4px; font-size: 12px; }}
.jb-start {{ min-height: 100vh; display: flex; align-items: center; justify-content: center; background: linear-gradient(160deg, #ffffff 0%, #eef2f9 60%, #e3eaf6 100%); }}
.jb-start-inner {{ text-align: center; padding: 40px 20px; width: 640px; max-width: 94vw; }}
.jb-start-logo svg {{ filter: drop-shadow(0 8px 18px rgba(0,0,0,.18)); }}
.jb-start-name {{ margin: 14px 0 22px; font-size: 26px; font-weight: 700; letter-spacing: .5px; }}
.jb-searchwrap input {{ width: 100%; font-size: 17px; padding: 14px 18px; border: 2px solid #d4dbe7; border-radius: 14px; outline: none; direction: rtl; background: #fff; transition: border .15s, box-shadow .15s; }}
.jb-searchwrap input:focus {{ border-color: var(--jb); box-shadow: 0 0 0 4px color-mix(in srgb, var(--jb) 22%, transparent); }}
.jb-engines {{ display: flex; gap: 6px; justify-content: center; margin-top: 12px; flex-wrap: wrap; }}
.jb-eng {{ padding: 6px 14px; border-radius: 999px; background: #e8edf6; color: #45506a; font-size: 13px; cursor: pointer; }}
.jb-eng:hover {{ background: #dde4f1; }}
.jb-eng.sel {{ background: var(--jb); color: #fff; font-weight: bold; }}
.jb-quick {{ display: flex; gap: 10px; justify-content: center; margin-top: 22px; }}
.jb-btn {{ display: inline-block; padding: 9px 18px; border-radius: 10px; background: #fff; border: 1px solid #d4dbe7; color: #2a3450; font-size: 14px; cursor: pointer; }}
.jb-btn:hover {{ border-color: var(--jb); color: var(--jb); }}
.jb-foot {{ margin-top: 28px; color: #7a8399; font-size: 12px; }}
.jb-panel {{ max-width: 760px; margin: 0 auto; padding: 18px; }}
.jb-panel-head {{ display: flex; align-items: center; justify-content: space-between; margin-bottom: 14px; }}
.jb-ph-left {{ display: flex; align-items: center; gap: 10px; }}
.jb-ph-left h2 {{ margin: 0; font-size: 20px; }}
.jb-card {{ background: #fff; border: 1px solid #e1e7f2; border-radius: 14px; padding: 16px; margin-bottom: 14px; box-shadow: 0 2px 10px rgba(20,30,60,.04); }}
.jb-card h3 {{ margin: 0 0 6px; font-size: 16px; }}
.jb-hint {{ color: #7a8399; font-size: 12.5px; margin: 6px 0 0; line-height: 1.9; }}
.jb-warn {{ color: #a25100; font-size: 12.5px; background: #fff3e0; border: 1px solid #ffd9a0; padding: 8px 10px; border-radius: 8px; }}
.jb-cur-name {{ font-size: 17px; font-weight: bold; display: flex; align-items: center; gap: 8px; }}
.jb-cur-meta {{ margin: 8px 0; color: #55617a; font-size: 13px; line-height: 2; }}
.jb-badge {{ background: color-mix(in srgb, var(--jb) 18%, #fff); color: #33415a; border: 1px solid color-mix(in srgb, var(--jb) 45%, #fff); font-size: 11px; border-radius: 999px; padding: 2px 8px; }}
.jb-row {{ display: flex; align-items: center; gap: 10px; padding: 10px; border-radius: 10px; border: 1px solid #edf1f8; margin-bottom: 8px; background: #fbfcff; }}
.jb-row:hover {{ border-color: #d9e2f2; }}
.jb-row-logo {{ flex-shrink: 0; }}
.jb-row-info {{ flex: 1; min-width: 0; }}
.jb-row-name {{ font-weight: bold; font-size: 14.5px; direction: ltr; text-align: left; unicode-bidi: embed; }}
.jb-row-path {{ color: #8a94a8; font-size: 11px; direction: ltr; text-align: left; unicode-bidi: embed; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
.jb-row-actions {{ display: flex; gap: 6px; flex-wrap: wrap; }}
.jb-mini {{ padding: 6px 12px; border-radius: 8px; background: #eef2fa; border: 1px solid #dbe3f2; color: #2a3450; font-size: 12.5px; cursor: pointer; white-space: nowrap; }}
.jb-mini:hover {{ background: #e3eaf8; }}
.jb-mini.ok {{ background: color-mix(in srgb, var(--jb) 15%, #fff); border-color: color-mix(in srgb, var(--jb) 40%, #fff); }}
.jb-mini.warn {{ color: #b02a2a; }}
.jb-big {{ display: inline-block; background: var(--jb); color: #fff; font-size: 16px; font-weight: bold; padding: 12px 22px; border-radius: 12px; cursor: pointer; }}
.jb-big:hover {{ filter: brightness(1.05); }}
.jb-create {{ text-align: center; }}
.jb-foot2 {{ text-align: center; color: #8a94a8; font-size: 12px; margin-top: 4px; }}
.jb-dot {{ width: 14px; height: 14px; border-radius: 50%; display: inline-block; flex-shrink: 0; }}
.jb-vfilter {{ width: 100%; font-size: 14px; padding: 10px 14px; border: 1.5px solid #d4dbe7; border-radius: 10px; outline: none; margin-bottom: 10px; }}
.jb-vrow {{ display: flex; align-items: center; gap: 10px; padding: 10px; border-radius: 10px; border: 1px solid #edf1f8; margin-bottom: 8px; background: #fbfcff; }}
.jb-vrow-info {{ flex: 1; min-width: 0; }}
.jb-vrow-host {{ font-weight: bold; direction: ltr; text-align: left; }}
.jb-vrow-sub {{ color: #8a94a8; font-size: 12px; }}
.jb-pass {{ width: 150px; border: 1px dashed #cbd5e8; border-radius: 8px; padding: 6px 8px; direction: ltr; text-align: left; font-family: Consolas, monospace; }}
.jb-empty {{ color: #7a8399; text-align: center; padding: 30px 10px; line-height: 2.2; }}
"##,
        accent = accent
    )
    // color classes for dots
    + &{
        let mut s = String::new();
        for (i, _c) in PALETTE.iter().enumerate() {
            s.push_str(&format!(".c{} {{ background: {}; }} ", i, PALETTE[i]));
        }
        s
    }
}

// ---------------------------------------------------------------- FULL PAGE

/// Initial page (used for with_html; inline style + bind script are allowed on
/// this internal page).
pub fn start_page_full(p: &Profile) -> String {
    format!(
        "<!DOCTYPE html><html dir=\"rtl\" lang=\"fa\"><head><meta charset=\"utf-8\"><title>{name}</title><style>{css}</style></head><body>{body}<script>try{{JarBrowser.setIdentity({ident});}}catch(e){{}}</script><script>try{{JarBrowser.bind(document);}}catch(e){{}}</script></body></html>",
        name = esc(&p.name),
        css = page_css(p),
        body = start_body(p),
        ident = p.identity_json(),
    )
}

// ---------------------------------------------------------------- USER SCRIPT

/// Injected into every page: pill, keyboard shortcuts, password capture,
/// autofill helper, page renderer, toasts.
pub const USER_JS: &str = r##"
(function () {
  'use strict';
  if (window.__jarBrowserInstalled) return;
  // only the top frame gets the pill / shortcuts (script runs in iframes too)
  try { if (window.top !== window) return; } catch (e) {}
  window.__jarBrowserInstalled = true;

  var ID = { name: 'JarBrowser', colorIdx: 0, colorHex: '#FFB020', baseDir: '', dataDir: '' };

  function send(obj) { try { window.ipc.postMessage(JSON.stringify(obj)); } catch (e) {} }
  function J(x) { return JSON.stringify(x); }

  // ---- UI css (color applied at runtime) ----
  var UI_CSS = [
    '.jb-pill{position:fixed;bottom:18px;right:18px;z-index:2147483000;direction:ltr;font-family:Segoe UI,Tahoma,sans-serif;}',
    '.jb-pill-btn{width:48px;height:48px;border-radius:50%;background:#FFB020;display:flex;align-items:center;justify-content:center;cursor:pointer;box-shadow:0 4px 14px rgba(0,0,0,.25);transition:transform .12s;}',
    '.jb-pill-btn:hover{transform:scale(1.08);}',
    '.jb-pill-menu{position:absolute;bottom:56px;right:0;background:#fff;border-radius:12px;box-shadow:0 8px 30px rgba(0,0,0,.18);padding:6px;display:none;flex-direction:column;min-width:180px;border:1px solid #e3e7f0;}',
    '.jb-pill.open .jb-pill-menu{display:flex;}',
    '.jb-pm{padding:8px 12px;border-radius:8px;font-size:13px;color:#2a3450;cursor:pointer;white-space:nowrap;direction:rtl;text-align:right;}',
    '.jb-pm:hover{background:#eef1f8;}',
    '.jb-pm-engs{display:flex;gap:4px;padding:4px 6px;border-top:1px solid #eef1f6;margin-top:4px;direction:ltr;justify-content:center;flex-wrap:wrap;}',
    '.jb-pm-eng{width:26px;height:26px;border-radius:50%;border:1px solid #dbe1ee;color:#2a3450;font-size:11px;font-weight:bold;display:flex;align-items:center;justify-content:center;cursor:pointer;background:#fff;}',
    '.jb-pm-eng:hover{background:#eef1f8;}',
    '.jb-toast{position:fixed;bottom:24px;left:50%;transform:translateX(-50%);z-index:2147483200;background:#1c2430;color:#fff;padding:10px 20px;border-radius:10px;font-size:13.5px;font-family:Segoe UI,Tahoma,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,.3);direction:rtl;max-width:80vw;}',
    '.jb-toast.ok{background:#14532d;}',
    '.jb-ovl{position:fixed;inset:0;background:rgba(20,28,45,.45);z-index:2147483100;display:flex;align-items:center;justify-content:center;font-family:Segoe UI,Tahoma,sans-serif;}',
    '.jb-card-ovl{background:#fff;border-radius:14px;padding:18px;width:420px;max-width:92vw;box-shadow:0 18px 50px rgba(0,0,0,.3);direction:rtl;}',
    '.jb-card-ovl h3{margin:0 0 10px;font-size:15px;color:#1c2430;}',
    '.jb-card-ovl input{width:100%;font-size:15px;padding:10px 12px;border:1.5px solid #d4dbe7;border-radius:10px;outline:none;direction:ltr;text-align:left;}',
    '.jb-card-ovl .jb-ovl-btns{display:flex;gap:8px;margin-top:14px;justify-content:flex-start;}',
    '.jb-ovl-b{flex:1;text-align:center;padding:9px;border-radius:9px;border:1px solid #dbe1ee;cursor:pointer;font-size:13.5px;}',
    '.jb-ovl-b.pri{background:#FFB020;color:#fff;border-color:#FFB020;font-weight:bold;}',
    '.jb-save{position:fixed;bottom:24px;left:50%;transform:translateX(-50%);z-index:2147483300;background:#fff;border-radius:12px;box-shadow:0 10px 34px rgba(0,0,0,.25);padding:12px 16px;display:flex;align-items:center;gap:12px;font-family:Segoe UI,Tahoma,sans-serif;direction:rtl;max-width:92vw;}',
    '.jb-save .jb-save-t{font-size:13px;color:#1c2430;line-height:1.8;}',
    '.jb-save .jb-save-t b{color:#0b57d0;direction:ltr;unicode-bidi:embed;}',
    '.jb-save button{border:none;border-radius:8px;padding:8px 14px;font-size:13px;cursor:pointer;}',
    '.jb-save .ok{background:#14532d;color:#fff;}',
    '.jb-save .no{background:#eef1f8;color:#555;}'
  ].join('');
  var uiSheet = null;

  function applyUiCss(doc) {
    try {
      var s = new CSSStyleSheet();
      s.replaceSync(UI_CSS.split('#FFB020').join(ID.colorHex));
      var cur = Array.prototype.slice.call(doc.adoptedStyleSheets || []);
      cur = cur.filter(function (x) { return x !== uiSheet; });
      cur.push(s);
      doc.adoptedStyleSheets = cur;
      uiSheet = s;
    } catch (e) {}
  }

  // ---- svg helpers ----
  function jarMini(fill) {
    return '<svg width="26" height="26" viewBox="0 0 64 64"><rect x="14" y="12" width="36" height="8" rx="2" fill="#8A93A0"/><rect x="16" y="7" width="32" height="6" rx="2" fill="#C6CDD8"/><rect x="17" y="20" width="30" height="6" fill="' + fill + '" opacity="0.75"/><rect x="12" y="26" width="40" height="32" rx="5" fill="' + fill + '"/><rect x="18" y="34" width="5" height="16" rx="2.5" fill="#fff" opacity="0.45"/><rect x="20" y="38" width="24" height="10" rx="2" fill="#fff" opacity="0.85"/><rect x="26" y="40" width="12" height="6" rx="1.5" fill="' + fill + '"/></svg>';
  }

  // ---- pill ----
  function initPill() {
    var doc = document;
    var old = doc.getElementById('jb-pill-root');
    if (old) old.parentNode.removeChild(old);
    applyUiCss(doc);
    var root = doc.createElement('div');
    root.id = 'jb-pill-root';
    root.className = 'jb-pill';
    var btn = doc.createElement('div');
    btn.className = 'jb-pill-btn';
    btn.setAttribute('data-cmd', '__pillToggle');
    btn.innerHTML = jarMini('#ffffff');
    var menu = doc.createElement('div');
    menu.className = 'jb-pill-menu';
    var items = [
      ['home', 'جستجوی جدید'],
      ['back', 'برگشت'],
      ['forward', 'جلو'],
      ['reload', 'بارگذاری مجدد'],
      ['addr', 'بازکردن نشانی'],
      ['newwindow', 'پنجرهٔ جدید'],
      ['vault', 'گذرواژه‌ها'],
      ['panel', 'کنترل پنل']
    ];
    for (var i = 0; i < items.length; i++) {
      var it = doc.createElement('div');
      it.className = 'jb-pm';
      it.setAttribute('data-cmd', items[i][0]);
      it.textContent = items[i][1];
      menu.appendChild(it);
    }
    var engs = doc.createElement('div');
    engs.className = 'jb-pm-engs';
    var es = [['google','G'],['bing','B'],['duckduckgo','D'],['youtube','Y'],['wikipedia','W']];
    for (var k = 0; k < es.length; k++) {
      var e = doc.createElement('span');
      e.className = 'jb-pm-eng';
      e.setAttribute('data-cmd', 'engine');
      e.setAttribute('data-engine', es[k][0]);
      e.textContent = es[k][1];
      engs.appendChild(e);
    }
    menu.appendChild(engs);
    root.appendChild(btn);
    root.appendChild(menu);
    (doc.body || doc.documentElement).appendChild(root);
  }

  // ---- password capture ----
  function fieldScore(inp) {
    var s = ((inp.name || '') + ' ' + (inp.id || '') + ' ' + (inp.autocomplete || '') + ' ' + (inp.placeholder || '')).toLowerCase();
    if (/user|email|login|phone|account|username|mail/.test(s)) return 2;
    return 1;
  }
  function captureSubmit(e) {
    try {
      var form = e.target;
      if (!form || !form.querySelectorAll) return;
      var pwd = form.querySelector('input[type=password]');
      if (!pwd || !pwd.value) return;
      var others = form.querySelectorAll('input:not([type=password])');
      var best = null, bestScore = 0;
      for (var i = 0; i < others.length; i++) {
        var o = others[i];
        var t = (o.type || 'text').toLowerCase();
        if (t !== 'text' && t !== 'email' && t !== 'tel') continue;
        if (!o.value) continue;
        var sc = fieldScore(o);
        if (sc > bestScore) { best = o; bestScore = sc; }
      }
      send({ cmd: 'pwdcap', url: location.href, user: best ? best.value : '', pass: pwd.value, title: document.title || '' });
    } catch (err) {}
  }

  // ---- save prompt ----
  function savePrompt(o) {
    try {
      var doc = document;
      var old = doc.getElementById('jb-save-root');
      if (old) old.parentNode.removeChild(old);
      var card = doc.createElement('div');
      card.className = 'jb-save';
      card.id = 'jb-save-root';
      var t = doc.createElement('div');
      t.className = 'jb-save-t';
      t.innerHTML = 'ذخیرهٔ گذرواژه برای <b>' + escapeHtml(o.user || '—') + '</b> در <b>' + escapeHtml(o.host) + '</b>؟';
      var ok = doc.createElement('button');
      ok.className = 'ok';
      ok.textContent = 'ذخیره';
      var no = doc.createElement('button');
      no.className = 'no';
      no.textContent = 'الان نه';
      ok.setAttribute('data-cmd', 'pwdsave');
      ok.setAttribute('data-url', o.url || '');
      ok.setAttribute('data-user', o.user || '');
      ok.setAttribute('data-pass', o.pass || '');
      ok.setAttribute('data-title', o.title || '');
      no.setAttribute('data-cmd', '__close');
      card.appendChild(t); card.appendChild(ok); card.appendChild(no);
      (doc.body || doc.documentElement).appendChild(card);
      setTimeout(function () { if (card.parentNode) card.parentNode.removeChild(card); }, 15000);
    } catch (err) {}
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  // ---- address bar overlay ----
  function addressBar() {
    try {
      var doc = document;
      var old = doc.getElementById('jb-addr-root');
      if (old) old.parentNode.removeChild(old);
      var ovl = doc.createElement('div');
      ovl.className = 'jb-ovl';
      ovl.id = 'jb-addr-root';
      var card = doc.createElement('div');
      card.className = 'jb-card-ovl';
      var h = doc.createElement('h3');
      h.textContent = 'نشانی وب یا عبارت جستجو';
      var inp = doc.createElement('input');
      inp.id = 'jb-addr-in';
      inp.placeholder = 'مثلاً google.com یا عبارت جستجو...';
      var btns = doc.createElement('div');
      btns.className = 'jb-ovl-btns';
      var go = doc.createElement('div');
      go.className = 'jb-ovl-b pri';
      go.setAttribute('data-cmd', '__addrGo');
      go.textContent = 'برو';
      var cl = doc.createElement('div');
      cl.className = 'jb-ovl-b';
      cl.setAttribute('data-cmd', '__close');
      cl.textContent = 'انصراف';
      btns.appendChild(go); btns.appendChild(cl);
      card.appendChild(h); card.appendChild(inp); card.appendChild(btns);
      ovl.appendChild(card);
      (doc.body || doc.documentElement).appendChild(ovl);
      inp.focus();
      inp.addEventListener('keydown', function (e) {
        if (e.key === 'Enter') send({ cmd: 'addr', v: inp.value });
        if (e.key === 'Escape') ovl.parentNode.removeChild(ovl);
      });
    } catch (err) {}
  }

  // ---- autofill ----
  function setVal(el, v) {
    try {
      var proto = Object.getPrototypeOf(el);
      var d = Object.getOwnPropertyDescriptor(proto, 'value');
      if (d && d.set) d.set.call(el, v); else el.value = v;
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    } catch (e) { el.value = v; }
  }
  var autoTries = 0;
  function autofill(user, pass) {
    try {
      var pwds = document.querySelectorAll('input[type=password]');
      if (!pwds.length) {
        if (++autoTries < 5) setTimeout(function () { autofill(user, pass); }, 700);
        return;
      }
      for (var i = 0; i < pwds.length; i++) {
        var pwd = pwds[i];
        setVal(pwd, pass);
        var scope = pwd.closest ? (pwd.closest('form') || document) : document;
        var users = scope.querySelectorAll('input:not([type=password])');
        var target = null, best = 0;
        for (var j = 0; j < users.length; j++) {
          var u = users[j];
          var t = (u.type || 'text').toLowerCase();
          if (t !== 'text' && t !== 'email' && t !== 'tel') continue;
          var sc = fieldScore(u);
          if (sc > best) { target = u; best = sc; }
        }
        if (target && user) setVal(target, user);
      }
      toast('ورود خودکار انجام شد — برای ورود دکمه را بزن', true);
    } catch (err) {}
  }

  // ---- toast ----
  function toast(msg, ok) {
    try {
      var doc = document;
      var old = doc.getElementById('jb-toast-root');
      if (old) old.parentNode.removeChild(old);
      var t = doc.createElement('div');
      t.className = 'jb-toast' + (ok ? ' ok' : '');
      t.id = 'jb-toast-root';
      t.textContent = msg;
      (doc.body || doc.documentElement).appendChild(t);
      setTimeout(function () { if (t.parentNode) t.parentNode.removeChild(t); }, 3000);
    } catch (err) {}
  }

  // ---- per-document binding ----
  function bind(doc) {
    doc.addEventListener('click', function (e) {
      var el = e.target.closest ? e.target.closest('[data-cmd]') : null;
      if (!el) return;
      var cmd = el.getAttribute('data-cmd') || '';
      if (cmd === '__pillToggle') { var r = el.parentNode; if (r) r.classList.toggle('open'); return; }
      if (cmd === '__close') { var ov = el.closest ? el.closest('.jb-ovl, .jb-save') : null; if (ov && ov.parentNode) ov.parentNode.removeChild(ov); return; }
      if (cmd === '__addrGo') { var inp = document.getElementById('jb-addr-in'); var v = inp ? inp.value : ''; if (v && v.trim()) send({ cmd: 'addr', v: v }); var o2 = el.closest('.jb-ovl'); if (o2 && o2.parentNode) o2.parentNode.removeChild(o2); return; }
      if (cmd === '__showpass') { var p = el.parentNode ? el.parentNode.querySelector('input.jb-pass') : null; if (p) p.type = (p.type === 'password') ? 'text' : 'password'; return; }
      if (cmd === '__copypass') { var p2 = el.parentNode ? el.parentNode.querySelector('input.jb-pass') : null; if (p2) { p2.type = 'text'; p2.select(); try { document.execCommand('copy'); toast('کپی شد', true); } catch (err) {} } return; }
      if (cmd === 'delete') {
        if (!el.getAttribute('data-armed')) {
          el.setAttribute('data-armed', '1');
          var prev = el.textContent;
          el.textContent = 'مطمئنی؟ دوباره بزن';
          setTimeout(function () { el.removeAttribute('data-armed'); el.textContent = prev; }, 2500);
          return;
        }
      }
      var d = {};
      for (var i = 0; i < el.attributes.length; i++) {
        var a = el.attributes[i];
        if (a.name.indexOf('data-') === 0 && a.name !== 'data-cmd' && a.name !== 'data-armed') d[a.name.slice(5)] = a.value;
      }
      d.cmd = cmd;
      send(d);
    });
    doc.addEventListener('submit', captureSubmit, true);
    doc.addEventListener('keydown', function (e) {
      if (e.key === 'Enter' && e.target && e.target.id === 'jb-q') {
        var q = e.target.value || '';
        var sel = doc.querySelector('#jb-engines .jb-eng.sel');
        send({ cmd: 'search', q: q, engine: sel ? sel.getAttribute('data-engine') : 'google' });
      }
    });
    var f = doc.getElementById('jb-filter');
    if (f) {
      f.addEventListener('input', function () {
        var v = f.value.toLowerCase();
        var rows = doc.querySelectorAll('[data-search]');
        for (var i = 0; i < rows.length; i++) {
          var s = (rows[i].getAttribute('data-search') || '').toLowerCase();
          rows[i].style.display = (s.indexOf(v) !== -1) ? '' : 'none';
        }
      });
    }
  }

  // ---- page renderer (CSP-safe: CSSStyleSheet + data-cmd wiring) ----
  function renderPage(html, css, title) {
    document.open();
    document.write(html);
    document.close();
    try { if (title) document.title = title; } catch (e) {}
    applyUiCss(document);
    if (css) {
      try {
        var s = new CSSStyleSheet();
        s.replaceSync(css);
        document.adoptedStyleSheets = [uiSheet].filter(Boolean).concat([s]);
      } catch (e) {}
    }
    bind(document);
    initPill();
  }

  // ---- keyboard shortcuts (window level, once) ----
  window.addEventListener('keydown', function (e) {
    try {
      var t = e.target;
      var editable = t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable);
      if (e.key === 'Backspace' && !editable) { send({ cmd: 'back' }); e.preventDefault(); }
      else if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
        send({ cmd: e.key === 'ArrowLeft' ? 'back' : 'forward' }); e.preventDefault();
      }
      else if ((e.ctrlKey && (e.key === 'l' || e.key === 'k')) || e.key === 'F6') { send({ cmd: 'home' }); e.preventDefault(); }
      else if (e.ctrlKey && e.key === 't') { send({ cmd: 'newwindow' }); e.preventDefault(); }
      else if (e.key === 'F5' || (e.ctrlKey && e.key === 'r')) { send({ cmd: 'reload' }); e.preventDefault(); }
      else if (e.ctrlKey && e.key === 'j') { send({ cmd: 'panel' }); e.preventDefault(); }
    } catch (err) {}
  }, true);

  window.addEventListener('load', function () { send({ cmd: 'pageready', url: location.href }); });
  window.addEventListener('pageshow', function () { send({ cmd: 'pageready', url: location.href }); });

  window.JarBrowser = {
    send: send,
    setIdentity: function (o) { for (var k in o) ID[k] = o[k]; if (document.body) initPill(); },
    initPill: initPill,
    bind: bind,
    renderPage: renderPage,
    toast: toast,
    autofill: autofill,
    savePrompt: savePrompt,
    addressBar: addressBar,
    ID: ID
  };

  // draw the pill as soon as the document has a body
  function bootPill() {
    try { if (document.body) initPill(); } catch (e) {}
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bootPill);
    window.addEventListener('load', bootPill);
  } else {
    bootPill();
  }
})();
"##;
