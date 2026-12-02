//! All HTML/CSS/JS for JarBrowser 2.0, in English.
//!
//! Layout of a browser window (one tao window, two stacked webviews):
//! ```text
//! ┌──────────────────────────────────────────────┐ ─┐
//! │ tab strip            [+]           (chrome)   │  │ CHROME_H
//! │ ◀ ▶ ⟳  │ https://…            │ ⌕ ★ ⚙ jar   │  │ (webview)
//! ├──────────────────────────────────────────────┤ ─┘
//! │ content webview (the active tab's page)      │
//! │   USER_JS injected into every page:         │
//! │   - password capture + Chrome-style save     │
//! │   - paste-detection, masked dots while       │
//! │     typing, autofill on load                 │
//! └──────────────────────────────────────────────┘
//! ```
//!
//! The chrome webview renders `chrome_page_full`; tabs render either real
//! websites or one of our internal pages (start / vault / settings / site
//! data / manager panel) via load_html.

use crate::profile::{InstanceInfo, Profile, ENGINES, PALETTE};
use crate::selfrep;

/// Embedded Inter (latin, variable 400–700). One @font-face, weights via
/// font-variation / font-weight; falls back to the Segoe stack.
const FONT_B64: &str = include_str!("../assets/fonts/inter_latin.woff2.b64");

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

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

/// Shared base CSS: font, tokens, buttons, cards. Direction LTR, English.
pub fn base_css(accent: &str) -> String {
    format!(
        r##"@font-face {{
  font-family: 'InterVar';
  src: url(data:font/woff2;base64,{font}) format('woff2');
  font-weight: 100 900;
}}
:root {{
  --jb: {accent};
  --ink: #1b2432; --muted: #68758c; --line: #e4e8f2; --bg: #f5f7fb;
  --card: #ffffff; --hover: #eef1f8;
  --radius: 12px;
  font-size: 15px;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; padding: 0; }}
body {{
  font-family: 'InterVar', 'Segoe UI Variable', 'Segoe UI', system-ui, sans-serif;
  color: var(--ink);
  background: var(--bg);
  -webkit-font-smoothing: antialiased;
}}
code {{ font-family: 'Cascadia Code', Consolas, monospace; background: #eef1f6; padding: 1px 6px; border-radius: 5px; font-size: .86em; direction: ltr; }}
h1,h2,h3 {{ font-weight: 650; letter-spacing: -.01em; }}
button, .btn {{
  font: inherit; cursor: pointer; border: 1px solid var(--line);
  background: #fff; color: var(--ink); border-radius: 9px;
  padding: 8px 14px; transition: background .12s, border-color .12s;
}}
button:hover, .btn:hover {{ background: var(--hover); }}
.btn.primary {{ background: var(--jb); border-color: var(--jb); color: #fff; font-weight: 600; }}
.btn.primary:hover {{ filter: brightness(1.06); }}
.btn.danger {{ color: #b02a2a; }}
.btn.danger:hover {{ background: #fdeeee; border-color: #f3c6c6; }}
.card {{ background: var(--card); border: 1px solid var(--line); border-radius: var(--radius); padding: 18px; box-shadow: 0 1px 3px rgba(16,24,40,.04); }}
.hint {{ color: var(--muted); font-size: .82rem; margin: 8px 0 0; line-height: 1.6; }}
"##,
        font = FONT_B64,
        accent = accent
    )
}

// ================================================================ CHROME

/// The chrome webview page: tab strip + toolbar with address bar. `tabs` is
/// the initial tab list (usually empty at creation; synced right after).
pub fn chrome_page_full(p: &Profile, tabs: &[serde_json::Value]) -> String {
    let color = PALETTE[p.color % 16];
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>chrome</title>
<style>{base}
#jbc {{ position: fixed; inset: 0; display: flex; flex-direction: column; background: #dee3ec; }}
#jbc-tabs {{ display: flex; align-items: flex-end; gap: 4px; padding: 6px 8px 0; overflow: hidden; }}
.jbc-tab {{ display: flex; align-items: center; gap: 7px; height: 34px; min-width: 0; flex: 0 1 190px; padding: 0 10px; border-radius: 8px 8px 0 0; background: #cfd4de; color: #3d4759; font-size: 12.5px; cursor: default; user-select: none; }}
.jbc-tab:hover {{ background: #d9dee7; }}
.jbc-tab.active {{ background: #fff; color: var(--ink); }}
.jbc-tab .t {{ flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
.jbc-tab .x {{ width: 17px; height: 17px; line-height: 15px; text-align: center; border-radius: 5px; font-size: 13px; color: #66717f; flex-shrink: 0; }}
.jbc-tab .x:hover {{ background: #b9c0cc; color: #222; }}
#jbc-new {{ width: 30px; height: 28px; border-radius: 7px; text-align: center; line-height: 26px; color: #45526a; font-size: 17px; flex-shrink: 0; }}
#jbc-new:hover {{ background: #d9dee7; }}
#jbc-bar {{ display: flex; align-items: center; gap: 7px; background: #fff; padding: 8px 10px; box-shadow: 0 1px 2px rgba(20,28,45,.05); }}
.jbc-nav {{ width: 34px; height: 34px; border-radius: 50%; border: none; background: transparent; display: flex; align-items: center; justify-content: center; color: #3d475a; font-size: 17px; }}
.jbc-nav:hover {{ background: var(--hover); }}
.jbc-nav:disabled {{ opacity: .35; cursor: default; }}
#jbc-omni {{ flex: 1; display: flex; align-items: center; gap: 8px; background: #f0f2f7; border-radius: 999px; padding: 0 6px 0 14px; height: 38px; border: 1.5px solid transparent; transition: background .15s, border-color .15s; }}
#jbc-omni:focus-within {{ background: #fff; border-color: var(--jb); }}
#jbc-omni svg {{ flex-shrink: 0; color: #7b8494; }}
#jbc-url {{ flex: 1; min-width: 0; border: none; outline: none; background: transparent; font: inherit; font-size: 14px; color: var(--ink); }}
#jbc-url::placeholder {{ color: #9aa3b2; }}
.jbc-act {{ width: 34px; height: 34px; border-radius: 50%; border: none; background: transparent; display: flex; align-items: center; justify-content: center; color: #3d475a; }}
.jbc-act:hover {{ background: var(--hover); }}
#jbc-jar {{ display: flex; align-items: center; gap: 7px; padding: 4px 10px 4px 4px; border-radius: 999px; background: color-mix(in srgb, {color} 16%, #fff); font-size: 12.5px; font-weight: 600; color: color-mix(in srgb, {color} 72%, #232b39); }}
#jbc-jar:hover {{ filter: brightness(.98); }}
#jbc-tabs .jbc-tab .x {{ display: none; }}
#jbc-tabs .jbc-tab:hover .x, #jbc-tabs .jbc-tab.active .x {{ display: block; }}
</style></head><body>
<div id="jbc">
  <div id="jbc-tabs"></div>
  <div id="jbc-bar">
    <button class="jbc-nav" id="jbc-back" title="Back (Alt+←)">◀</button>
    <button class="jbc-nav" id="jbc-fwd" title="Forward (Alt+→)">▶</button>
    <button class="jbc-nav" id="jbc-reload" title="Reload (Ctrl+R)">⟳</button>
    <div id="jbc-omni">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
      <input id="jbc-url" placeholder="Search or enter address" spellcheck="false" autocomplete="off" />
    </div>
    <button class="jbc-act" id="jbc-vault" title="Passwords (Ctrl+J)">🔑</button>
    <button class="jbc-act" id="jbc-settings" title="Settings">⚙</button>
    <button class="jbc-act" id="jbc-panel" title="Control panel">◫</button>
    <div id="jbc-jar" title="Home">{jar} <span>{name}</span></div>
  </div>
</div>
<script>
var ID = {ident};
var TABS = {tabs};
var ACTIVE = 0;
function send(o) {{ try {{ window.ipc.postMessage(JSON.stringify(o)); }} catch (e) {{}} }}
function el(id) {{ return document.getElementById(id); }}
function esc(s) {{ return String(s == null ? '' : s).replace(/[&<>"]/g, function (c) {{ return {{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}}[c]; }}); }}
function iconLetter(u) {{
  try {{ var h = new URL(u).hostname.replace('www.',''); return (h[0] || '?').toUpperCase(); }}
  catch (e) {{ return '+'; }}
}}
function render() {{
  var box = el('jbc-tabs');
  box.innerHTML = '';
  for (var i = 0; i < TABS.length; i++) {{
    var t = TABS[i];
    var d = document.createElement('div');
    d.className = 'jbc-tab' + (i === ACTIVE ? ' active' : '');
    d.innerHTML = '<span class="t">' + esc(t.title || 'New Tab') + '</span>' +
      '<span class="x" data-x="' + i + '">×</span>';
    d.setAttribute('data-i', i);
    box.appendChild(d);
  }}
  var newtab = document.createElement('div');
  newtab.id = 'jbc-new';
  newtab.textContent = '+';
  newtab.title = 'New tab (Ctrl+T)';
  box.appendChild(newtab);
  var active = TABS[ACTIVE];
  if (active && document.activeElement !== el('jbc-url')) {{
    el('jbc-url').value = active.url || '';
  }}
}}
function setTabs(tabs, active) {{ TABS = tabs || []; ACTIVE = active || 0; render(); }}
function focusOmni() {{ var u = el('jbc-url'); u.focus(); u.select(); }}
window.JarChrome = {{ setTabs: setTabs, focusOmni: focusOmni, send: send }};

document.addEventListener('click', function (e) {{
  var x = e.target.closest ? e.target.closest('[data-x]') : null;
  if (x) {{ send({{ cmd: 'closetab', idx: +x.getAttribute('data-x') }}); return; }}
  var tab = e.target.closest ? e.target.closest('.jbc-tab') : null;
  if (tab) {{ send({{ cmd: 'switchtab', idx: +tab.getAttribute('data-i') }}); return; }}
  var id = e.target.id;
  if (id === 'jbc-new') {{ send({{ cmd: 'newtab' }}); return; }}
  if (id === 'jbc-back') {{ send({{ cmd: 'back' }}); return; }}
  if (id === 'jbc-fwd') {{ send({{ cmd: 'forward' }}); return; }}
  if (id === 'jbc-reload') {{ send({{ cmd: 'reload' }}); return; }}
  if (id === 'jbc-vault') {{ send({{ cmd: 'vault' }}); return; }}
  if (id === 'jbc-settings') {{ send({{ cmd: 'settings' }}); return; }}
  if (id === 'jbc-panel') {{ send({{ cmd: 'panel' }}); return; }}
  if (id === 'jbc-jar' || e.target.closest('#jbc-jar')) {{ send({{ cmd: 'home' }}); return; }}
}});

function go() {{
  var v = el('jbc-url').value;
  if (v && v.trim()) send({{ cmd: 'navigate', v: v }});
  el('jbc-url').blur();
}}
el('jbc-url').addEventListener('keydown', function (e) {{
  if (e.key === 'Enter') go();
  if (e.key === 'Escape') {{ el('jbc-url').blur(); }}
}});
window.addEventListener('keydown', function (e) {{
  if (e.key === 'l' && (e.ctrlKey || e.metaKey)) {{ e.preventDefault(); focusOmni(); }}
  if (e.key === 't' && (e.ctrlKey || e.metaKey)) {{ e.preventDefault(); send({{ cmd: 'newtab' }}); }}
  if (e.key === 'w' && (e.ctrlKey || e.metaKey)) {{ e.preventDefault(); send({{ cmd: 'closetab', idx: ACTIVE }}); }}
  if (e.key === 'j' && (e.ctrlKey || e.metaKey)) {{ e.preventDefault(); send({{ cmd: 'vault' }}); }}
  if (e.key === 'r' && (e.ctrlKey || e.metaKey)) {{ e.preventDefault(); send({{ cmd: 'reload' }}); }}
  if (e.key === 'ArrowLeft' && e.altKey) {{ e.preventDefault(); send({{ cmd: 'back' }}); }}
  if (e.key === 'ArrowRight' && e.altKey) {{ e.preventDefault(); send({{ cmd: 'forward' }}); }}
}});
render();
</script>
</body></html>"##,
        base = base_css(color),
        color = color,
        jar = jar_svg(color, 26),
        name = esc(&p.name),
        ident = p.identity_json(),
        tabs = serde_json::to_string(tabs).unwrap_or_else(|_| "[]".into()),
    )
}

// ================================================================ START

/// Full document for a fresh tab (identity pre-bound).
pub fn start_page_full(p: &Profile) -> String {
    let body = start_page_html(p);
    // start_page_html is already a full document; just return it (it binds
    // identity via its own script block)
    body
}

pub fn start_page_html(p: &Profile) -> String {
    let color = PALETTE[p.color % 16];
    let engine = p.engine();
    let mut chips = String::new();
    for (k, label, _url) in ENGINES.iter() {
        let sel = if *k == engine { " sel" } else { "" };
        chips.push_str(&format!(
            r#"<span class="eng{sel}" data-cmd="engine" data-engine="{k}">{label}</span>"#
        ));
    }
    let vault_n = p.vault().len();
    let sites_n = p.sites().len();
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>{name} — JarBrowser</title>
<style>{base}
.start {{ min-height: 100vh; display: flex; align-items: center; justify-content: center;
  background: radial-gradient(1200px 500px at 50% -10%, color-mix(in srgb, {color} 14%, transparent), transparent), #f7f9fd; }}
.inner {{ text-align: center; padding: 44px 22px; width: 640px; max-width: 94vw; }}
.logo svg {{ filter: drop-shadow(0 10px 22px color-mix(in srgb, {color} 45%, transparent)); }}
h1 {{ margin: 14px 0 4px; font-size: 30px; }}
.sub {{ color: var(--muted); font-size: .9rem; margin: 0 0 26px; }}
.search {{ position: relative; }}
#q {{ width: 100%; font: inherit; font-size: 17px; padding: 15px 52px 15px 20px; border: 2px solid #dbe0ea; border-radius: 16px; outline: none; background: #fff; transition: border-color .15s, box-shadow .15s; }}
#q:focus {{ border-color: {color}; box-shadow: 0 0 0 4px color-mix(in srgb, {color} 18%, transparent); }}
.search svg {{ position: absolute; right: 18px; top: 50%; transform: translateY(-50%); color: #9aa3b2; }}
.engines {{ display: flex; gap: 6px; justify-content: center; margin-top: 14px; flex-wrap: wrap; }}
.eng {{ padding: 6px 15px; border-radius: 999px; background: #eef1f7; color: #47536b; font-size: 12.5px; font-weight: 500; cursor: pointer; }}
.eng:hover {{ background: #e3e8f3; }}
.eng.sel {{ background: {color}; color: #fff; font-weight: 650; }}
.quick {{ display: flex; gap: 10px; justify-content: center; margin-top: 26px; flex-wrap: wrap; }}
.quick .btn {{ border-radius: 11px; }}
.stats {{ display: flex; gap: 22px; justify-content: center; margin-top: 30px; color: var(--muted); font-size: .82rem; }}
.stats b {{ color: var(--ink); }}
.foot {{ margin-top: 28px; color: #8b94a5; font-size: .78rem; }}
.foot code {{ font-size: .78em; }}
</style></head><body>
<div class="start"><div class="inner">
  <div class="logo">{jar}</div>
  <h1>{name}</h1>
  <p class="sub">Your isolated jar — cookies, sessions &amp; passwords stay in here.</p>
  <div class="search">
    <input id="q" type="text" placeholder="Search the web or type a URL" autocomplete="off" spellcheck="false" />
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
  </div>
  <div class="engines">{chips}</div>
  <div class="quick">
    <button class="btn" data-cmd="vault">🔑 Passwords ({vault_n})</button>
    <button class="btn" data-cmd="settings">⚙ Settings</button>
    <button class="btn" data-cmd="sitedata">🍪 Site data ({sites_n})</button>
    <button class="btn" data-cmd="panel">◫ All browsers</button>
  </div>
  <div class="stats"><span><b>{vault_n}</b> saved logins</span><span><b>{sites_n}</b> sites visited</span></div>
  <p class="foot">Data folder: <code>{data}</code></p>
</div></div>
<script>
try {{ JarBrowser.setIdentity({ident}); }} catch (e) {{}}
try {{ JarBrowser.bind(document); }} catch (e) {{}}
document.getElementById('q').addEventListener('keydown', function (e) {{
  if (e.key === 'Enter') {{
    var v = this.value;
    if (v && v.trim()) JarBrowser.send({{ cmd: 'navigate', v: v }});
  }}
}});
document.getElementById('q').focus();
</script>
</body></html>"##,
        base = base_css(color),
        color = color,
        jar = jar_svg(color, 92),
        name = esc(&p.name),
        chips = chips,
        vault_n = vault_n,
        sites_n = sites_n,
        data = esc(p.data_dir.to_string_lossy().as_ref()),
        ident = p.identity_json(),
    )
}

// ================================================================ VAULT

pub fn vault_page_html(p: &Profile) -> String {
    let color = PALETTE[p.color % 16];
    let vault = p.vault();
    let mut rows = String::new();
    if vault.is_empty() {
        rows.push_str(
            r#"<div class="empty">No passwords saved yet.<br>Log in to a site and JarBrowser will offer to save it — just like Chrome.</div>"#,
        );
    }
    for (i, e) in vault.iter().enumerate() {
        rows.push_str(&format!(
            r#"<div class="vrow" data-search="{host} {user} {title}">
  <div class="vrow-letter">{letter}</div>
  <div class="vrow-info">
    <div class="vrow-host">{host}</div>
    <div class="vrow-sub">{user_or} · saved {when}</div>
  </div>
  <div class="vrow-pass"><span class="dots">••••••••</span><span class="plain" style="display:none"></span></div>
  <div class="vrow-actions">
    <button class="btn" data-cmd="pwdreveal" data-idx="{i}">Show</button>
    <button class="btn" data-cmd="pwdcopy" data-idx="{i}">Copy</button>
    <button class="btn danger" data-cmd="pwddel" data-idx="{i}">Delete</button>
  </div>
</div>"#,
            host = esc(&e.host),
            user = esc(&e.user),
            title = esc(&e.title),
            letter = esc(&e.host.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())),
            user_or = if e.user.is_empty() { esc("(no username)") } else { esc(&e.user) },
            when = human_time(e.created),
            i = i,
        ));
    }
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Passwords</title>
<style>{base}
.wrap {{ max-width: 860px; margin: 0 auto; padding: 26px 18px; }}
.head {{ display: flex; align-items: center; justify-content: space-between; margin-bottom: 18px; }}
.head h1 {{ margin: 0; font-size: 22px; display: flex; align-items: center; gap: 12px; }}
#filter {{ width: 100%; font: inherit; font-size: 14px; padding: 11px 16px; border: 1.5px solid #d7dce8; border-radius: 11px; outline: none; margin-bottom: 14px; }}
#filter:focus {{ border-color: {color}; }}
.vrow {{ display: flex; align-items: center; gap: 14px; padding: 13px 14px; border: 1px solid var(--line); border-radius: 12px; margin-bottom: 9px; background: #fbfcff; }}
.vrow:hover {{ border-color: #d4dbe9; }}
.vrow-letter {{ width: 40px; height: 40px; border-radius: 50%; background: color-mix(in srgb, {color} 15%, #fff); color: color-mix(in srgb, {color} 70%, #1b2432); font-weight: 700; display: flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.vrow-info {{ flex: 1; min-width: 0; }}
.vrow-host {{ font-weight: 650; font-size: .95rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
.vrow-sub {{ color: var(--muted); font-size: .8rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
.vrow-pass {{ width: 150px; font-family: 'Cascadia Code', Consolas, monospace; font-size: .85rem; color: #3d475a; }}
.vrow-actions {{ display: flex; gap: 6px; flex-shrink: 0; }}
.vrow-actions .btn {{ padding: 6px 12px; font-size: .82rem; }}
.empty {{ color: var(--muted); text-align: center; padding: 42px 10px; line-height: 2; }}
.note {{ margin-top: 16px; }}
</style></head><body>
<div class="wrap">
  <div class="head">
    <h1>🔑 Passwords <span class="hint" style="font-weight:400">{n} saved</span></h1>
    <button class="btn" data-cmd="home">← Back</button>
  </div>
  <div class="card">
    <input id="filter" placeholder="Search passwords…" />
    {rows}
    <p class="hint note">🔐 Saved with Windows DPAPI encryption (per-user).
    On login pages, your username and password are filled automatically.</p>
  </div>
</div>
<script>
try {{ JarBrowser.setIdentity({ident}); }} catch (e) {{}}
try {{ JarBrowser.bind(document); }} catch (e) {{}}
document.getElementById('filter').addEventListener('input', function () {{
  var v = this.value.toLowerCase();
  var rows = document.querySelectorAll('[data-search]');
  for (var i = 0; i < rows.length; i++) {{
    var s = (rows[i].getAttribute('data-search') || '').toLowerCase();
    rows[i].style.display = (s.indexOf(v) !== -1) ? '' : 'none';
  }}
}});
</script>
</body></html>"##,
        base = base_css(color),
        color = color,
        rows = rows,
        n = vault.len(),
        ident = p.identity_json(),
    )
}

fn human_time(ts: u64) -> String {
    if ts == 0 {
        return "unknown date".into();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = now.saturating_sub(ts) / 86400;
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        d if d < 30 => format!("{} days ago", d),
        _ => "earlier".into(),
    }
}

// ================================================================ SETTINGS

pub fn settings_page_html(p: &Profile) -> String {
    let color = PALETTE[p.color % 16];
    let engine = p.engine();
    let mut chips = String::new();
    for (k, label, _u) in ENGINES.iter() {
        let sel = if *k == engine { " sel" } else { "" };
        chips.push_str(&format!(
            r#"<button class="eng{sel}" data-cmd="engine" data-engine="{k}">{label}</button>"#
        ));
    }
    let never: Vec<String> = p.never_save();
    let never_html = if never.is_empty() {
        r#"<span class="hint">No sites on the never-save list.</span>"#.to_string()
    } else {
        let items: Vec<String> = never
            .iter()
            .map(|h| format!(r#"<span class="pill">{}</span>"#, esc(h)))
            .collect();
        format!(
            r#"{} <button class="btn danger" data-cmd="delneversave" style="margin-left:8px">Clear list</button>"#,
            items.join(" ")
        )
    };
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Settings</title>
<style>{base}
.wrap {{ max-width: 780px; margin: 0 auto; padding: 26px 18px; }}
.head {{ display: flex; align-items: center; justify-content: space-between; margin-bottom: 18px; }}
.head h1 {{ margin: 0; font-size: 22px; }}
.card + .card {{ margin-top: 14px; }}
.card h3 {{ margin: 0 0 4px; font-size: 15.5px; }}
.engines {{ display: flex; gap: 7px; flex-wrap: wrap; margin-top: 10px; }}
.eng {{ padding: 7px 15px; border-radius: 999px; background: #eef1f7; border: 1px solid transparent; }}
.eng.sel {{ background: {color}; color: #fff; font-weight: 650; }}
.row {{ display: flex; align-items: center; justify-content: space-between; gap: 14px; padding: 12px 0; border-top: 1px solid var(--line); }}
.row:first-of-type {{ border-top: none; }}
.row .lbl {{ font-size: .93rem; }}
.pill {{ display: inline-block; padding: 3px 10px; border-radius: 999px; background: #eef1f7; color: #47536b; font-size: .8rem; margin: 2px; }}
.danger-zone button {{ margin-right: 8px; }}
</style></head><body>
<div class="wrap">
  <div class="head"><h1>⚙ Settings</h1><button class="btn" data-cmd="home">← Back</button></div>

  <div class="card">
    <h3>Search engine</h3>
    <p class="hint">Used for searches from the address bar and the start page.</p>
    <div class="engines">{chips}</div>
  </div>

  <div class="card">
    <h3>Privacy &amp; data</h3>
    <div class="row">
      <span class="lbl">Clear <b>all</b> cookies &amp; site data for <b>{name}</b><br>
      <span class="hint">Signs you out of every site in this browser.</span></span>
      <button class="btn danger" data-cmd="clearcookies">Clear all</button>
    </div>
    <div class="row">
      <span class="lbl">See per-site cookies &amp; sessions</span>
      <button class="btn" data-cmd="sitedata">Open Site Data</button>
    </div>
  </div>

  <div class="card">
    <h3>Password saving</h3>
    <p class="hint">Sites you told JarBrowser to <b>never</b> save passwords for:</p>
    <p>{never}</p>
  </div>

  <div class="card">
    <h3>Storage</h3>
    <p class="hint">Everything for this browser is stored in:</p>
    <p><code>{data}</code></p>
    <p class="hint">The exe can be moved anywhere — it always reads its data from here.</p>
    <button class="btn" data-cmd="opendata">Open folder</button>
  </div>
</div>
<script>
try {{ JarBrowser.setIdentity({ident}); }} catch (e) {{}}
try {{ JarBrowser.bind(document); }} catch (e) {{}}
</script>
</body></html>"##,
        base = base_css(color),
        color = color,
        chips = chips,
        never = never_html,
        name = esc(&p.name),
        data = esc(p.data_dir.to_string_lossy().as_ref()),
        ident = p.identity_json(),
    )
}

// ================================================================ SITE DATA

/// Per-site cookies + sessions + storage info, from the live WebView2
/// profile. `cookies` = (host, name, is_session) rows gathered by main.rs.
pub fn sitedata_page_html(p: &Profile, cookies: &[(String, String, bool)]) -> String {
    let color = PALETTE[p.color % 16];
    let sites = p.sites();

    // group cookies by host
    let mut by_host: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut session_count = 0usize;
    for (h, _n, is_session) in cookies {
        *by_host.entry(h.clone()).or_insert(0) += 1;
        if *is_session {
            session_count += 1;
        }
    }

    let mut rows = String::new();
    if sites.is_empty() && by_host.is_empty() {
        rows.push_str(r#"<div class="empty">No site data yet — browse a little first.</div>"#);
    }
    for s in sites.iter() {
        let ck = by_host.get(&s.host).copied().unwrap_or(0);
        rows.push_str(&format!(
            r#"<div class="srow" data-search="{h}">
  <div class="srow-letter">{letter}</div>
  <div class="srow-info">
    <div class="srow-host">{h}</div>
    <div class="srow-sub">{visits} · last visit {when} · {cookies_txt}</div>
  </div>
  <div class="srow-actions">
    <button class="btn" data-cmd="clearsite" data-host="{h}">Clear cookies</button>
  </div>
</div>"#,
            h = esc(&s.host),
            letter = esc(
                &s.host
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".into())
            ),
            visits = if s.visits == 1 { "1 visit".to_string() } else { format!("{} visits", s.visits) },
            when = human_time(s.last),
            cookies_txt = if ck == 0 { "no cookies".to_string() } else { format!("{} cookies", ck) },
        ));
    }
    let total_cookies = cookies.len();
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Site Data</title>
<style>{base}
.wrap {{ max-width: 860px; margin: 0 auto; padding: 26px 18px; }}
.head {{ display: flex; align-items: center; justify-content: space-between; margin-bottom: 18px; }}
.head h1 {{ margin: 0; font-size: 22px; }}
.summary {{ display: flex; gap: 18px; margin: 0 0 16px; color: var(--muted); font-size: .85rem; }}
.summary b {{ color: var(--ink); }}
.srow {{ display: flex; align-items: center; gap: 14px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 12px; margin-bottom: 9px; background: #fbfcff; }}
.srow-letter {{ width: 40px; height: 40px; border-radius: 50%; background: color-mix(in srgb, {color} 15%, #fff); color: color-mix(in srgb, {color} 70%, #1b2432); font-weight: 700; display: flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.srow-info {{ flex: 1; min-width: 0; }}
.srow-host {{ font-weight: 650; font-size: .95rem; }}
.srow-sub {{ color: var(--muted); font-size: .8rem; }}
.srow-actions {{ flex-shrink: 0; }}
.srow-actions .btn {{ padding: 6px 12px; font-size: .82rem; }}
.empty {{ color: var(--muted); text-align: center; padding: 42px 10px; line-height: 2; }}
</style></head><body>
<div class="wrap">
  <div class="head"><h1>🍪 Site Data</h1><button class="btn" data-cmd="home">← Back</button></div>
  <div class="card">
    <div class="summary">
      <span><b>{sites_n}</b> sites</span>
      <span><b>{total}</b> cookies</span>
      <span><b>{sess}</b> session cookies</span>
    </div>
    {rows}
    <p class="hint">Session cookies (login sessions) are shown per site. "Clear cookies" removes that site's cookies and logs you out of it — other sites are untouched.</p>
  </div>
</div>
<script>
try {{ JarBrowser.setIdentity({ident}); }} catch (e) {{}}
try {{ JarBrowser.bind(document); }} catch (e) {{}}
</script>
</body></html>"##,
        base = base_css(color),
        color = color,
        sites_n = sites.len(),
        total = total_cookies,
        sess = session_count,
        rows = rows,
        ident = p.identity_json(),
    )
}

// ================================================================ MANAGER

pub fn manager_body(p: &Profile, instances: &[InstanceInfo]) -> String {
    let color = PALETTE[p.color % 16];
    let mut rows = String::new();
    for inst in instances {
        let c = selfrep::color_hex(inst.color);
        let self_badge = if inst.is_self {
            r#"<span class="badge">this exe</span>"#
        } else {
            ""
        };
        let actions = if inst.is_self {
            r#"<button class="btn" data-cmd="launch" data-name="{n}">Open</button>"#.to_string()
        } else {
            format!(
                r#"<button class="btn primary" data-cmd="launch" data-name="{n}">Launch</button>
                 <button class="btn" data-cmd="openfolder" data-name="{n}">Data folder</button>
                 <button class="btn danger" data-cmd="delete" data-name="{n}">Delete</button>"#,
                n = esc(&inst.name)
            )
        };
        rows.push_str(&format!(
            r#"<div class="mrow" data-search="{n}">
  <span class="dot" style="background:{c}"></span>
  <div class="mrow-logo">{logo}</div>
  <div class="mrow-info">
    <div class="mrow-name">{n} {self_badge}</div>
    <div class="mrow-path">{exe}</div>
  </div>
  <div class="mrow-actions">{actions}</div>
</div>"#,
            n = esc(&inst.name),
            c = c,
            logo = jar_svg(c, 36),
            self_badge = self_badge,
            exe = esc(inst.exe_path.to_string_lossy().as_ref()),
            actions = actions.replace("{n}", &esc(&inst.name)),
        ));
    }
    let warn = if p.base_fallback {
        r#"<p class="warn">Drive C was not writable; data is stored in the fallback folder instead.</p>"#
    } else {
        ""
    };
    let vault_n = p.vault().len();
    format!(
        r##"<div class="wrap">
  <div class="hero">
    <div class="hero-left">{logo_big} <div><h1>JarBrowser</h1><p class="sub">One exe = one browser. All data lives in <code>C:\JarBrowser</code>.</p></div></div>
    <button class="btn primary big" data-cmd="create">＋ Create new browser</button>
  </div>
  {warn}
  <div class="card">
    <h3>Your browsers ({count})</h3>
    <p class="hint">Each browser is a fully isolated exe with its own cookies, sessions and saved passwords. Launch several side by side to stay logged in to multiple accounts.</p>
    <div class="list">{rows}</div>
  </div>
  <div class="card tips">
    <h3>How it works</h3>
    <p class="hint">• <b>Create new browser</b> writes a new exe next to this one, with a random name and a random jar color.<br>
    • Every browser reads its data from <code>C:\JarBrowser\profiles\&lt;name&gt;</code> — move the exe anywhere, it keeps working.<br>
    • Deleting a browser deletes its exe <b>and</b> its data folder.<br>
    • This exe ({me}) is the control panel; {me_stats}.</p>
  </div>
</div>"##,
        logo_big = jar_svg(color, 56),
        count = instances.len(),
        rows = rows,
        warn = warn,
        me = esc(&p.name),
        me_stats = if vault_n == 0 {
            "it doesn't browse".to_string()
        } else {
            format!("it also holds its own {} saved login(s)", vault_n)
        },
    )
}

pub fn manager_page_html(p: &Profile, instances: &[InstanceInfo]) -> String {
    let color = PALETTE[p.color % 16];
    format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>JarBrowser — Control Panel</title>
<style>{base}
.wrap {{ max-width: 880px; margin: 0 auto; padding: 26px 18px; }}
.hero {{ display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 18px; flex-wrap: wrap; }}
.hero-left {{ display: flex; align-items: center; gap: 16px; }}
.hero h1 {{ margin: 0; font-size: 26px; }}
.hero .sub {{ margin: 4px 0 0; color: var(--muted); font-size: .9rem; }}
.big {{ padding: 12px 22px; font-size: 15px; }}
.card + .card {{ margin-top: 14px; }}
.card h3 {{ margin: 0 0 6px; }}
.mrow {{ display: flex; align-items: center; gap: 12px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 12px; margin-bottom: 9px; background: #fbfcff; }}
.mrow:hover {{ border-color: #d4dbe9; }}
.dot {{ width: 10px; height: 10px; border-radius: 50%; flex-shrink: 0; }}
.mrow-logo {{ flex-shrink: 0; display: flex; }}
.mrow-info {{ flex: 1; min-width: 0; }}
.mrow-name {{ font-weight: 650; font-size: .98rem; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }}
.mrow-path {{ color: #8b94a5; font-size: .74rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
.mrow-actions {{ display: flex; gap: 6px; flex-shrink: 0; flex-wrap: wrap; }}
.mrow-actions .btn {{ padding: 7px 13px; font-size: .84rem; }}
.badge {{ background: color-mix(in srgb, {color} 18%, #fff); color: color-mix(in srgb, {color} 55%, #232b39); font-size: .68rem; font-weight: 650; border-radius: 999px; padding: 2px 9px; letter-spacing: .02em; text-transform: uppercase; }}
.warn {{ color: #a25100; font-size: .84rem; background: #fff3e0; border: 1px solid #ffd9a0; padding: 10px 14px; border-radius: 10px; }}
</style></head><body>
{body}
<script>
try {{ JarBrowser.setIdentity({ident}); }} catch (e) {{}}
try {{ JarBrowser.bind(document); }} catch (e) {{}}
</script>
</body></html>"##,
        base = base_css(color),
        body = manager_body(p, instances),
        color = color,
        ident = p.identity_json(),
    )
}

/// Full document for the manager exe's window.
pub fn manager_page_full(p: &Profile) -> String {
    let instances = selfrep::list_instances(p);
    manager_page_html(p, &instances)
}

// ================================================================ USER_JS

/// Injected into every tab page: password capture (Chrome-style save bar),
/// paste detection, masked dots while typing, autofill, page toasts.
/// All UI text in English. CSP-safe: only uses inline styles + ipc.
pub const USER_JS: &str = r##"
(function () {
  'use strict';
  if (window.__jarBrowserInstalled) return;
  try { if (window.top !== window) return; } catch (e) {}
  window.__jarBrowserInstalled = true;

  var ID = { name: 'JarBrowser', colorIdx: 0, colorHex: '#FFB020', baseDir: '', dataDir: '' };

  function send(obj) { try { window.ipc.postMessage(JSON.stringify(obj)); } catch (e) {} }

  // ---- minimal css (string with our accent injected at runtime) ----
  var UI_CSS = [
    '.jbsave{position:fixed;bottom:22px;left:50%;transform:translateX(-50%);z-index:2147483300;background:#fff;border-radius:13px;box-shadow:0 10px 36px rgba(0,0,0,.28);padding:12px 14px;display:flex;align-items:center;gap:14px;font-family:Segoe UI,system-ui,sans-serif;max-width:92vw;font-size:13px;color:#1b2432;}',
    '.jbsave .t{line-height:1.5;}',
    '.jbsave .t b{color:#0b57d0;}',
    '.jbsave button{border:none;border-radius:8px;padding:8px 15px;font-size:12.5px;cursor:pointer;font-family:inherit;}',
    '.jbsave .ok{background:#14631f;color:#fff;font-weight:600;}',
    '.jbsave .ok:hover{background:#187a27;}',
    '.jbsave .no{background:#eef1f8;color:#555;}',
    '.jbsave .no:hover{background:#e2e7f2;}',
    '.jbtoast{position:fixed;bottom:22px;left:50%;transform:translateX(-50%);z-index:2147483200;background:#1c2430;color:#fff;padding:10px 20px;border-radius:10px;font-size:13px;font-family:Segoe UI,system-ui,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,.3);}',
    '.jbtoast.ok{background:#14532d;}'
  ].join('');

  function ensureCss() {
    try {
      var id = 'jb-user-css';
      if (document.getElementById(id)) return;
      var s = document.createElement('style');
      s.id = id;
      s.textContent = UI_CSS.split('#FFB020').join(ID.colorHex);
      (document.head || document.documentElement).appendChild(s);
    } catch (e) {}
  }

  // ---- password field heuristics ----
  function fieldScore(inp) {
    var s = ((inp.name || '') + ' ' + (inp.id || '') + ' ' + (inp.autocomplete || '') + ' ' + (inp.placeholder || '')).toLowerCase();
    if (/user|email|login|phone|account|username|mail/.test(s)) return 2;
    return 1;
  }

  // track which password fields were PASTED into (user asked for this!)
  var pastedFields = new WeakSet();

  // ---- capture on submit ----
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
      send({ cmd: 'pwdcap', url: location.href, user: best ? best.value : '', pass: pwd.value, title: document.title || '', pasted: pastedFields.has(pwd) });
    } catch (err) {}
  }

  // also capture on Enter in a password field (single-field login forms)
  document.addEventListener('keydown', function (e) {
    try {
      if (e.key !== 'Enter' || !e.target || e.target.type !== 'password') return;
      var pwd = e.target;
      if (!pwd.value) return;
      setTimeout(function () {
        if (!pwd.value) return;
        var scope = pwd.closest ? (pwd.closest('form') || document) : document;
        var others = scope.querySelectorAll('input:not([type=password])');
        var best = null, bestScore = 0;
        for (var i = 0; i < others.length; i++) {
          var o = others[i];
          var t = (o.type || 'text').toLowerCase();
          if (t !== 'text' && t !== 'email' && t !== 'tel') continue;
          if (!o.value) continue;
          var sc = fieldScore(o);
          if (sc > bestScore) { best = o; bestScore = sc; }
        }
        send({ cmd: 'pwdcap', url: location.href, user: best ? best.value : '', pass: pwd.value, title: document.title || '', pasted: pastedFields.has(pwd) });
      }, 250); // give SPA forms a moment
    } catch (err) {}
  }, true);

  // ---- paste detection on password fields: show real dots ----
  document.addEventListener('paste', function (e) {
    try {
      var t = e.target;
      if (!t || t.type !== 'password') return;
      pastedFields.add(t);
      toast('Password pasted — it will be captured when you sign in', true);
    } catch (err) {}
  }, true);

  // ---- save prompt (Chrome-style bar) ----
  function savePrompt(o) {
    try {
      ensureCss();
      var old = document.getElementById('jb-save-root');
      if (old) old.parentNode.removeChild(old);
      var card = document.createElement('div');
      card.className = 'jbsave';
      card.id = 'jb-save-root';
      var icon = document.createElement('div');
      icon.innerHTML = '<svg width="30" height="30" viewBox="0 0 64 64"><rect x="14" y="12" width="36" height="8" rx="2" fill="#8A93A0"/><rect x="16" y="7" width="32" height="6" rx="2" fill="#C6CDD8"/><rect x="17" y="20" width="30" height="6" fill="' + ID.colorHex + '" opacity="0.75"/><rect x="12" y="26" width="40" height="32" rx="5" fill="' + ID.colorHex + '"/><rect x="18" y="34" width="5" height="16" rx="2.5" fill="#fff" opacity="0.45"/><rect x="20" y="38" width="24" height="10" rx="2" fill="#fff" opacity="0.85"/><rect x="26" y="40" width="12" height="6" rx="1.5" fill="' + ID.colorHex + '"/></svg>';
      icon.style.flexShrink = '0';
      var t = document.createElement('div');
      t.className = 't';
      t.innerHTML = (o.update
        ? 'Update saved password for <b>' + escapeHtml(o.user || '—') + '</b> at <b>' + escapeHtml(o.host) + '</b>?'
        : 'Save password for <b>' + escapeHtml(o.user || '—') + '</b> at <b>' + escapeHtml(o.host) + '</b>?');
      var ok = document.createElement('button');
      ok.className = 'ok';
      ok.textContent = 'Save';
      var no = document.createElement('button');
      no.className = 'no';
      no.textContent = 'Never';
      var btns = document.createElement('div');
      btns.style.display = 'flex';
      btns.style.gap = '8px';
      btns.style.flexShrink = '0';
      ok.addEventListener('click', function () {
        send({ cmd: 'pwdsave', url: o.url || location.href, user: o.user || '', pass: o.pass || '', title: o.title || '' });
        card.remove();
      });
      no.addEventListener('click', function () {
        send({ cmd: 'pwdnever', url: o.url || location.href });
        card.remove();
      });
      btns.appendChild(ok); btns.appendChild(no);
      card.appendChild(icon); card.appendChild(t); card.appendChild(btns);
      (document.body || document.documentElement).appendChild(card);
      setTimeout(function () { if (card.parentNode) card.parentNode.removeChild(card); }, 20000);
    } catch (err) {}
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  // ---- typed dots overlay: show how many chars are in the password ----
  // Chrome-style reassurance: as you type (or paste) the password, little dots
  // appear in the save bar area. We keep it subtle: a floating counter next
  // to the field while the field has focus.
  var dotEl = null;
  function dotsTick() {
    try {
      var ae = document.activeElement;
      if (!ae || ae.type !== 'password' || !ae.value) { hideDots(); return; }
      if (!dotEl) {
        ensureCss();
        dotEl = document.createElement('div');
        dotEl.className = 'jbtoast';
        dotEl.style.fontSize = '12px';
        dotEl.style.bottom = 'auto';
        dotEl.style.top = '6px';
        dotEl.style.left = '50%';
        dotEl.style.transform = 'translateX(-50%)';
        dotEl.style.padding = '6px 12px';
        (document.body || document.documentElement).appendChild(dotEl);
      }
      var n = ae.value.length;
      var pasted = pastedFields.has(ae);
      dotEl.textContent = pasted
        ? '●'.repeat(Math.min(n, 20)) + (n > 20 ? ' +' + (n - 20) : '') + '  pasted'
        : '●'.repeat(Math.min(n, 20)) + (n > 20 ? ' +' + (n - 20) : '');
    } catch (e) {}
  }
  function hideDots() { if (dotEl) { dotEl.remove(); dotEl = null; } }
  document.addEventListener('input', function (e) {
    if (e.target && e.target.type === 'password') dotsTick();
  }, true);
  document.addEventListener('blur', function () { hideDots(); }, true);

  // ---- toast ----
  function toast(msg, ok) {
    try {
      ensureCss();
      var old = document.getElementById('jb-toast-root');
      if (old) old.parentNode.removeChild(old);
      var t = document.createElement('div');
      t.className = 'jbtoast' + (ok ? ' ok' : '');
      t.id = 'jb-toast-root';
      t.textContent = msg;
      (document.body || document.documentElement).appendChild(t);
      setTimeout(function () { if (t.parentNode) t.parentNode.removeChild(t); }, 3500);
    } catch (err) {}
  }

  // ---- clipboard helper (used by the vault Copy button) ----
  function copyText(s) {
    try {
      var ta = document.createElement('textarea');
      ta.value = s;
      ta.style.position = 'fixed'; ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
      toast('Copied to clipboard', true);
    } catch (e) {}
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
        if (++autoTries < 6) setTimeout(function () { autofill(user, pass); }, 600);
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
      toast('Login autofilled — press Sign in when ready', true);
      send({ cmd: 'pwdused', url: location.href });
    } catch (err) {}
  }

  // ---- reveal/copy for the vault page (rendered by the same page) ----
  function revealPass(idx, plain) {
    var rows = document.querySelectorAll('.vrow');
    var row = rows[idx];
    if (!row) return;
    var dots = row.querySelector('.dots');
    var plainEl = row.querySelector('.plain');
    if (!dots || !plainEl) return;
    if (plainEl.style.display === 'none') {
      plainEl.textContent = plain;
      plainEl.style.display = '';
      dots.style.display = 'none';
      setTimeout(function () { plainEl.style.display = 'none'; dots.style.display = ''; }, 15000);
    } else {
      plainEl.style.display = 'none';
      dots.style.display = '';
    }
  }

  // ---- generic data-cmd wiring for our internal pages ----
  function bind(doc) {
    doc.addEventListener('click', function (e) {
      var el = e.target.closest ? e.target.closest('[data-cmd]') : null;
      if (!el) return;
      var cmd = el.getAttribute('data-cmd') || '';
      if (cmd === 'delete' && !el.getAttribute('data-armed')) {
        e.preventDefault();
        el.setAttribute('data-armed', '1');
        var prev = el.textContent;
        el.textContent = 'Sure? Click again';
        setTimeout(function () { el.removeAttribute('data-armed'); el.textContent = prev; }, 2500);
        return;
      }
      var d = {};
      for (var i = 0; i < el.attributes.length; i++) {
        var a = el.attributes[i];
        if (a.name.indexOf('data-') === 0 && a.name !== 'data-cmd' && a.name !== 'data-armed') d[a.name.slice(5)] = a.value;
      }
      d.cmd = cmd;
      send(d);
    });
  }

  window.JarBrowser = {
    send: send,
    setIdentity: function (o) { for (var k in o) ID[k] = o[k]; ensureCss(); },
    bind: bind,
    toast: toast,
    copyText: copyText,
    autofill: autofill,
    savePrompt: savePrompt,
    revealPass: revealPass,
    ID: ID
  };
})();
"##;
