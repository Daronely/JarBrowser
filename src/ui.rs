//! All HTML/CSS/JS for JarBrowser 3.0 — English UI, Inter font, polished design.
//!
//! Pages:
//! - `launcher_page`  — the manager: browser list, create/launch/delete.
//! - `chrome_page`    — browser window top strip: tabs + toolbar + omnibox.
//! - `newtab_page`    — start page shown in new tabs.
//! - `vault_page`     — saved passwords (show / copy / delete).
//! - `settings_page`  — engine, clear cookies (all / per-site), never-save.
//! - `sitedata_page`  — per-site cookies, sessions, visit stats.
//! - `USER_JS`        — injected into every page: password capture bubble,
//!   autofill, paste feedback, toasts, IPC wiring.

use crate as jbl;

/// Embedded Inter (latin, variable 400–900).
const FONT_B64: &str = include_str!("../assets/fonts/inter_latin.woff2.b64");

/// The launcher's own logo (the README's `docs/brands/launcher-logo.png`,
/// trimmed + resized by scripts/make_launcher_icon.py), as a data URI.
fn launcher_logo_uri() -> String {
    use base64::Engine as _;
    static B64: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let b64 = B64.get_or_init(|| {
        base64::engine::general_purpose::STANDARD
            .encode(include_bytes!("../assets/launcher_logo.png"))
    });
    format!("data:image/png;base64,{}", b64)
}

/// The launcher logo as an `<img>` (the jars keep their drawn SVG jar).
fn launcher_logo_img(size: u32) -> String {
    format!(
        r#"<img class="jlogo" src="{}" width="{s}" height="{s}" alt="JarBrowser" draggable="false"/>"#,
        launcher_logo_uri(),
        s = size
    )
}

/// 64x64 RGBA of the launcher logo, for the window/taskbar icon.
pub fn launcher_icon_rgba() -> Vec<u8> {
    include_bytes!("../assets/icons/launcher.rgba").to_vec()
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 32x32 RGBA icon data per palette color (for the window/taskbar icon).
const RGBA32: [&[u8]; 16] = [
    include_bytes!("../assets/icons/rgba32/jar_0.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_1.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_2.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_3.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_4.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_5.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_6.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_7.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_8.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_9.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_10.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_11.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_12.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_13.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_14.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_15.rgba"),
];

/// raw RGBA bytes for the window icon of color `i`.
pub fn icon_rgba(i: usize) -> Vec<u8> {
    RGBA32[i % 16].to_vec()
}

/// The jar logo as inline SVG.
fn jar_svg(color: &str, size: u32) -> String {
    format!(
        r##"<svg class="jb-jar" width="{size}" height="{size}" viewBox="0 0 64 64" aria-hidden="true">
<defs><linearGradient id="g{uid}" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="{lite}"/><stop offset="1" stop-color="{color}"/>
</linearGradient></defs>
<rect x="14" y="11" width="36" height="7" rx="2" fill="#8A93A0"/>
<rect x="16" y="6" width="32" height="6" rx="2" fill="#C6CDD8"/>
<rect x="17" y="18" width="30" height="6" fill="url(#g{uid})" opacity="0.7"/>
<rect x="12" y="24" width="40" height="34" rx="6" fill="url(#g{uid})"/>
<rect x="18" y="33" width="5" height="17" rx="2.5" fill="#fff" opacity="0.35"/>
<rect x="21" y="37" width="22" height="12" rx="2.5" fill="#fff" opacity="0.9"/>
<rect x="26" y="39.5" width="12" height="7" rx="1.5" fill="{color}"/>
</svg>"##,
        size = size,
        color = color,
        lite = lighten(color),
        uid = color.trim_start_matches('#'),
    )
}

// ----------------------------------------------------- color mixing (hex)
/// hex + alpha -> rgba() string (WebKitGTK-safe, no color-mix).
fn rgba_of(hex: &str, a: f64) -> String {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
    format!("rgba({},{},{},{})", r, g, b, a)
}

/// sRGB mix of two hex colors (no color-mix CSS needed — WebKitGTK-safe).
#[allow(dead_code)]
fn mix_hex(a: &str, b: &str, t: f64) -> String {
    let p = |h: &str| -> [u8; 3] {
        let h = h.trim_start_matches('#');
        [
            u8::from_str_radix(&h[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&h[2..4], 16).unwrap_or(0),
            u8::from_str_radix(&h[4..6], 16).unwrap_or(0),
        ]
    };
    let (x, y) = (p(a), p(b));
    let m = |i: usize| -> u32 { ((x[i] as f64) * (1.0 - t) + (y[i] as f64) * t).round() as u32 };
    format!("#{:02X}{:02X}{:02X}", m(0), m(1), m(2))
}

// ----------------------------------------------------- inline SVG icons
/// Inline SVG icons (stroke-based, inherit currentColor). Replaces emoji.
pub(crate) fn icon(name: &str, size: u32) -> String {
    let s = size.to_string();
    let body = match name {
        "key" => r#"<rect x="2" y="7" width="8" height="8" rx="2"/><path d="m10 11 9-4m-3 1v4"/>"#,
        "globe" => r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>"#,
        "folder" => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>"#,
        "pencil" => r#"<path d="M17 3a2.8 2.8 0 0 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z"/>"#,
        "plus" => r#"<path d="M12 5v14M5 12h14"/>"#,
        "trash" => r#"<path d="M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2m3 0v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6h14z"/>"#,
        "x" => r#"<path d="M6 6l12 12M18 6L6 18"/>"#,
        "check" => r#"<path d="M5 13l4 4L19 7"/>"#,
        "play" => r#"<path d="M8 5v14l11-7-11-7z"/>"#,
        "search" => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#,
        "spinner" => r#"<path d="M12 3a9 9 0 1 0 9 9" stroke-linecap="round"/>"#,
        "browser" => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18M6.5 6.5h.01M9.5 6.5h.01"/>"#,
        "shield" => r#"<path d="M12 3l8 3v6c0 4.4-3.4 8.3-8 9-4.6-.7-8-4.6-8-9V6l8-3z"/>"#,
        "bolt" => r#"<path d="M13 2 3 14h7l-1 8 10-12h-7l1-8z"/>"#,
        "back" => r#"<path d="M15 18l-6-6 6-6"/>"#,
        "fwd" => r#"<path d="M9 6l6 6-6 6"/>"#,
        "reload" => r#"<path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6"/>"#,
        "gear" => r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9z"/>"#,
        "history" => r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/><path d="M3.5 9A9 9 0 1 1 5 16.5L3 15"/>"#,
        "sun" => r#"<circle cx="12" cy="12" r="4.2"/><path d="M12 2v2.4M12 19.6V22M2 12h2.4M19.6 12H22M4.6 4.6l1.7 1.7M17.7 17.7l1.7 1.7M4.6 19.4l1.7-1.7M17.7 6.3l1.7-1.7"/>"#,
        "moon" => r#"<path d="M20.6 14.2A8.6 8.6 0 0 1 9.8 3.4a8.6 8.6 0 1 0 10.8 10.8z"/>"#,
        "download" => r#"<path d="M12 3v12m0 0 5-5m-5 5-5-5"/><path d="M4 19h16"/>"#,
        // window caption controls
        "min" => r#"<path d="M5 12h14"/>"#,
        "max" => r#"<rect x="5" y="5" width="14" height="14" rx="2.5"/>"#,
        "restore" => r#"<path d="M9 9V6.5A1.5 1.5 0 0 1 10.5 5h7A1.5 1.5 0 0 1 19 6.5v7a1.5 1.5 0 0 1-1.5 1.5H15"/><rect x="5" y="9" width="10" height="10" rx="1.5"/>"#,
        "close" => r#"<path d="M6 6l12 12M18 6L6 18"/>"#,
        "star" => r#"<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.9 6.8 19.7l1-5.9L3.5 9.7l5.9-.8z"/>"#,
        _ => r#"<circle cx="12" cy="12" r="9"/>"#,
    };
    format!(
        r#"<svg class="ic ic-{name}" width="{s}" height="{s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">{body}</svg>"#,
        name = name, s = s, body = body
    )
}

/// Readable text color for a jar accent: near-black on light accents, white
/// on dark ones. The dark shell hard-coded `#0c0f14` on every accent, which
/// drops to ~2.5:1 contrast on the darker palette entries (#3B5998, #546E7A,
/// #5C6BC0, #757575, #8D6E63) — while the light shell used `#fff` on the very
/// same backgrounds.
pub fn on_accent(hex: &str) -> &'static str {
    let h = hex.trim_start_matches('#').as_bytes();
    if h.len() != 6 || !h.iter().all(|b| b.is_ascii_hexdigit()) {
        return "#ffffff";
    }
    let ch = |i: usize| u8::from_str_radix(std::str::from_utf8(&h[i..i + 2]).unwrap_or(""), 16).unwrap_or(0) as f64 / 255.0;
    let lin = |c: f64| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (lin(ch(0)), lin(ch(2)), lin(ch(4)));
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    // contrast against white vs near-black
    let on_white = 1.05 / (lum + 0.05);
    let on_black = (lum + 0.05) / 0.05;
    if on_white >= on_black { "#ffffff" } else { "#0c0f14" }
}

/// lighten a #RRGGBB hex by mixing with white (for gradients).
fn lighten(hex: &str) -> String {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return hex.to_string();
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(255);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(176);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(32);
    let mix = |c: u8| -> u8 { ((c as u16 + 255 * 2) / 3) as u8 };
    format!("#{:02X}{:02X}{:02X}", mix(r), mix(g), mix(b))
}

/// The app's own scrollbars, shared by every internal page (light and dark
/// shells, the launcher sections, the VPN dock).
///
/// Two rules make this actually render:
///  1. `scrollbar-width` / `scrollbar-color` must NOT be set anywhere on a
///     page that wants these — Chromium drops `::-webkit-scrollbar` the
///     moment one of them is present (that is why the tab strip grew a real
///     Windows bar under the "+" button in v4.9.123).
///  2. the thumb is drawn with a transparent border + `background-clip`, so
///     it floats with padding inside the track instead of touching the edges.
///
/// `scrollbar-gutter` keeps the layout from jumping when a page starts
/// overflowing.
const SCROLLBAR_CSS: &str = r#"
/* ---- JarBrowser scrollbars (never the OS default) ---- */
html { scrollbar-gutter:stable; }
::-webkit-scrollbar { width:12px; height:12px; }
::-webkit-scrollbar-track { background:transparent; }
::-webkit-scrollbar-thumb {
  background:var(--sb-thumb); border-radius:999px;
  border:3px solid transparent; background-clip:content-box;
  transition:background .18s;
}
::-webkit-scrollbar-thumb:hover { background:var(--sb-thumb-h); background-clip:content-box; }
::-webkit-scrollbar-thumb:active { background:var(--jb); background-clip:content-box; }
::-webkit-scrollbar-corner { background:transparent; }
::-webkit-scrollbar-button { display:none; width:0; height:0; }
textarea::-webkit-resizer { background:transparent; }
"#;

/// Shared page shell: fonts, tokens, buttons — light theme, English, LTR.
/// Every token below has a dark twin in `shell_dark`, so page CSS written
/// against the tokens themes for free (light/dark per jar).
pub fn shell(title: &str, accent: &str, extra: &str) -> String {
    // precomputed color-mix replacements (WebKitGTK-safe)
    let a_on = on_accent(accent);
    let a_soft = mix_hex(accent, "#FFFFFF", 0.88);
    let a_tint = mix_hex(accent, "#1B2432", 0.55);
    let a_sel = rgba_of(accent, 0.30);
    let a_sh = rgba_of(accent, 0.35);
    #[allow(unused_variables)]
    let a_glow = rgba_of(accent, 0.07);
    format!(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>{}</title>
<style>
@font-face {{ font-family:'InterVar'; src:url(data:font/woff2;base64,{}) format('woff2'); font-weight:100 900; }}
:root {{ --focus: #1a6fee;
  --jb:{a}; --jb-soft:{a_soft}; --jb-tint:{a_tint};
  --ink:#1a2333; --sub:#69758f; --line:#e6eaf2; --bg:#f8fafd; --card:#ffffff;
  --soft:#eef1f7; --soft-h:#e4e9f4; --code-bg:#eef1f7;
  --input-bg:#ffffff; --input-line:#d8ddec;
  --btn-line:#d4dbe9; --btn-hover:#f0f3fa;
  --row-bg:#fbfcfe; --glyph-bg:#EEF1F7; --glyph-ink:{a_tint};
  --bg-veil:rgba(248,250,253,.88);
  --sb-thumb:rgba(26,35,51,.20); --sb-thumb-h:rgba(26,35,51,.36);
  --radius:14px;
}}
* {{ box-sizing:border-box; }}
:focus-visible {{ outline:2px solid var(--focus); outline-offset:2px; }}
html,body {{ margin:0; padding:0; }}
{scrollbars}
body {{
  font-family:'InterVar','Segoe UI Variable','Segoe UI',system-ui,sans-serif;
  color:var(--ink); background:var(--bg);
  -webkit-font-smoothing:antialiased; font-size:15px; line-height:1.55;
}}
h1,h2,h3 {{ font-weight:650; letter-spacing:-.012em; margin:0; }}
code {{ font-family:'Cascadia Code',Consolas,monospace; background:var(--code-bg); padding:1px 6px; border-radius:6px; font-size:.85em; }}
::selection {{ background:{a_sel}; }}
/* form controls inherit the theme: an unstyled input defaults to BLACK text,
   which on the dark shell was invisible (typing in the middle of the page
   showed nothing at all). */
input, textarea, select {{ color:var(--ink); background:var(--input-bg); border-color:var(--input-line); }}
input::placeholder, textarea::placeholder, select::placeholder {{ color:var(--sub); opacity:1; }}
input:-webkit-autofill, textarea:-webkit-autofill {{
  -webkit-text-fill-color:var(--ink); box-shadow:0 0 0 1000px var(--input-bg) inset; }}
button {{ color:inherit; }}
.btn {{ transition:background .12s, border-color .12s, transform .1s; }}
.btn:active {{ transform:scale(.97); }}
.btn {{
  font:inherit; font-weight:560; cursor:pointer; border:1px solid var(--btn-line);
  background:var(--card); color:var(--ink); border-radius:12px; padding:9px 16px;
  transition:background .16s,border-color .16s,transform .18s cubic-bezier(.2,1.5,.4,1), box-shadow .2s;
  display:inline-flex; align-items:center; gap:7px;
}}
.btn:hover {{ transform:translateY(-1px); box-shadow:0 8px 20px -14px rgba(16,24,40,.35); }}
.btn:hover {{ background:var(--btn-hover); border-color:var(--btn-line); }}
.btn:active {{ transform:translateY(1px); }}
.btn.primary {{ background:var(--jb); border-color:var(--jb); color:{a_on}; box-shadow:0 6px 16px {a_sh}; }}
.btn.primary:hover {{ filter:brightness(1.05); }}
.btn.ghost {{ border-color:transparent; background:transparent; color:var(--sub); }}
.btn.ghost:hover {{ background:var(--soft); color:var(--ink); }}
.btn.danger {{ color:#b3261e; }}
.btn.danger:hover {{ background:#fcebeb; border-color:#f1c6c3; }}
.card {{ background:var(--card); border:1px solid var(--line); border-radius:var(--radius);
  padding:22px 24px; box-shadow:0 1px 2px rgba(16,24,40,.04),0 18px 40px -22px rgba(16,24,40,.16);
  transition:border-color .2s, box-shadow .28s, transform .28s cubic-bezier(.2,.9,.3,1.1); }}
.card:hover {{ border-color:var(--jb-ring, var(--line)); }}
.hint {{ color:var(--sub); font-size:.84rem; margin:6px 0 0; }}
{extra}
</style></head><body>"#,
        esc(title),
        FONT_B64,
        a = accent,
        a_soft = a_soft,
        a_tint = a_tint,
        a_sel = a_sel,
        a_sh = a_sh,
        a_on = a_on,
        scrollbars = SCROLLBAR_CSS,
        extra = extra,
    )
}

pub fn shell_dark(title: &str, accent: &str, extra: &str) -> String {
    let a_sel = rgba_of(accent, 0.40);
    let a_on = on_accent(accent);
    let a_ring = rgba_of(accent, 0.16);
    let a_glow = rgba_of(accent, 0.07);
    let a_soft = mix_hex(accent, "#0d1117", 0.86);
    let a_tint = mix_hex(accent, "#FFFFFF", 0.25);
    format!(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>{}</title>
<style>
@font-face {{ font-family:'InterVar'; src:url(data:font/woff2;base64,{}) format('woff2'); font-weight:100 900; }}
:root {{ --focus: #1a6fee;
  --jb:{a}; --jb-soft:{a_soft}; --jb-tint:{a_tint}; --jb-ring:{a_ring};
  --ink:#e6edf3; --sub:#8b98ab; --line:#1e2530; --bg:#0d1117; --card:#11161f;
  --soft:#1a2130; --soft-h:#232c3c; --code-bg:#161b26;
  --input-bg:#12161f; --input-line:#202836;
  --btn-line:#262f3e; --btn-hover:#1a2130;
  --row-bg:#131924; --glyph-bg:#1a2130; --glyph-ink:{a_tint};
  --bg-veil:rgba(13,17,23,.88);
  --sb-thumb:rgba(230,237,243,.16); --sb-thumb-h:rgba(230,237,243,.30);
  --radius:16px;
}}
* {{ box-sizing:border-box; }}
:focus-visible {{ outline:2px solid var(--focus); outline-offset:2px; }}
html,body {{ margin:0; padding:0; }}
{scrollbars}
body {{
  font-family:'InterVar','Segoe UI Variable','Segoe UI',system-ui,sans-serif;
  color:var(--ink); background:var(--bg);
  -webkit-font-smoothing:antialiased; font-size:15px; line-height:1.55;
  background-image:radial-gradient(900px 380px at 20% -10%, {a_glow}, transparent),
                   radial-gradient(700px 320px at 90% 0%, rgba(56,68,88,.16), transparent);
  background-attachment:fixed;
}}
h1,h2,h3 {{ font-weight:650; letter-spacing:-.012em; margin:0; }}
code {{ font-family:'Cascadia Code',Consolas,monospace; background:var(--code-bg); padding:1px 6px; border-radius:6px; font-size:.85em; }}
::selection {{ background:{a_sel}; }}
/* form controls inherit the theme: an unstyled input defaults to BLACK text,
   which on the dark shell was invisible (typing in the middle of the page
   showed nothing at all). */
input, textarea, select {{ color:var(--ink); background:var(--input-bg); border-color:var(--input-line); }}
input::placeholder, textarea::placeholder, select::placeholder {{ color:var(--sub); opacity:1; }}
input:-webkit-autofill, textarea:-webkit-autofill {{
  -webkit-text-fill-color:var(--ink); box-shadow:0 0 0 1000px var(--input-bg) inset; }}
button {{ color:inherit; }}
.btn {{ transition:background .12s, border-color .12s, transform .1s; }}
.btn:active {{ transform:scale(.97); }}
.btn {{
  font:inherit; font-weight:560; cursor:pointer; border:1px solid var(--btn-line);
  background:var(--card); color:var(--ink); border-radius:12px; padding:9px 16px;
  transition:background .16s,border-color .16s,transform .18s cubic-bezier(.2,1.5,.4,1), box-shadow .2s;
  display:inline-flex; align-items:center; gap:7px;
}}
.btn:hover {{ transform:translateY(-1px); box-shadow:0 8px 20px -14px rgba(16,24,40,.35); }}
.btn:hover {{ background:var(--btn-hover); border-color:#313d51; }}
.btn:active {{ transform:translateY(1px); }}
.btn.primary {{ background:var(--jb); border-color:var(--jb); color:{a_on}; box-shadow:0 6px 18px -6px {a_ring}; }}
.btn.primary:hover {{ filter:brightness(1.08); }}
.btn.ghost {{ border-color:transparent; background:transparent; color:var(--sub); }}
.btn.ghost:hover {{ background:var(--soft); color:var(--ink); }}
.btn.danger {{ color:#ff8f85; }}
.btn.danger:hover {{ background:#241316; border-color:#5b2a28; }}
.card {{ background:var(--card); border:1px solid var(--line); border-radius:var(--radius);
  padding:22px 24px; box-shadow:0 1px 0 rgba(255,255,255,.03) inset, 0 22px 48px -26px rgba(0,0,0,.75);
  transition:border-color .2s, box-shadow .28s, transform .28s cubic-bezier(.2,.9,.3,1.1); }}
.card:hover {{ border-color:var(--jb-ring, var(--line)); }}
.hint {{ color:var(--sub); font-size:.84rem; margin:6px 0 0; }}
{extra}
</style></head><body>"#,
        esc(title),
        FONT_B64,
        a = accent,
        a_soft = a_soft,
        a_tint = a_tint,
        a_sel = a_sel,
        a_ring = a_ring,
        a_glow = a_glow,
        a_on = a_on,
        scrollbars = SCROLLBAR_CSS,
        extra = extra,
    )
}

/// Pick the shell by the jar's theme ("dark" or light default).
pub fn shell_themed(app: &jbl::App, title: &str, accent: &str, extra: &str) -> String {
    match app.theme() {
        "dark" => shell_dark(title, accent, extra),
        _ => shell(title, accent, extra),
    }
}

// ----------------------------------------------------- lazy section injection

/// Split a full page document into the three pieces a lazy section injection
/// needs: its stylesheet, its body markup (scripts removed) and its scripts.
///
/// The launcher renders the VPN / Settings sections by assigning a whole page
/// document to `host.innerHTML`. Two things go wrong with that:
///  1. **scripts inserted with innerHTML never run** — every handler the
///     section defines (Connect & save, subscription import, auto-connect,
///     `VpnUI.push`, `SubDone`) was dead, so no config could be added from
///     the launcher and the live stats never moved;
///  2. the injected `<style>` lands in the launcher document and its `body`,
///     `:root`, `.card`, `.btn` and `.empty` rules restyle the whole shelf.
///
/// So we inject scoped CSS + script-free markup, then re-create the scripts.
pub fn split_page(html: &str) -> (String, String, Vec<String>) {
    let css = between(html, "<style>", "</style>").unwrap_or_default();
    let body = between(html, "<body>", "</body>").unwrap_or_else(|| html.to_string());
    let mut scripts = Vec::new();
    let mut markup = String::with_capacity(body.len());
    let mut rest = body.as_str();
    while let Some(start) = rest.find("<script") {
        let (before, after) = rest.split_at(start);
        markup.push_str(before);
        let open_end = match after.find('>') {
            Some(i) => i + 1,
            None => {
                markup.push_str(after);
                rest = "";
                break;
            }
        };
        let inner = &after[open_end..];
        match inner.find("</script>") {
            Some(end) => {
                scripts.push(inner[..end].to_string());
                rest = &inner[end + "</script>".len()..];
            }
            None => {
                rest = "";
                break;
            }
        }
    }
    markup.push_str(rest);
    (css, markup, scripts)
}

fn between(hay: &str, open: &str, close: &str) -> Option<String> {
    let s = hay.find(open)? + open.len();
    let e = hay[s..].find(close)? + s;
    Some(hay[s..e].to_string())
}

/// Prefix every top-level rule's selectors with `scope` (e.g. `#sec-vpn`).
/// `html` / `body` / `:root` become the scope element itself; bare pseudo
/// selectors get both the "on the scope" and "inside the scope" forms.
/// At-rules (`@font-face`, `@keyframes`, `@media`) are copied verbatim.
pub fn scope_css(css: &str, scope: &str) -> String {
    let b = css.as_bytes();
    let mut out = String::with_capacity(css.len() + 512);
    let mut i = 0usize;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        let mut at_rule = false;
        if b[i] == b'@' {
            at_rule = true;
            i = skip_prelude(b, i);
            out.push_str(&css[start..i]);
            if i < b.len() && b[i] == b';' {
                out.push(';');
                i += 1;
                continue;
            }
        } else {
            i = skip_prelude(b, i);
            if i >= b.len() {
                out.push_str(&css[start..]);
                break;
            }
            out.push_str(&scope_selectors(&css[start..i], scope));
        }
        // the balanced block (strings and comments are skipped so a `{` inside
        // `content:"{"` cannot desynchronize the scanner)
        let bstart = i;
        let mut depth = 0i32;
        while i < b.len() {
            match b[i] {
                b'/' if i + 1 < b.len() && b[i + 1] == b'*' => {
                    i += 2;
                    while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                        i += 1;
                    }
                    i = (i + 2).min(b.len());
                    continue;
                }
                b'"' | b'\'' => {
                    let q = b[i];
                    i += 1;
                    while i < b.len() && b[i] != q {
                        if b[i] == b'\\' {
                            i += 1;
                        }
                        i += 1;
                    }
                    i = (i + 1).min(b.len());
                    continue;
                }
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let block = &css[bstart..i.min(b.len())];
        // @media / @supports wrap real rules: scope their contents too.
        // @keyframes / @font-face are copied verbatim (their "selectors" are
        // keyframe names / descriptors, not elements).
        let name = css[start..bstart].trim_start_matches('@').trim().to_ascii_lowercase();
        let nestable = name.starts_with("media") || name.starts_with("supports") || name.starts_with("container");
        if at_rule && nestable && block.starts_with('{') && block.ends_with('}') {
            out.push('{');
            out.push_str(&scope_css(&block[1..block.len() - 1], scope));
            out.push('}');
        } else {
            out.push_str(block);
        }
    }
    out
}

/// index of the `{` (or `;`) that ends a selector / at-rule prelude, skipping
/// comments and quoted strings.
fn skip_prelude(b: &[u8], mut i: usize) -> usize {
    while i < b.len() {
        match b[i] {
            b'/' if i + 1 < b.len() && b[i + 1] == b'*' => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(b.len());
            }
            b'"' | b'\'' => {
                let q = b[i];
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i = (i + 1).min(b.len());
            }
            b'{' | b';' => return i,
            _ => i += 1,
        }
    }
    i
}

fn scope_selectors(sel: &str, scope: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for raw in sel.split(',') {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        let mut push = |s: String| {
            if !parts.contains(&s) {
                parts.push(s);
            }
        };
        if lower == "html" || lower == "body" || lower == ":root" {
            push(scope.to_string());
        } else if t.starts_with(':') {
            // `::selection`, `:focus-visible`, `::-webkit-scrollbar`…
            push(format!("{}{}", scope, t));
            push(format!("{} {}", scope, t));
        } else {
            push(format!("{} {}", scope, t));
        }
    }
    parts.join(",")
}

/// The JS that swaps a lazily-loaded launcher section in place.
/// `payload` is `ui::section_payload` output: scoped CSS, script-free markup
/// and the section's own scripts. The scripts MUST be re-created as real
/// <script> elements — markup assigned to innerHTML never executes them, which
/// is why "Connect & save", the subscription import, auto-connect and the
/// live stats were all dead in the launcher.
pub fn inject_section_js(page: &str, payload: &str) -> String {
    format!(
        "(function(){{
  var p={payload};
  var host=document.getElementById('sec-{page}');
  if(!host) return;
  var sid='sec-css-{page}';
  var st=document.getElementById(sid);
  if(!st){{ st=document.createElement('style'); st.id=sid; document.head.appendChild(st); }}
  st.textContent=p.css;
  host.innerHTML=p.body;
  host.classList.remove('secload');
  host.dataset.loaded='1';
  // drop the previous injection's scripts: re-running them would stack up
  // <script> nodes for the life of the launcher AND reset the section's
  // in-page state (the traffic sparkline history) on every state change
  var old=document.querySelectorAll('script[data-secj=\"{page}\"]');
  for(var k=0;k<old.length;k++) old[k].remove();
  for(var i=0;i<p.scripts.length;i++){{
    var s=document.createElement('script');
    s.setAttribute('data-secj','{page}');
    s.textContent=p.scripts[i];
    document.body.appendChild(s);
  }}
}})();",
        payload = payload,
        page = page
    )
}


/// A JSON payload `{css, body, scripts}` for the section-injection snippet in
/// main.rs (the CSS is already scoped to `scope`).
pub fn section_payload(html: &str, scope: &str) -> String {
    let (css, body, scripts) = split_page(html);
    // the launcher document already declares InterVar; re-shipping the ~100 KB
    // base64 @font-face on every injection is pure waste
    let css = strip_at_rule(&css, "@font-face");
    serde_json::json!({
        "css": scope_css(&css, scope),
        "body": body,
        "scripts": scripts,
    })
    .to_string()
}

/// Remove every `@<name> { ... }` block from a stylesheet. Works on BYTES:
/// slicing the `&str` at a byte offset inside a multibyte character (the
/// section CSS contains typographic dashes) panicked.
fn strip_at_rule(css: &str, name: &str) -> String {
    let b = css.as_bytes();
    let want = name.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i..].starts_with(want) {
            let mut j = skip_prelude(b, i);
            if j < b.len() && b[j] == b'{' {
                let mut depth = 0i32;
                while j < b.len() {
                    match b[j] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                j += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
            }
            i = j.max(i + 1);
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn identity_js(app: &jbl::App) -> String {
    format!(
        "JarBrowser.setIdentity({{name:{},colorHex:{},colorIdx:{},profile:{},isLauncher:{},dark:{},engineLabel:{}}});",
        json(app.name.as_str()),
        json(jbl::color_hex(app.color)),
        app.color,
        json(app.profile.to_string_lossy().as_ref()),
        app.is_launcher,
        app.theme() == "dark",
        json(
            jbl::ENGINES
                .iter()
                .find(|(k, _, _)| *k == app.engine())
                .map(|(_, l, _)| *l)
                .unwrap_or("web")
        ),
    )
}

fn json(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn ago(ts: u64) -> String {
    if ts == 0 {
        return "—".into();
    }
    let now = jbl::now();
    let d = now.saturating_sub(ts) / 86400;
    match d {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=29 => format!("{} days ago", d),
        _ => "earlier".into(),
    }
}

// ================================================================ LAUNCHER

/// The launcher page — "The Cellar". A dark, app-style manager for the
/// user's browsers: glass cards on a shelf, dblclick to launch, an Edit
/// slide-over panel for name + jar color. The launcher is ONLY a launcher.
pub fn launcher_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let instances: Vec<jbl::InstanceInfo> = jbl::list_instances(app)
        .into_iter()
        .filter(|i| !i.name.eq_ignore_ascii_case(&app.name))
        .collect();

    let extra = r#"
body { background:#0a0d13; color:#e6edf3; overflow-x:hidden; }
.bgfx { position:fixed; inset:0; pointer-events:none;
  background:
    radial-gradient(680px 320px at 16% -8%, rgba(255,255,255,.045), transparent 70%),
    radial-gradient(900px 460px at 106% 14%, rgba(58,74,104,.18), transparent 70%),
    radial-gradient(700px 380px at 40% 108%, VARACCSH2, transparent 72%),
    linear-gradient(180deg,#0a0d13 0%, #0c1017 100%);
  animation:jarbdrift 24s ease-in-out infinite alternate; }
@keyframes jarbdrift { from { transform:translate3d(0,0,0) scale(1); } to { transform:translate3d(-1.4%, 1.2%, 0) scale(1.04); } }
/* ---------- the frameless window's caption row ---------- */
#cap { position:fixed; top:0; left:0; right:0; height:42px; display:flex; align-items:center; gap:8px;
  padding:0 6px 0 12px; z-index:40;
  background:linear-gradient(180deg, rgba(10,13,19,.92), rgba(10,13,19,.72));
  -webkit-backdrop-filter:blur(14px) saturate(1.3); backdrop-filter:blur(14px) saturate(1.3);
  border-bottom:1px solid rgba(255,255,255,.045); }
#capbrand { display:flex; align-items:center; gap:9px; font-weight:680; font-size:12.5px; color:#c6d0dc;
  letter-spacing:.01em; user-select:none; }
#capfill { flex:1; height:100%; }
.drag { cursor:default; }
#wctl { display:flex; align-items:center; gap:2px; }
.wbtn { width:42px; height:30px; border-radius:9px; border:none; background:transparent; color:#9aa7bb;
  display:flex; align-items:center; justify-content:center; padding:0; cursor:pointer;
  transition:background .14s, color .14s, transform .12s; }
.wbtn:hover { background:rgba(255,255,255,.08); color:#f2f6fb; }
.wbtn:active { transform:scale(.9); }
.wbtn.wclose:hover { background:#d8433f; color:#fff; }
#wmax .ic-restore { display:none; }
#wmax.on .ic-restore { display:block; }
#wmax.on .ic-max { display:none; }
.wrap { max-width:1020px; margin:0 auto; padding:70px 28px 64px; position:relative; }
/* ---------- section nav ---------- */
nav.sections { display:flex; gap:6px; margin:0 0 24px; padding:6px; width:fit-content;
  background:linear-gradient(180deg, rgba(255,255,255,.055), rgba(255,255,255,.018));
  border:1px solid rgba(255,255,255,.07); border-radius:18px;
  -webkit-backdrop-filter:blur(18px) saturate(1.3); backdrop-filter:blur(18px) saturate(1.3);
  box-shadow:0 18px 44px -22px rgba(0,0,0,.85), 0 1px 0 rgba(255,255,255,.05) inset; }
nav.sections button { display:inline-flex; align-items:center; gap:9px; padding:10px 20px; font:inherit;
  font-size:13.5px; font-weight:640; color:#8b98ab; background:none; border:none; border-radius:13px;
  cursor:pointer; transition:background .22s cubic-bezier(.2,.8,.3,1), color .18s,
    transform .18s cubic-bezier(.2,1.5,.4,1), box-shadow .22s; }
nav.sections button:hover { color:#e6edf3; background:#141a26; }
nav.sections button.on { background:linear-gradient(160deg, VARACCL, VARACC); color:VARON;
  box-shadow:0 10px 26px -10px VARACCSH, 0 1px 0 rgba(255,255,255,.22) inset; }
nav.sections button.on svg { color:VARON; }
nav.sections button:active { transform:scale(.96); }
/* ---------- header ---------- */
header { display:flex; align-items:center; gap:18px; margin-bottom:26px; }
header .jar { filter:drop-shadow(0 12px 36px rgba(0,0,0,.5)); }
img.jlogo { display:block; border-radius:22%; filter:drop-shadow(0 6px 18px rgba(0,0,0,.45)); }
#capbrand img.jlogo { border-radius:22%; filter:none; }
header .titles h1 { font-size:24px; color:#f4f7fb; letter-spacing:-.022em; display:flex; align-items:center; gap:11px; }
header .titles .tag { font-size:.6rem; font-weight:750; letter-spacing:.15em; color:#8b98ab;
  border:1px solid #262f3e; background:#131924; padding:4px 10px; border-radius:999px; text-transform:uppercase; }
header .titles .sub { color:#7c8899; font-size:.82rem; margin-top:4px; }
header .grow { flex:1; }
/* ---------- buttons ---------- */
.btn { display:inline-flex; align-items:center; gap:8px; border:none; border-radius:13px; cursor:pointer;
  font:inherit; font-weight:620; transition:transform .12s, filter .15s, box-shadow .15s, background .15s; }
.btn:active { transform:scale(.96); }
.btn.create { background:linear-gradient(160deg, VARACCL, VARACC);
  color:VARON; padding:13px 24px; font-size:14px; font-weight:800; position:relative; overflow:hidden;
  box-shadow:0 12px 32px -10px VARACCSH, 0 1px 0 rgba(255,255,255,.25) inset;
  transition:transform .22s cubic-bezier(.2,1.5,.4,1), box-shadow .25s, filter .2s; }
.btn.create::after { content:''; position:absolute; top:-60%; left:-40%; width:38%; height:220%;
  background:linear-gradient(90deg, transparent, rgba(255,255,255,.34), transparent);
  transform:rotate(24deg) translateX(-120%); transition:transform .7s cubic-bezier(.2,.8,.3,1); }
.btn.create:hover { filter:brightness(1.08); box-shadow:0 18px 42px -10px VARACCSH; transform:translateY(-2px); }
.btn.create:hover::after { transform:rotate(24deg) translateX(420%); }
.btn.create.busy { opacity:.7; pointer-events:none; }
/* ---------- search ---------- */
.search { position:relative; margin-bottom:20px; }
.search svg { position:absolute; left:17px; top:50%; transform:translateY(-50%); color:#5d6980; }
#q { width:100%; background:rgba(15,20,29,.72); border:1.5px solid rgba(255,255,255,.07); color:#e6edf3;
  font:inherit; font-size:14px; padding:14px 18px 14px 46px; border-radius:16px; outline:none;
  -webkit-backdrop-filter:blur(14px); backdrop-filter:blur(14px);
  transition:border-color .2s, box-shadow .28s, background .2s, transform .2s; }
#q:hover { transform:translateY(-1px); }
#q:focus { background:rgba(12,16,24,.92); }
#q::placeholder { color:#566070; }
#q:focus { border-color:VARACC; box-shadow:0 0 0 4px VARACCSH2, 0 14px 34px -20px VARACCSH; }
/* ---------- the shelf ---------- */
.shelf-title { display:flex; align-items:baseline; gap:10px; margin:20px 2px 14px; }
.shelf-title h2 { font-size:15px; color:#c6d0dc; font-weight:660; letter-spacing:.01em; }
.shelf-title .cnt { color:#5d6980; font-size:.78rem; }
.grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(290px,1fr)); gap:16px; }
/* ---------- jar card ---------- */
.card { position:relative; border-radius:22px; padding:20px 20px 18px; cursor:default; overflow:hidden;
  background:linear-gradient(165deg, rgba(255,255,255,.065), rgba(255,255,255,.018));
  border:1px solid rgba(255,255,255,.07);
  -webkit-backdrop-filter:blur(16px) saturate(1.25); backdrop-filter:blur(16px) saturate(1.25);
  box-shadow:0 1px 0 rgba(255,255,255,.05) inset, 0 20px 44px -28px rgba(0,0,0,.8);
  transition:transform .28s cubic-bezier(.2,.9,.3,1.1), border-color .22s, box-shadow .28s,
    background .28s; }
.card:hover { transform:translateY(-6px) scale(1.012); border-color:var(--VARC);
  background:linear-gradient(165deg, rgba(255,255,255,.085), rgba(255,255,255,.028));
  box-shadow:0 26px 54px -22px rgba(0,0,0,.85), 0 0 0 1px var(--VARC), 0 1px 0 rgba(255,255,255,.07) inset; }
.card:active { transform:translateY(-2px) scale(.995); }
.card .halo { position:absolute; top:-70px; right:-80px; width:230px; height:230px; border-radius:50%;
  background:radial-gradient(closest-side, var(--VARC5), transparent); opacity:.6; transition:opacity .2s; }
.card:hover .halo { opacity:.95; }
/* freshly-sealed jar: celebrate it */
.card.fresh { animation:freshjar 2.4s ease-out 1; border-color:var(--VARC); }
.card.fresh .glyph { animation:freshpop .6s cubic-bezier(.2,1.6,.4,1) 1; }
@keyframes freshjar { 0%,100% { box-shadow:0 0 0 0 var(--VARC); }
  18% { box-shadow:0 0 0 3px var(--VARC), 0 18px 44px -18px rgba(0,0,0,.75); } }
@keyframes freshpop { 0% { transform:scale(1);} 40% { transform:scale(1.18) rotate(-4deg);} 100% { transform:scale(1);} }
.card .row1 { display:flex; align-items:center; gap:15px; position:relative; }
.card .glyph { width:56px; height:56px; border-radius:17px; flex-shrink:0; display:flex; align-items:center;
  justify-content:center; background:linear-gradient(150deg, var(--VARC8), #10151f);
  border:1px solid var(--VARC); box-shadow:inset 0 1px 0 rgba(255,255,255,.08), 0 8px 20px -8px var(--VARC5);
  transition:transform .18s; }
.card:hover .glyph { transform:scale(1.06) rotate(-2deg); }
.card .meta { flex:1; min-width:0; }
.card .nm { font-weight:680; font-size:16px; color:#f2f6fb; letter-spacing:-.01em;
  white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.card .ago { color:#718093; font-size:.75rem; margin-top:2px; }
.card .badges { display:flex; gap:13px; margin-top:15px; position:relative; }
.badge { display:flex; align-items:center; gap:6px; color:#8b98ab; font-size:.74rem; }
.badge svg { color:#5d6980; }
.badge b { color:#dbe3ec; font-weight:650; }
.card .row2 { display:flex; align-items:center; justify-content:space-between; margin-top:17px; position:relative; }
.card .hint { color:#566070; font-size:.7rem; letter-spacing:.02em; }
.card .acts { display:flex; gap:8px; }
.abtn { background:rgba(20,25,39,.8); border:1px solid rgba(255,255,255,.08); color:#c4cdd8; font:inherit;
  font-size:12.5px; font-weight:560; padding:8px 15px; border-radius:12px; cursor:pointer;
  transition:background .18s, border-color .18s, color .18s, transform .18s cubic-bezier(.2,1.5,.4,1);
  display:inline-flex; align-items:center; gap:7px; }
.abtn:hover { background:rgba(30,38,54,.95); border-color:rgba(255,255,255,.16); transform:translateY(-1px); }
.abtn:active { transform:scale(.94); }
.abtn.launch { background:var(--VARCB); border-color:var(--VARCB);
  color:#fff; font-weight:700;
  text-shadow:0 1px 2px rgba(0,0,0,.35); }
.abtn.launch:hover { filter:brightness(1.18); box-shadow:0 8px 20px -8px var(--VARC5); }
.abtn.del:hover { color:#ff8f85; border-color:#4b2321; background:#1d1113; }
/* ---------- empty ---------- */
.empty { grid-column:1/-1; text-align:center; padding:74px 20px 60px; }
.empty .jar { opacity:.45; margin-bottom:16px; }
.empty h3 { color:#c6d0dc; font-size:16px; font-weight:640; }
.empty p { color:#6c7889; font-size:.85rem; margin:6px 0 22px; }
/* ---------- EDIT slide-over panel ---------- */
#veil { position:fixed; inset:0; background:rgba(4,7,11,.62); backdrop-filter:blur(4px);
  opacity:0; pointer-events:none; transition:opacity .22s; z-index:50; }
#veil.on { opacity:1; pointer-events:auto; }
#panel { position:fixed; top:0; right:0; bottom:0; width:min(410px,94vw); z-index:60;
  background:linear-gradient(180deg, rgba(16,22,33,.96), rgba(11,15,23,.96));
  -webkit-backdrop-filter:blur(22px) saturate(1.3); backdrop-filter:blur(22px) saturate(1.3);
  border-left:1px solid rgba(255,255,255,.07); box-shadow:-34px 0 90px rgba(0,0,0,.65);
  transform:translateX(105%); transition:transform .34s cubic-bezier(.25,.9,.3,1);
  display:flex; flex-direction:column; }
#panel.on { transform:translateX(0); }
#panel .ph { display:flex; align-items:center; gap:15px; padding:22px 22px 18px; border-bottom:1px solid #1a2130; }
#panel .ph .glyph { width:48px; height:48px; border-radius:15px; display:flex; align-items:center;
  justify-content:center; background:linear-gradient(150deg,var(--PC),#10151f 130%);
  border:1px solid var(--PC); }
#panel .ph .tt { font-size:15px; font-weight:680; color:#f2f6fb; }
#panel .ph .st { color:#718093; font-size:.74rem; margin-top:1px; }
#panel .pclose { margin-left:auto; background:none; border:none; color:#5d6980; font-size:17px;
  cursor:pointer; padding:6px 10px; border-radius:9px; }
#panel .pclose:hover { color:#e6edf3; background:#1a2130; }
#panel .pbody { padding:22px; overflow-y:auto; flex:1; overscroll-behavior:contain; }
#panel label { display:block; color:#8b98ab; font-size:.72rem; font-weight:650; letter-spacing:.08em;
  text-transform:uppercase; margin:0 0 8px; }
#panel .field + .field { margin-top:24px; }
#panel input[type=text] { width:100%; background:#12161f; border:1.5px solid #202836; color:#e6edf3;
  font:inherit; font-size:14px; padding:12px 15px; border-radius:12px; outline:none;
  transition:border-color .15s, box-shadow .15s; }
#panel input[type=text]:focus { border-color:var(--PC); box-shadow:0 0 0 4px rgba(255,255,255,.05); }
#panel .tip { color:#566070; font-size:.72rem; margin-top:7px; line-height:1.5; }
/* swatches */
.swatches { display:grid; grid-template-columns:repeat(8,1fr); gap:10px; }
.sw { aspect-ratio:1; border-radius:12px; border:2px solid transparent; cursor:pointer; padding:0;
  outline:none; position:relative; transition:transform .13s, border-color .13s; }
.sw:hover { transform:scale(1.12); }
.sw:focus-visible { outline:2px solid #e6edf3; outline-offset:2px; }
.sw.on { border-color:#e6edf3; }
.sw.on::after { content:''; position:absolute; inset:0; display:flex; align-items:center;
  justify-content:center; }
.sw.on::after { background-image:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%230c0f14' stroke-width='4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M4 13l5 5L20 6'/%3E%3C/svg%3E");
  background-repeat:no-repeat; background-position:center; background-size:60%; }
/* save row (scoped to the panel — a bare `.btn { flex:1 }` leaked into the
   header and stretched the New jar button across half the window) */
#panel .psave { padding:18px 22px; border-top:1px solid #1a2130; display:flex; gap:12px; }
#panel .psave .btn { flex:1; justify-content:center; padding:12px 10px; font-size:13.5px; }
.btn.save { background:#e6edf3; color:#0c0f14; }
.btn.save:hover { filter:brightness(.95); }
.btn.ghost { background:#141927; color:#c4cdd8; border:1px solid #232c3c; font-weight:560; }
.btn.ghost:hover { background:#1a2130; }
/* danger */
.danger { margin-top:30px; padding-top:22px; border-top:1px solid #1a2130; }
.danger .btn { width:100%; justify-content:center; background:#1a0f12; color:#ff8f85;
  border:1px solid #3c1d1a; padding:11px 10px; font-size:13px; font-weight:600; }
.danger .btn:hover { background:#241316; border-color:#5b2a28; }
.foot { margin-top:44px; text-align:center; color:#4a5568; font-size:.75rem; }
.foot code { color:#7c8899; background:#12161f; padding:1px 6px; border-radius:5px; }
/* section loading placeholder */
.secl-spin { display:flex; justify-content:center; margin:60px 0 14px; }
.secl-spin svg { color:VARACC; animation:jbrotate 1.1s linear infinite; }
@keyframes jbrotate { to { transform:rotate(360deg); } }
/* spinner icon inside the busy create button */
.ic.jbspin { animation:jbrotate 1.1s linear infinite; }
/* keyboard focus ring: visible where it matters (a11y) */
:focus-visible { outline:2px solid VARACC; outline-offset:2px; border-radius:8px; }
#q:focus, #panel input:focus { outline:none; }
/* no accidental middle-click autoscroll inside the app chrome */
#tabs, #bar { overflow-anchor:none; }
/* inline SVG icon sizing */
svg.ic { vertical-align:-2px; flex-shrink:0; }
.card .badge svg { color:#7c8899; }
.abtn svg, .btn svg { color:inherit; }
.abtn.launch svg { color:#fff; opacity:.9; }
/* toast handled by JarBrowser.toast */
"#;

    // substitute accent vars (WebKitGTK-safe: precomputed, no color-mix).
    // LONGEST TOKENS FIRST: "VARACC" is a prefix of VARACCSH/VARACCSH2/VARACCL,
    // so replacing it first mangled them into e.g. "#FFB020SH" — invalid CSS
    // that killed the create-button gradient and every accent shadow.
    let extra = extra
        .replace("VARACCSH2", &rgba_of(accent, 0.13))
        .replace("VARACCSH", &rgba_of(accent, 0.38))
        .replace("VARACCL", &lighten(accent))
        .replace("VARON", on_accent(accent))
        .replace("VARACC", accent);

    // ---- cards ----
    let mut cards = String::new();
    for inst in &instances {
        let c = jbl::color_hex(inst.color);
        // card badges are read straight from the profile's JSON files — a
        // full App::init here (4x create_dir_all + config read/write per
        // jar) was heavy disk churn ON THE UI THREAD at every launcher
        // refresh; with a shelf of jars it visibly hiccuped.
        let (vault_n, sites_n) = {
            let prof = app.root.join("profiles").join(&inst.name);
            let count = |file: &str| -> usize {
                std::fs::read_to_string(prof.join(file))
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                    .and_then(|v| v.as_array().map(|a| a.len()))
                    .unwrap_or(0)
            };
            (count("passwords.json"), count("sites.json"))
        };
        let swatches: String = (0..16)
            .map(|ci| {
                let hex = jbl::PALETTE[ci];
                let on = if ci == inst.color { " on" } else { "" };
                format!(
                    r#"<button class="sw{on}" type="button" style="background:{hex}" data-color="{ci}" title="{hex}" aria-label="Jar color {hex}" aria-pressed="{pressed}"></button>"#,
                    pressed = if ci == inst.color { "true" } else { "false" }
                )
            })
            .collect();
        cards.push_str(&format!(
            r#"<div class="card" style="--VARC:{c};--VARCB:{cbg};--VARC5:{c5};--VARC8:{c8}" data-search="{n} {nl}" data-name="{n}" data-color="{ci}" data-created="{cr}" data-vault="{v}" data-sites="{s}">
  <div class="halo"></div>
  <div class="row1">
    <div class="glyph">{jar}</div>
    <div class="meta">
      <div class="nm">{n}</div>
      <div class="ago">{ago}</div>
    </div>
  </div>
  <div class="badges">
    <span class="badge">{ikey}<b>{v}</b>&nbsp;logins</span>
    <span class="badge">{iglobe}<b>{s}</b>&nbsp;sites</span>
  </div>
  <div class="row2">
    <span class="hint">dblclick to launch</span>
    <div class="acts">
      <button class="abtn edit" data-edit="{n}">{ipencil}Edit</button>
      <button class="abtn launch" data-cmd="launch" data-name="{n}">{iplay}Launch</button>
    </div>
  </div>
</div>"#,
            c = c,
            cbg = mix_hex(c, "#0A0D12", 0.78),
            c5 = rgba_of(c, 0.5),
            c8 = rgba_of(c, 0.8),
            n = esc(&inst.name),
            nl = esc(&inst.name).to_lowercase(),
            ci = inst.color,
            cr = inst.created,
            v = vault_n,
            s = sites_n,
            ikey = icon("key", 13),
            iglobe = icon("globe", 13),
            jar = jar_svg(c, 34),
            ipencil = icon("pencil", 12),
            iplay = icon("play", 11),
            ago = if inst.created > 0 { format!("created {}", ago(inst.created)) } else { "from an earlier brew".into() },
        ));

        // the edit panel template for this instance (filled into #panel)
        cards.push_str(&format!(
            r#"<template class="ptpl" data-for="{n}">
  <div class="ph">
    <div class="glyph" id="p-glyph">{jar}</div>
    <div><div class="tt">{n}</div><div class="st">jar · color {ci}</div></div>
    <button class="pclose" id="p-close" type="button" title="Close (Esc)" aria-label="Close panel">{ix}</button>
  </div>
  <div class="pbody">
    <div class="field">
      <label>Name</label>
      <input type="text" id="p-name" value="{n}" maxlength="40" spellcheck="false" autocomplete="off"/>
      <div class="tip">Letters, digits, - and _ · up to 40 · renaming moves the exe, its data folder & registry entry.</div>
    </div>
    <div class="field">
      <label>Jar color</label>
      <div class="swatches">{sw}</div>
      <div class="tip">The exe's Windows icon is re-stamped to the jar color you pick.</div>
    </div>
    <div class="danger">
      <button class="btn" id="p-del">{itrash}Delete this browser…</button>
    </div>
  </div>
  <div class="psave">
    <button class="btn ghost" id="p-cancel">Cancel</button>
    <button class="btn save" id="p-save">Save changes</button>
  </div>
</template>"#,
            n = esc(&inst.name),
            ci = inst.color,
            jar = jar_svg(c, 30),
            ix = icon("x", 14),
            itrash = icon("trash", 14),
            sw = swatches,
        ));
    }
    if cards.is_empty() {
        cards = r#"<div class="empty">
  <div class="jar">JAREMPTY</div>
  <h3>Your cellar is empty</h3>
  <p>Brew your first jar — one click, its own name, its own color, its own life.</p>
</div>"#
            .replace("JAREMPTY", &jar_svg(accent, 64))
            .to_string();
    }

    let body = format!(
        r#"<div class="bgfx"></div>
<div id="cap" class="drag">
  <div id="capbrand" class="drag">{capjar}<span>JarBrowser</span></div>
  <div id="capfill" class="drag"></div>
  <div id="wctl">
    <button class="wbtn" id="wmin" type="button" title="Minimize" aria-label="Minimize">{imin}</button>
    <button class="wbtn" id="wmax" type="button" title="Maximize" aria-label="Maximize">{imax}{irestore}</button>
    <button class="wbtn wclose" id="wclose" type="button" title="Close" aria-label="Close window">{iclose}</button>
  </div>
</div>
<div class="wrap">
  <header>
    {jar}
    <div class="titles">
      <h1>JarBrowser <span class="tag">the cellar</span></h1>
      <div class="sub">{n} isolated browser{npl} — each with its own cookies &amp; passwords</div>
    </div>
    <div class="grow"></div>
    <button class="btn create" data-cmd="create" id="create-btn">{iplus} New jar</button>
  </header>
  <nav class="sections" id="secnav">
    <button data-sec="jars" class="on">{ibrowser} Jars</button>
    <button data-sec="vpn">{ibolt} VPN</button>
    <button data-sec="settings">{ishield} Settings</button>
  </nav>
  <div id="sec-jars">
  <div class="search">
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <input id="q" type="text" placeholder="Search your jars…" autocomplete="off" aria-label="Search your jars"/>
  </div>
  <div class="shelf-title"><h2>Your jars</h2><span class="cnt">{n} total</span></div>
  <div class="grid">{cards}</div>
  <div class="foot">double-click a jar to open it · data root <code>{root}</code></div>
  </div>
  <div id="sec-vpn" class="secload" data-page="vpn" style="display:none"><div class="secl-spin">{ispin}</div><div>Preparing the VPN section…</div></div>
  <div id="sec-settings" class="secload" data-page="settings" style="display:none"><div class="secl-spin">{ispin}</div><div>Preparing settings…</div></div>
</div>
<div id="veil"></div>
<aside id="panel" role="dialog" aria-modal="true" aria-label="Edit jar" aria-hidden="true" inert></aside>"#,
        jar = launcher_logo_img(56),
        capjar = launcher_logo_img(22),
        imin = icon("min", 14),
        imax = icon("max", 13),
        irestore = icon("restore", 13),
        iclose = icon("close", 14),
        iplus = icon("plus", 15),
        ibolt = icon("bolt", 15),
        ibrowser = icon("browser", 15),
        ishield = icon("shield", 15),
        ispin = icon("spinner", 16),
        n = instances.len(),
        npl = if instances.len() == 1 { "" } else { "s" },
        root = esc(app.root.to_string_lossy().as_ref()),
        cards = cards,
    );

    let page = shell_dark("JarBrowser", accent, &extra);
    format!(
        r#"{page}{body}<script>
{ident}
JarBrowser.bind(document);

// ---------------- section nav ----------------
document.getElementById('secnav').addEventListener('click', function (e) {{
  var b = e.target.closest ? e.target.closest('[data-sec]') : null;
  if (!b) return;
  var sec = b.getAttribute('data-sec');
  document.querySelectorAll('#secnav button').forEach(function (x) {{ x.classList.toggle('on', x === b); }});
  document.getElementById('sec-jars').style.display = sec === 'jars' ? '' : 'none';
  document.getElementById('sec-vpn').style.display = sec === 'vpn' ? '' : 'none';
  document.getElementById('sec-settings').style.display = sec === 'settings' ? '' : 'none';
  var host = document.getElementById('sec-' + sec);
  if (host && host.classList.contains('secload') && !host.dataset.loaded) {{
    host.dataset.loaded = '1';
    JarBrowser.send({{ cmd: 'secload', page: host.getAttribute('data-page') }});
  }}
}});

// ---------------- search ----------------
document.getElementById('q').addEventListener('input', function () {{
  var v = this.value.toLowerCase(), shown = 0;
  document.querySelectorAll('.card').forEach(function (c) {{
    var hit = (c.getAttribute('data-search')||'').indexOf(v) !== -1;
    c.style.display = hit ? '' : 'none'; if (hit) shown++;
  }});
  document.querySelector('.cnt').textContent = shown + ' of ' +
    document.querySelectorAll('.card').length + ' jars';
}});

// ---------------- dblclick = launch ----------------
document.addEventListener('dblclick', function (e) {{
  var card = e.target.closest ? e.target.closest('.card') : null;
  if (!card || card.classList.contains('empty')) return;
  // double-clicking the Edit/Launch BUTTONS must not fire launch again
  if (e.target.closest && e.target.closest('button')) return;
  JarBrowser.send({{ cmd: 'launch', name: card.getAttribute('data-name') }});
}});

// ---------------- the EDIT panel ----------------
var panel = document.getElementById('panel'), veil = document.getElementById('veil');
var cur = null, curColor = 0, origName = '', lastEdit = null;
var PALETTE = [{palette_hex}];
function openPanel(name) {{
  var tpl = document.querySelector('.ptpl[data-for="' + CSS.escape(name) + '"]');
  if (!tpl) return;
  lastEdit = document.activeElement;
  panel.innerHTML = tpl.innerHTML;
  cur = name; origName = name;
  var card = document.querySelector('.card[data-name="' + CSS.escape(name) + '"]');
  curColor = card ? card.getAttribute('data-color') * 1 : 0;
  // --PC drives the panel glyph gradient + the name field's focus ring; it
  // was never set anywhere, so both declarations were invalid at computed
  // value time and the panel rendered unstyled
  panel.style.setProperty('--PC', PALETTE[curColor] || '#FFB020');
  panel.classList.add('on'); veil.classList.add('on');
  panel.setAttribute('aria-hidden', 'false');
  // a dialog that is only translated off-screen stays in the tab order (a
  // keyboard user could Tab into it and press Enter on an invisible
  // "Delete this browser…"); `inert` takes it out of the order and the
  // a11y tree while it is closed
  panel.inert = false;
  setTimeout(function () {{ var i = document.getElementById('p-name'); if (i) i.focus(); }}, 240);
}}
function closePanel() {{
  panel.classList.remove('on'); veil.classList.remove('on');
  panel.setAttribute('aria-hidden', 'true');
  panel.inert = true;
  cur = null;
  // hand focus back to the control that opened the panel
  if (lastEdit && document.body.contains(lastEdit)) {{ try {{ lastEdit.focus(); }} catch (e) {{}} }}
  lastEdit = null;
}}
document.addEventListener('click', function (e) {{
  var edit = e.target.closest ? e.target.closest('[data-edit]') : null;
  if (edit) {{ openPanel(edit.getAttribute('data-edit')); return; }}
}});
veil.addEventListener('click', closePanel);
document.addEventListener('keydown', function (e) {{
  if (e.key === 'Escape' && cur) closePanel();
}});

// panel-internal events (delegated, panel content is re-rendered).
// closest(), not e.target.id: the close/delete buttons carry SVG icons —
// a click on the icon lands on the <svg>, and id-matching silently no-oped.
panel.addEventListener('click', function (e) {{
  var hit = function (sel) {{ return e.target.closest ? e.target.closest(sel) : null; }};
  if (hit('#p-close') || hit('#p-cancel')) {{ closePanel(); return; }}
  var sw = hit('.sw');
  if (sw) {{
    document.querySelectorAll('.sw').forEach(function (s) {{ s.classList.remove('on'); s.setAttribute('aria-pressed','false'); }});
    sw.classList.add('on');
    sw.setAttribute('aria-pressed','true');
    curColor = sw.getAttribute('data-color') * 1;
    // live preview: the header glyph follows the picked color
    panel.style.setProperty('--PC', PALETTE[curColor] || '#FFB020');
    var g = document.getElementById('p-glyph');
    if (g) {{ g.style.borderColor = PALETTE[curColor]; }}
    return;
  }}
  if (hit('#p-del')) {{
    if (confirm('Delete "' + cur + '"?\n\nThis removes the exe AND its whole data folder. No undo.')) {{
      JarBrowser.send({{ cmd: 'delete', name: cur }});
      closePanel();
    }}
    return;
  }}
  if (hit('#p-save')) {{
    var want = (document.getElementById('p-name').value || '').trim();
    var origCard = document.querySelector('.card[data-name="' + CSS.escape(origName) + '"]');
    var origColor = origCard ? origCard.getAttribute('data-color') * 1 : curColor;
    if (want !== origName && !/^[A-Za-z0-9_-]+$/.test(want)) {{
      JarBrowser.toast('Name: letters, digits, - and _ only', false); return;
    }}
    if (want === origName && curColor === origColor) {{ closePanel(); return; }}
    // ONE message: Rust renames first and recolors the FINAL name. The old
    // two-message dance (rename, then setcolor with the new name) lost the
    // color change whenever the rename was rejected.
    var msg = {{ cmd: 'editjar', name: origName, newname: want }};
    if (curColor !== origColor) msg.color = curColor;
    JarBrowser.send(msg);
    closePanel();
    return;
  }}
}});
panel.addEventListener('keydown', function (e) {{
  if (e.key === 'Enter' && e.target.id === 'p-name') {{ e.preventDefault();
    document.getElementById('p-save').click(); }}
  // focus trap: Tab must not walk out of an aria-modal dialog into the page
  if (e.key === 'Tab') {{
    var f = panel.querySelectorAll('button, input, [tabindex]:not([tabindex="-1"])');
    var vis = [];
    for (var i = 0; i < f.length; i++) if (!f[i].disabled && f[i].offsetParent !== null) vis.push(f[i]);
    if (!vis.length) return;
    var first = vis[0], last = vis[vis.length - 1];
    if (e.shiftKey && document.activeElement === first) {{ e.preventDefault(); last.focus(); }}
    else if (!e.shiftKey && document.activeElement === last) {{ e.preventDefault(); first.focus(); }}
  }}
}});

// ---------------- the frameless window ----------------
document.addEventListener('mousedown', function (e) {{
  if (e.button !== 0) return;
  var d = e.target.closest ? e.target.closest('.drag') : null;
  if (!d) return;
  if (e.target.closest('button, input, a, .card')) return;
  e.preventDefault();
  JarBrowser.send({{ cmd: 'windrag' }});
}});
document.addEventListener('dblclick', function (e) {{
  var d = e.target.closest ? e.target.closest('.drag') : null;
  if (!d || e.target.closest('button, input, a, .card')) return;
  JarBrowser.send({{ cmd: 'winmax' }});
}});
document.getElementById('wctl').addEventListener('click', function (e) {{
  var b = e.target.closest ? e.target.closest('button') : null;
  if (!b) return;
  if (b.id === 'wmin') JarBrowser.send({{ cmd: 'winmin' }});
  else if (b.id === 'wmax') JarBrowser.send({{ cmd: 'winmax' }});
  else if (b.id === 'wclose') JarBrowser.send({{ cmd: 'winclose' }});
}});
window.JarChrome = {{ setWin: function (max) {{
  var b = document.getElementById('wmax'); if (b) b.classList.toggle('on', !!max);
}} }};

// ---------------- create busy-state ----------------
// Rust answers with a "create-done" toast; the busy state stays until then
// (the 4s fallback only guards a lost answer, e.g. after a reload).
document.addEventListener('click', function (e) {{
  var el = e.target.closest ? e.target.closest('[data-cmd="create"]') : null;
  if (el && !el.classList.contains('busy')) {{
    el.classList.add('busy');
    el.dataset.old = el.innerHTML;
    el.innerHTML = '<svg class="ic jbspin" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 3a9 9 0 1 0 9 9"/></svg> sealing a fresh jar…';
    setTimeout(function () {{
      if (document.body.contains(el)) {{ el.classList.remove('busy'); el.innerHTML = el.dataset.old; }}
    }}, 30000);
  }}
}});
// a fresh jar lands: clear the busy state (the toast + pulse say the rest)
document.addEventListener('create-done', function () {{
  var el = document.querySelector('[data-cmd="create"].busy');
  if (el) {{ el.classList.remove('busy'); el.innerHTML = el.dataset.old; }}
}});
// the reload after "create done" embeds window.__jarbFresh in this document
// (Rust-side evals fired after load_html died with the previous document —
// the celebration used to vanish along with the busy button reset). Runs
// slightly deferred so the grid has rendered.
setTimeout(function () {{
  if (window.__jarbToast) {{
    // same reason as __jarbFresh: a toast evaluated right after load_html
    // lands on the OLD document, so Rust embeds it here instead. Without it
    // every rename / recolor / delete confirmation (and every error) was
    // silently lost.
    JarBrowser.toast(window.__jarbToast.msg, window.__jarbToast.ok);
    window.__jarbToast = null;
  }}
  if (!window.__jarbFresh) return;
  var name = window.__jarbFresh;
  var card = null;
  try {{ card = document.querySelector('.card[data-name="' + CSS.escape(name) + '"]'); }} catch (e) {{}}
  if (card) {{
    card.classList.add('fresh');
    setTimeout(function () {{ card.classList.remove('fresh'); }}, 6000);
  }}
  var busy = document.querySelector('[data-cmd="create"].busy');
  if (busy) {{ busy.classList.remove('busy'); busy.innerHTML = busy.dataset.old; }}
  JarBrowser.toast('Jar "' + name + '" is ready — double-click it to launch', true);
  document.dispatchEvent(new Event('create-done'));
}}, 250);
</script></body></html>"#,
        page = page,
        body = body,
        ident = identity_js(app),
        palette_hex = jbl::PALETTE
            .iter()
            .map(|c| format!("'{}'", c))
            .collect::<Vec<_>>()
            .join(","),
    )
}

// ================================================================ CHROME

/// The browser window's top strip: tab strip + toolbar with address bar.
/// Rendered in a webview that spans the top CHROME_H logical pixels.
/// The VPN panel is a separate webview docked to the BOTTOM of the window
/// (`--dock`), toggled by the toolbar bolt — it is NOT a tab, so the web
/// never loses its place. See `vpn_page`.
pub fn chrome_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let a_ring = rgba_of(accent, 0.22);
    let a_soft = rgba_of(accent, 0.13);
    let extra = format!(
        r#"
 html,body {{ height:100%; overflow:hidden; }}
 #jbc {{ position:fixed; inset:0; display:flex; flex-direction:column;
   background:
     radial-gradient(520px 180px at 8% -30%, {a_soft}, transparent 70%),
     radial-gradient(620px 220px at 96% -40%, rgba(92,120,170,.16), transparent 70%),
     linear-gradient(180deg,#0d121a 0%, #101722 100%);
   font-size:13px; }}
 /* ---------- the caption row: brand · tabs · + · drag · window controls ---------- */
 #tabsrow {{ display:flex; align-items:flex-end; gap:6px; height:44px; padding:6px 6px 0 10px; }}
 #brand {{ display:flex; align-items:center; gap:8px; height:32px; padding:0 10px 0 4px; flex-shrink:0;
   color:#9aa7bb; font-weight:640; font-size:12px; letter-spacing:.01em; user-select:none;
   border-radius:10px; transition:background .15s, color .15s; }}
 #brand:hover {{ background:rgba(255,255,255,.04); color:#dbe4ee; }}
 #brand span {{ max-width:120px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
 .drag {{ cursor:default; }}
 #dragfill {{ flex:1 1 24px; min-width:16px; height:32px; }}
 /* tab strip (scrolls when tabs overflow — they used to vanish off-edge) */
 #tabs {{ display:flex; align-items:flex-end; gap:5px; min-width:0; flex:0 1 auto; overflow-x:auto;
   overflow-y:hidden; scrollbar-width:none; }}
 /* NO scrollbar under the strip: Chromium ignores ::-webkit-scrollbar the
    moment scrollbar-width/scrollbar-color are set, so `scrollbar-width:thin`
    drew a real bar right under the + button. Tabs still scroll with the
    wheel / a trackpad (see the wheel handler) — they just never show a bar. */
 #tabs::-webkit-scrollbar {{ width:0; height:0; display:none; }}
 /* hand cursor on every clickable control */
 button, .abtn, .btn, .sw, .chip, .pclose, [data-cmd], [data-edit], [data-x],
 [data-i], [data-name], .tab .x, #newtab, .wbtn {{ cursor:pointer; }}
 .tab {{ display:flex; align-items:center; gap:8px; height:34px; flex:0 1 214px; min-width:92px;
   padding:0 5px 0 10px; border-radius:13px 13px 0 0; color:#8492a8; position:relative;
   background:linear-gradient(180deg, rgba(255,255,255,.035), rgba(255,255,255,.012));
   border:1px solid rgba(255,255,255,.045); border-bottom:none;
   cursor:pointer; user-select:none;
   transition:background .18s cubic-bezier(.2,.8,.3,1), color .18s, transform .18s cubic-bezier(.2,.8,.3,1),
     border-color .18s, box-shadow .18s; }}
 .tab:hover {{ background:linear-gradient(180deg, rgba(255,255,255,.07), rgba(255,255,255,.03));
   color:#b4c0d2; transform:translateY(-1px); }}
 .tab.on {{ background:linear-gradient(180deg,#1d2738,#182131); color:#eef3f9; font-weight:600;
   border-color:rgba(255,255,255,.09);
   box-shadow:0 -1px 0 rgba(255,255,255,.04) inset, 0 -10px 26px -18px {a_ring}; transform:none; }}
 .tab.on::after {{ content:''; position:absolute; left:12px; right:12px; bottom:0; height:2px;
   border-radius:2px 2px 0 0; background:linear-gradient(90deg, transparent, var(--jb), transparent);
   opacity:.9; }}
 .tab .fav {{ width:16px; height:16px; border-radius:5px; background:#2a3446; opacity:.95;
   color:#fff; font-size:9px; font-weight:800; display:flex; align-items:center; justify-content:center;
   flex-shrink:0; overflow:hidden; }}
 .tab .fav.has {{ background:transparent; border-radius:4px; }}
 .tab .fav img {{ width:16px; height:16px; object-fit:contain; display:block; }}
 .tab:focus-visible {{ outline:2px solid var(--jb); outline-offset:-2px; }}
 .tab .x:focus-visible {{ outline:2px solid var(--jb); outline-offset:1px; }}
 .tab .t {{ flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:12.2px; }}
 .tab .x {{ width:20px; height:20px; border-radius:7px; border:none; background:transparent;
   color:#7e8ba0; flex-shrink:0; display:none; padding:0;
   /* display:none -> display:flex (was block): switching to block killed the
      flex centering, so the hover square sat off-center with the X top-left */
   align-items:center; justify-content:center; font:inherit;
   transition:background .13s, color .13s, transform .12s; }}
 .tab .x svg {{ display:block; }}
 .tab:hover .x, .tab.on .x, .tab:focus-within .x {{ display:flex; }}
 .tab .x:hover {{ background:#313b4e; color:#e4ebf3; }}
 .tab .x:active {{ transform:scale(.84); }}
 /* ---------- loading: a spinner in the tab + a shimmer bar under the strip ---------- */
 .tab.loading .fav {{ background:transparent !important; position:relative; }}
 .tab.loading .fav > * , .tab.loading .fav {{ color:transparent; }}
 .tab.loading .fav img {{ opacity:0; }}
 .tab.loading .fav::after {{
   content:''; position:absolute; inset:1px; border-radius:50%;
   border:2px solid rgba(255,255,255,.16); border-top-color:var(--jb);
   animation:jbspin .7s linear infinite;
 }}
 @keyframes jbspin {{ to {{ transform:rotate(360deg); }} }}
 #jload {{ position:absolute; left:0; right:0; bottom:0; height:2px; overflow:hidden;
   pointer-events:none; opacity:0; transition:opacity .25s; z-index:5; }}
 #jload.on {{ opacity:1; }}
 #jload::before {{ content:''; position:absolute; top:0; bottom:0; width:38%;
   background:linear-gradient(90deg, transparent, var(--jb), transparent);
   animation:jbload 1.05s cubic-bezier(.4,0,.2,1) infinite; }}
 @keyframes jbload {{ from {{ left:-40%; }} to {{ left:100%; }} }}
 #fav .ic-star {{ transition:transform .18s cubic-bezier(.2,1.6,.4,1); }}
 #fav.on {{ color:var(--jb); }}
 #fav.on .ic-star {{ fill:currentColor; }}
 #fav:active .ic-star {{ transform:scale(.8); }}
 #newtab {{ width:30px; height:30px; border-radius:10px; text-align:center; margin-bottom:2px;
   display:flex; align-items:center; justify-content:center; align-self:flex-end; flex-shrink:0;
   color:#8492a8; background:transparent; border:none; font:inherit; cursor:pointer;
   transition:background .16s, color .16s, transform .14s cubic-bezier(.2,1.4,.4,1); }}
 #newtab:hover {{ background:rgba(255,255,255,.07); color:#eef3f9; transform:scale(1.08); }}
 #newtab:active {{ transform:scale(.9); }}
 /* ---------- window controls (the window is frameless) ---------- */
 #wctl {{ display:flex; align-items:flex-end; gap:2px; flex-shrink:0; margin-bottom:2px; }}
 .wbtn {{ width:42px; height:30px; border-radius:9px; border:none; background:transparent; color:#9aa7bb;
   display:flex; align-items:center; justify-content:center; padding:0;
   transition:background .14s, color .14s, transform .12s; }}
 .wbtn:hover {{ background:rgba(255,255,255,.08); color:#f2f6fb; }}
 .wbtn:active {{ transform:scale(.9); }}
 .wbtn.wclose:hover {{ background:#d8433f; color:#fff; }}
 #wmax .ic-restore {{ display:none; }}
 #wmax.on .ic-restore {{ display:block; }}
 #wmax.on .ic-max {{ display:none; }}
  /* ---------- toolbar: liquid glass ---------- */
  #bar {{ display:flex; align-items:center; gap:5px; padding:7px 10px 8px; flex:1;
   background:rgba(20,27,40,.86);
   -webkit-backdrop-filter:blur(16px) saturate(1.3); backdrop-filter:blur(16px) saturate(1.3);
   box-shadow:0 1px 0 #0a0d13, 0 6px 20px -12px rgba(0,0,0,.6), 0 1px 0 rgba(255,255,255,.04) inset; }}
 .nav {{ width:34px; height:34px; border-radius:11px; border:none; background:transparent;
   transition:background .16s, transform .14s cubic-bezier(.2,1.4,.4,1), color .16s;
   display:flex; align-items:center; justify-content:center; color:#8b98ab; font-size:16px; }}
 .nav:hover {{ background:rgba(255,255,255,.07); color:#eef3f9; transform:scale(1.06); }}
 .nav:active {{ transform:scale(.9); }}
 #omni {{ flex:1; display:flex; align-items:center; gap:9px; height:38px;
   background:rgba(9,13,20,.72); border-radius:999px; padding:0 6px 0 16px;
   border:1.5px solid rgba(255,255,255,.06); position:relative;
   transition:background .18s, border-color .18s, box-shadow .28s, transform .18s; }}
 #omni:focus-within {{ background:#0a0e15; border-color:var(--jb); transform:translateY(-1px);
   box-shadow:0 0 0 4px {a_ring}, 0 10px 28px -14px {a_ring}; }}
 #omni svg {{ color:#5d6980; flex-shrink:0; transition:color .18s; }}
 #omni:focus-within svg {{ color:var(--jb); }}
 #url {{ flex:1; min-width:0; border:none; outline:none; background:transparent;
   font:inherit; font-size:13.5px; color:#eef3f9; }}
 #url::placeholder {{ color:#566070; }}
 .act {{ width:34px; height:34px; border-radius:11px; border:none; background:transparent;
   display:flex; align-items:center; justify-content:center; color:#8b98ab; font-size:15px;
   transition:background .16s, color .16s, transform .14s cubic-bezier(.2,1.4,.4,1); }}
 .act:hover {{ background:rgba(255,255,255,.07); color:#eef3f9; transform:scale(1.06); }}
 .act:active {{ transform:scale(.9); }}
 .act.on {{ background:var(--jb); color:#0c0f14; }}
 "#,
        a_ring = a_ring,
        a_soft = a_soft,
    );

    format!(
        r#"{shell}<div id="jbc">
  <div id="tabsrow">
    <div id="brand" class="drag" title="Drag to move · double-click to maximize">{jar}<span>{name}</span></div>
    <div id="tabs"></div>
    <button id="newtab" type="button" title="New tab (Ctrl+T)" aria-label="New tab"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg></button>
    <div id="dragfill" class="drag"></div>
    <div id="wctl">
      <button class="wbtn" id="wmin" type="button" title="Minimize" aria-label="Minimize">{imin}</button>
      <button class="wbtn" id="wmax" type="button" title="Maximize" aria-label="Maximize">{imax}{irestore}</button>
      <button class="wbtn wclose" id="wclose" type="button" title="Close" aria-label="Close window">{iclose}</button>
    </div>
  </div>
  <div id="bar">
    <button class="nav" id="back" title="Back (Alt+←)">{iback}</button>
    <button class="nav" id="fwd" title="Forward (Alt+→)">{ifwd}</button>
    <button class="nav" id="reload" title="Reload (Ctrl+R)">{ireload}</button>
    <div id="omni">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
      <input id="url" placeholder="Search or enter address" spellcheck="false" autocomplete="off"/>
    </div>
    <button class="act" id="vpn" title="VPN panel (Ctrl+P)">{ivpn}</button>
    <button class="act" id="fav" title="Add to favorites (Ctrl+D)" aria-label="Add to favorites" aria-pressed="false">{istar}</button>
    <button class="act" id="history" title="History (Ctrl+H)">{ihist}</button>
    <button class="act" id="vault" title="Passwords (Ctrl+J)">{ivault}</button>
    <button class="act" id="settings" title="Settings" aria-label="Settings">{igear}</button>
  </div>
  <div id="jload" aria-hidden="true"></div>
</div>
<script>
{ident}
JarBrowser.bind(document);
var TABS=[], ACTIVE=0, FAV={{}};
// ---- omnibox suggestions state (the dropdown itself renders in the ACTIVE
// TAB webview — the chrome strip is only 96px tall and clips; the overlay
// lives at the top of the page area, right under the omnibox) ----
var SUG=[], SUG_SEL=-1, sugTimer=null;
function el(i){{ return document.getElementById(i); }}
function esc(s){{ return String(s==null?'':s).replace(/[&<>"]/g,function(c){{return {{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}}[c];}}); }}
function hostOf(u){{ try{{ return new URL(u).hostname.replace(/^www\./,''); }}catch(e){{ return ''; }} }}
function letter(u){{ var h=hostOf(u); return ((h[0]||'+').toUpperCase()); }}
// stable per-host hue so every site keeps its own tab color
function hue(u){{
  var h=0, s=hostOf(u) || String(u||'');
  for (var i=0;i<s.length;i++) h=(h*31+s.charCodeAt(i))%360;
  return h;
}}
function closeSug(){{
  // the debounce timer must die with the dropdown: Escape/Enter inside the
  // 160 ms window used to let the timer fire afterwards and re-open the
  // overlay on top of the page the user just navigated to
  if (sugTimer) {{ clearTimeout(sugTimer); sugTimer = null; }}
  SUG=[]; SUG_SEL=-1;
  JarBrowser.send({{cmd:'sugclose'}});
}}
function render(){{
  var box = el('tabs');
  // PATCH the existing nodes instead of innerHTML='': a rebuild that lands
  // between mousedown and mouseup destroys the target, so the click is
  // swallowed and the user has to press the tab twice.
  for (var i=0;i<TABS.length;i++){{
    var t=TABS[i], d=box.querySelectorAll('.tab')[i];
    if(!d){{
      d=document.createElement('div');
      d.className='tab';
      d.setAttribute('role','tab');
      d.setAttribute('tabindex','0');
      d.innerHTML='<span class="fav"></span><span class="t"></span>'+
        '<button class="x" type="button" title="Close tab (Ctrl+W)" aria-label="Close tab">'+
        '<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg></button>';
      var nt0=el('newtab');
      // the + button now lives outside the strip (it must stay visible and
      // must never have a scrollbar under it) — insertBefore would throw
      if (nt0 && nt0.parentNode===box) box.insertBefore(d, nt0); else box.appendChild(d);
    }}
    d.setAttribute('data-i', i);
    d.classList.toggle('on', i===ACTIVE);
    d.classList.toggle('loading', !!t.loading);
    d.setAttribute('aria-selected', i===ACTIVE ? 'true' : 'false');
    d.setAttribute('aria-busy', t.loading ? 'true' : 'false');
    var title = t.title || 'New Tab';
    var fav = d.querySelector('.fav'), tt = d.querySelector('.t'), x = d.querySelector('.x');
    if (tt.textContent !== title) tt.textContent = title;
    // real site logo when Rust fetched one, letter tile otherwise
    var h = hostOf(t.url), f = FAV[h];
    if (f) {{
      if (fav.dataset.f !== f) {{
        fav.dataset.f = f;
        fav.innerHTML = '<img alt="" src="' + f + '">';
        fav.classList.add('has');
        fav.style.background = 'transparent';
      }}
    }} else {{
      var L = letter(t.url);
      if (fav.dataset.f !== '' || !fav.classList.contains('has') === false) {{
        fav.dataset.f = '';
        fav.textContent = L;
        fav.classList.remove('has');
      }} else if (fav.textContent !== L) {{ fav.textContent = L; }}
      fav.style.background = 'hsl('+hue(t.url)+',48%,40%)';
    }}
    x.setAttribute('data-x', i);
    d.title = t.url ? (title + ' — ' + t.url) : title;
  }}
  var extra = box.querySelectorAll('.tab');
  for (var j=extra.length-1; j>=TABS.length; j--) box.removeChild(extra[j]);
  if (!el('newtab')){{
    var nt=document.createElement('button'); nt.id='newtab'; nt.type='button';
    nt.title='New tab (Ctrl+T)'; nt.setAttribute('aria-label','New tab');
    nt.innerHTML='<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>';
    var row=el('tabsrow'), fill=el('dragfill');
    if (row && fill) row.insertBefore(nt, fill); else box.appendChild(nt);
  }}
  if (document.activeElement !== el('url') && TABS[ACTIVE]) {{ el('url').value = TABS[ACTIVE].url || ''; }}
  // toolbar state that follows the ACTIVE tab: the favorites star and the
  // loading bar
  var act = TABS[ACTIVE] || {{}};
  var fb = el('fav');
  if (fb) {{
    var on = !!act.fav;
    fb.classList.toggle('on', on);
    fb.setAttribute('aria-pressed', on ? 'true' : 'false');
    fb.title = on ? 'Remove from favorites (Ctrl+D)' : 'Add to favorites (Ctrl+D)';
  }}
  var lb = el('jload');
  if (lb) lb.classList.toggle('on', !!act.loading);
}}
// keyboard: a focused tab switches with Enter/Space, closes with Delete
document.getElementById('tabs').addEventListener('keydown', function(e){{
  var tab = e.target.closest ? e.target.closest('.tab') : null;
  if (!tab || e.target.classList.contains('x')) return;
  if (e.key === 'Enter' || e.key === ' ') {{
    e.preventDefault();
    JarBrowser.send({{cmd:'switchtab', idx:+tab.getAttribute('data-i')}});
  }} else if (e.key === 'Delete') {{
    e.preventDefault();
    JarBrowser.send({{cmd:'closetab', idx:+tab.getAttribute('data-i')}});
  }}
}});
JarChrome = {{
  setTabs: function (t,a) {{ TABS=t||[]; ACTIVE=a||0; render(); }},
  focusOmni: function () {{ var u=el('url'); u.focus(); u.select(); }},
  setVpn: function (on) {{ el('vpn').classList.toggle('on', !!on); }},
  // window maximize state (the caption button swaps to "restore")
  setWin: function (max) {{ var b=el('wmax'); if (b) b.classList.toggle('on', !!max); }},
  // a real site favicon arrived (data URI)
  setFav: function (host, data) {{ if (!host || !data) return; FAV[host] = data; render(); }},
  // Rust replies with (q, items of t/u/k) — mirror for keyboard fill; the
  // dropdown DOM itself is rendered by Rust into the active tab webview.
  setSuggest: function (q, items) {{
    if (el('url').value !== q) return; // stale reply: the user kept typing
    SUG = items || []; SUG_SEL = -1;
  }}
}};
// ---- the frameless window: drag / maximize / caption buttons ----
document.addEventListener('mousedown', function (e) {{
  if (e.button !== 0) return;
  var d = e.target.closest ? e.target.closest('.drag') : null;
  if (!d) return;
  // never hijack a control that happens to sit inside the drag area
  if (e.target.closest('button, .tab, input, a')) return;
  e.preventDefault();
  JarBrowser.send({{cmd:'windrag'}});
}});
document.addEventListener('dblclick', function (e) {{
  var d = e.target.closest ? e.target.closest('.drag') : null;
  if (!d || e.target.closest('button, .tab, input, a')) return;
  JarBrowser.send({{cmd:'winmax'}});
}});
document.addEventListener('click', function (e) {{
  var x = e.target.closest ? e.target.closest('[data-x]') : null;
  if (x) {{ JarBrowser.send({{cmd:'closetab', idx:+x.getAttribute('data-x')}}); return; }}
  var tab = e.target.closest ? e.target.closest('.tab') : null;
  if (tab) {{ JarBrowser.send({{cmd:'switchtab', idx:+tab.getAttribute('data-i')}}); return; }}
  // resolve the BUTTON, not e.target: the toolbar controls carry inline SVG
  // icons and clicks land on the <svg>/<path> — id-matching the raw target
  // made those clicks dead (the exact closest()-vs-id bug class the panel
  // already fixed).
  var b = e.target.closest ? e.target.closest('button') : null;
  var id = b ? (b.id || '') : '';
  if (id==='newtab') {{ JarBrowser.send({{cmd:'newtab'}}); return; }}
  if (id==='back') {{ JarBrowser.send({{cmd:'back'}}); return; }}
  if (id==='fwd') {{ JarBrowser.send({{cmd:'forward'}}); return; }}
  if (id==='reload') {{ JarBrowser.send({{cmd:'reload'}}); return; }}
  if (id==='vault') {{ JarBrowser.send({{cmd:'vault'}}); return; }}
  if (id==='history') {{ JarBrowser.send({{cmd:'history'}}); return; }}
  if (id==='vpn') {{ JarBrowser.send({{cmd:'vpntoggle'}}); return; }}
  if (id==='fav') {{ JarBrowser.send({{cmd:'favtoggle'}}); return; }}
  if (id==='settings') {{ JarBrowser.send({{cmd:'settings'}}); return; }}
  if (id==='wmin') {{ JarBrowser.send({{cmd:'winmin'}}); return; }}
  if (id==='wmax') {{ JarBrowser.send({{cmd:'winmax'}}); return; }}
  if (id==='wclose') {{ JarBrowser.send({{cmd:'winclose'}}); return; }}
}});
// middle click on a tab closes it (Chrome muscle memory)
document.addEventListener('mouseup', function (e) {{
  if (e.button !== 1) return;
  var tab = e.target.closest ? e.target.closest('.tab') : null;
  if (tab) {{
    e.preventDefault();
    JarBrowser.send({{cmd:'closetab', idx:+tab.getAttribute('data-i')}});
  }}
}});
// auxclick can still fire for middle clicks; swallow the default autoscroll
document.addEventListener('auxclick', function (e) {{
  if (e.button === 1) e.preventDefault();
}});
function go(){{ var v=el('url').value; if(v&&v.trim()) JarBrowser.send({{cmd:'navigate', v:v}}); el('url').blur(); closeSug(); }}
el('url').addEventListener('keydown', function(e){{
  // ---- suggestion keyboard navigation (Chrome-style) ----
  if (SUG.length && (e.key==='ArrowDown' || e.key==='ArrowUp')) {{
    e.preventDefault();
    var d = e.key==='ArrowDown' ? 1 : -1;
    SUG_SEL = (SUG_SEL + d + SUG.length) % SUG.length;
    // a history row must fill its URL (Enter then navigates there); filling
    // the title turned Enter into a web SEARCH for the page title
    this.value = SUG[SUG_SEL].u || SUG[SUG_SEL].t;
    JarBrowser.send({{cmd:'sugsel', sel:SUG_SEL}});
    return;
  }}
  if (e.key==='Enter') {{
    if (SUG_SEL >= 0 && SUG[SUG_SEL]) {{
      e.preventDefault();
      var it = SUG[SUG_SEL];
      JarBrowser.send({{cmd:'navigate', v: it.u || it.t}});
      el('url').blur(); closeSug();
      return;
    }}
    go();
  }}
  if (e.key==='Escape') {{ // restore the real url of the active tab, blur
    e.preventDefault();
    if (TABS[ACTIVE]) el('url').value = TABS[ACTIVE].url || '';
    el('url').blur();
    closeSug();
  }}
}});
// typing in the omnibox asks Rust for suggestions (debounced 160ms — every
// keystroke would flood the engine's API and IPC)
el('url').addEventListener('input', function () {{
  clearTimeout(sugTimer);
  var v = this.value;
  sugTimer = setTimeout(function () {{
    if (v.trim().length >= 2) JarBrowser.send({{cmd:'suggest', q:v}});
    else closeSug();
  }}, 160);
}});
// blur closes the dropdown — delayed: the click on a suggestion in the page
// overlay must win the race (its mousedown preventDefaults focus stealing)
el('url').addEventListener('blur', function () {{
  setTimeout(function () {{ if (document.activeElement !== el('url')) closeSug(); }}, 220);
}});
// dblclick in the omnibox selects the whole thing (Chrome behavior)
el('url').addEventListener('dblclick', function(){{ this.select(); }});
// Enter/Space on any toolbar control triggers it (a11y)
document.addEventListener('keydown', function(e){{
  if (e.key!=='Enter' && e.key!==' ') return;
  var b = e.target.closest ? e.target.closest('button') : null;
  if (b && (b.id==='back'||b.id==='fwd'||b.id==='reload'||b.id==='vault'||b.id==='vpn'||b.id==='fav'||b.id==='history'||b.id==='settings'||b.id==='newtab'||b.id==='wmin'||b.id==='wmax'||b.id==='wclose')) {{
    // preventDefault for BOTH keys: Enter already activates a button
    // natively, so calling click() on top of it fired every toolbar action
    // twice (two history steps, dock open+close, theme toggled back)
    e.preventDefault();
    b.click();
  }}
}});
document.getElementById('tabs').addEventListener('contextmenu', function (e) {{
  var tab = e.target.closest ? e.target.closest('.tab') : null;
  if (tab) {{
    e.preventDefault();
    JarBrowser.send({{cmd:'duptab', idx:+tab.getAttribute('data-i')}});
  }}
}});
// vertical wheel over the tab strip scrolls it horizontally (Chrome behavior
// when tabs overflow — they used to need a horizontal-trackpad gesture)
document.getElementById('tabs').addEventListener('wheel', function (e) {{
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {{
    this.scrollLeft += e.deltaY;
    e.preventDefault();
  }}
}}, {{ passive: false }});
// physical keys (e.code), not characters: a Persian layout must still get
// Ctrl+H / Ctrl+T / Ctrl+W
var HKC = {{KeyT:'t',KeyW:'w',KeyJ:'j',KeyH:'h',KeyP:'p',KeyR:'r',KeyL:'l',KeyD:'d'}};
function hk(e){{
  var code = e.code || '';
  if (HKC[code]) return HKC[code];
  if (code === 'Tab' || e.key === 'Tab') return 'tab';
  if (code === 'ArrowLeft' || e.key === 'ArrowLeft') return 'back';
  if (code === 'ArrowRight' || e.key === 'ArrowRight') return 'fwd';
  var k = (e.key || '').toLowerCase();
  return (k.length === 1 && 'twjhprld'.indexOf(k) >= 0) ? k : null;
}}
window.addEventListener('keydown', function(e){{
  // only a REAL key press (page JS cannot reach this document, but the
  // forwarder in the tab webview can post synthetic events at us)
  if (e.isTrusted === false) return;
  var c=e.ctrlKey||e.metaKey;
  var k = hk(e);
  if (!k) return;
  // never steal a shortcut while the omnibox has the caret (Ctrl+R while
  // typing a URL reloaded the page under the user's hands)
  var tg = e.target || {{}};
  var tag = (tg.tagName || '').toUpperCase();
  if (k !== 'tab' && k !== 'l' && (tag === 'INPUT' || tag === 'TEXTAREA' || tg.isContentEditable)) return;
  if (c && !e.altKey) {{
    if (k==='tab') {{ e.preventDefault(); JarBrowser.send({{cmd:'nexttab', dir:(e.shiftKey?-1:1)}}); return; }}
    if (k==='l') {{ e.preventDefault(); JarChrome.focusOmni(); return; }}
    if (k==='t') {{ e.preventDefault(); JarBrowser.send({{cmd:'newtab'}}); return; }}
    if (k==='w') {{ e.preventDefault(); JarBrowser.send({{cmd:'closetab', idx:ACTIVE}}); return; }}
    if (k==='j') {{ e.preventDefault(); JarBrowser.send({{cmd:'vault'}}); return; }}
    if (k==='h') {{ e.preventDefault(); JarBrowser.send({{cmd:'history'}}); return; }}
    if (k==='p') {{ e.preventDefault(); JarBrowser.send({{cmd:'vpntoggle'}}); return; }}
    if (k==='r') {{ e.preventDefault(); JarBrowser.send({{cmd:'reload'}}); return; }}
    if (k==='d') {{ e.preventDefault(); JarBrowser.send({{cmd:'favtoggle'}}); return; }}
  }} else if (e.altKey && !c) {{
    if (k==='back') {{ e.preventDefault(); JarBrowser.send({{cmd:'back'}}); }}
    else if (k==='fwd') {{ e.preventDefault(); JarBrowser.send({{cmd:'forward'}}); }}
  }}
}});
</script></body></html>"#,
        shell = shell_dark("chrome", accent, &extra),
        ident = identity_js(app),
        jar = jar_svg(accent, 20),
        name = esc(&app.name),
        ivault = icon("key", 15),
        ivpn = icon("bolt", 15),
        istar = icon("star", 15),
        ihist = icon("history", 15),
        iback = icon("back", 16),
        ifwd = icon("fwd", 16),
        ireload = icon("reload", 16),
        igear = icon("gear", 15),
        imin = icon("min", 14),
        imax = icon("max", 13),
        irestore = icon("restore", 13),
        iclose = icon("close", 14),
    )
}

// ================================================================ NEW TAB

/// The start page shown in new tabs: logo, name, search bar, engine chips and
/// the most-visited tiles. Nothing else — the VPN / History / Passwords /
/// Site data / Settings button row (and the stats + path footer under it) was
/// removed; every one of those still lives in the toolbar.
pub fn newtab_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let engine = app.engine();
    let sites = app.sites();
    let favorites = app.favorites();

    // most-visited tiles (this jar only): the sites it actually uses
    let mut top: Vec<&jbl::SiteEntry> = sites.iter().collect();
    top.sort_by(|a, b| b.visits.cmp(&a.visits).then_with(|| b.last.cmp(&a.last)));
    top.truncate(6);
    let mut tiles = String::new();
    for s in &top {
        let letter = s
            .host
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        tiles.push_str(&format!(
            r#"<button class="tile" data-cmd="navigate" data-v="https://{h}" title="{h} — {v} visits">
  <span class="tg">{letter}</span><span class="tt">{h}</span><span class="tv">{v}</span>
</button>"#,
            h = esc(&s.host),
            letter = esc(&letter),
            v = s.visits,
        ));
    }
    let tiles_html = if tiles.is_empty() { String::new() } else {
        format!(r#"<div class="tiles">{tiles}</div>"#, tiles = tiles)
    };

    // favorites: the pages this jar starred, newest first (max 12 here; the
    // full list lives on the Favorites page)
    let mut favs = String::new();
    for f in favorites.iter().take(12) {
        let letter = f
            .host
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        favs.push_str(&format!(
            r#"<button class="tile fav" data-cmd="navigate" data-v="{u}" title="{t} — {u}">
  <span class="tg">{letter}</span><span class="tt">{t}</span><span class="tv">{h}</span>
</button>"#,
            u = esc(&f.url),
            t = esc(&f.title),
            h = esc(&f.host),
            letter = esc(&letter),
        ));
    }
    let favs_html = if favs.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="favhead"><span>Favorites</span><button class="link" data-cmd="favorites">See all ({n})</button></div>
<div class="tiles">{favs}</div>"#,
            favs = favs,
            n = favorites.len()
        )
    };
    let dark = app.theme() == "dark";
    let a_glow = rgba_of(accent, if dark { 0.16 } else { 0.10 });
    let a_glow2 = rgba_of(accent, if dark { 0.10 } else { 0.05 });

    let mut chips = String::new();
    for (k, label, _u) in jbl::ENGINES.iter() {
        let sel = if *k == engine { " on" } else { "" };
        chips.push_str(&format!(
            r#"<button class="eng{sel}" data-cmd="engine" data-engine="{k}">{label}</button>"#
        ));
    }

    let extra = format!(
        r#"
.start {{ min-height:100vh; display:flex; align-items:center; justify-content:center;
  background:radial-gradient(1100px 480px at 50% -8%, {a_glow}, transparent),
             radial-gradient(800px 400px at 8% 100%, {a_glow2}, transparent), var(--bg);
  position:relative; overflow:hidden; }}
.aurora {{ position:fixed; inset:-20%; pointer-events:none; opacity:.55;
  background:
    radial-gradient(42% 36% at 18% 12%, {a_glow2}, transparent 70%),
    radial-gradient(38% 30% at 85% 18%, rgba(56,68,88,.10), transparent 70%),
    radial-gradient(50% 44% at 70% 88%, {a_glow2}, transparent 75%);
  animation:drift 26s ease-in-out infinite alternate; }}
@keyframes drift {{ from {{ transform:translate(0,0) scale(1); }} to {{ transform:translate(2.5%, -1.8%) scale(1.06); }} }}
.inner {{ text-align:center; padding:44px 24px; width:620px; max-width:94vw; position:relative; }}
.logo {{ filter:drop-shadow(0 14px 30px rgba(0,0,0,.25)); }}
h1 {{ margin:16px 0 3px; font-size:29px; }}
.sub {{ color:var(--sub); font-size:.9rem; margin:0 0 28px; }}
.qwrap {{ position:relative; }}
#q {{ width:100%; font:inherit; font-size:16.5px; padding:15px 54px 15px 21px;
  border:2px solid var(--input-line); border-radius:16px; outline:none; background:var(--input-bg);
  transition:border-color .15s, box-shadow .15s, transform .15s;
  box-shadow:0 10px 34px -18px rgba(16,24,40,.25); }}
#q:hover {{ transform:translateY(-1px); }}
#q:focus {{ border-color:var(--jb); box-shadow:0 0 0 4px {a_foc}; }}
.qwrap svg {{ position:absolute; right:19px; top:50%; transform:translateY(-50%); color:#9aa3b2; }}
.engines {{ display:flex; gap:6px; justify-content:center; margin-top:14px; flex-wrap:wrap; }}
.eng {{ padding:6px 15px; border-radius:999px; background:var(--soft); color:var(--sub);
  font-size:12.4px; font-weight:550; border:1px solid transparent; cursor:pointer;
  transition:background .13s, color .13s, transform .1s; }}
.eng:hover {{ background:var(--soft-h); color:var(--ink); }}
.eng.on {{ background:var(--jb); color:{a_on}; font-weight:640; box-shadow:0 6px 16px -8px {a_foc}; }}
.quick {{ display:flex; gap:9px; justify-content:center; margin-top:27px; flex-wrap:wrap; }}
.tiles {{ display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:9px; margin:24px 0 0; }}
@media (max-width:560px) {{ .tiles {{ grid-template-columns:repeat(2,minmax(0,1fr)); }} }}
.favhead {{ display:flex; align-items:baseline; justify-content:space-between; margin:26px 2px -12px;
  color:var(--sub); font-size:.72rem; font-weight:700; letter-spacing:.1em; text-transform:uppercase; }}
.favhead .link {{ background:none; border:none; padding:0; cursor:pointer; font:inherit; font-size:.72rem;
  font-weight:600; letter-spacing:0; text-transform:none; color:var(--jb); }}
.favhead .link:hover {{ text-decoration:underline; }}
.tile.fav .tg {{ background:var(--jb); color:{a_on}; }}
.tile.fav .tv {{ max-width:38%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.tile {{ display:flex; align-items:center; gap:9px; padding:9px 11px; border:1px solid var(--line);
  border-radius:12px; background:var(--card); cursor:pointer; font:inherit; color:var(--ink);
  text-align:left; transition:transform .13s, border-color .13s, box-shadow .13s; min-width:0; }}
.tile:hover {{ transform:translateY(-2px); border-color:var(--jb); box-shadow:0 8px 22px -14px rgba(16,24,40,.35); }}
.tile:active {{ transform:scale(.98); }}
.tile .tg {{ width:26px; height:26px; border-radius:8px; flex-shrink:0; display:flex; align-items:center;
  justify-content:center; background:var(--glyph-bg); color:var(--glyph-ink); font-weight:700; font-size:.78rem; }}
.tile .tt {{ flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:.82rem; font-weight:560; }}
.tile .tv {{ color:var(--sub); font-size:.68rem; flex-shrink:0; }}
.quick .btn {{ background:var(--card); border:1px solid var(--line);
  box-shadow:0 8px 26px -16px rgba(16,24,40,.22); transition:transform .14s, box-shadow .14s, border-color .14s; }}
.quick .btn:hover {{ transform:translateY(-2px); border-color:var(--jb); }}
.stats {{ display:flex; gap:20px; justify-content:center; margin-top:30px; color:var(--sub); font-size:.82rem; }}
.stats b {{ color:var(--ink); }}
.foot {{ margin-top:28px; color:var(--sub); font-size:.78rem; }}
.foot code {{ background:var(--code-bg); }}
"#,
        a_glow = a_glow,
        a_glow2 = a_glow2,
        a_foc = rgba_of(accent, if dark { 0.22 } else { 0.15 }),
        a_on = on_accent(accent),
    );

    format!(
        r#"{shell}<div class="aurora"></div><div class="start"><div class="inner">
  <div class="logo">{jar}</div>
  <h1>{name}</h1>
  <p class="sub">One jar, one identity — cookies, logins and history never mix with the others.</p>
  <div class="qwrap">
    <input id="q" type="text" placeholder="Where to? Type a URL or search" autocomplete="off" spellcheck="false"/>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
  </div>
  <div class="engines">{chips}</div>
  {favs}
  {tiles}
</div></div>
<script>
{ident}
JarBrowser.bind(document);
document.getElementById('q').addEventListener('keydown', function (e) {{
  if (e.key === 'Enter') {{
    var v = this.value;
    if (v && v.trim()) JarBrowser.send({{ cmd: 'navigate', v: v }});
  }}
}});
document.getElementById('q').focus();
</script></body></html>"#,
        shell = shell_themed(app, &format!("{} — JarBrowser", app.name), accent, &extra),
        jar = jar_svg(accent, 96),
        name = esc(&app.name),
        chips = chips,
        favs = favs_html,
        tiles = tiles_html,
        ident = identity_js(app),
    )
}

/// The per-jar favorites: every starred page, searchable, removable.
pub fn favorites_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let favorites = app.favorites();
    let dark = app.theme() == "dark";

    let mut rows = String::new();
    if favorites.is_empty() {
        rows.push_str(
            r#"<div class="empty">No favorites yet.<br>Star a page with the toolbar star (or Ctrl+D) and it lands here — private to this jar.</div>"#,
        );
    }
    for f in &favorites {
        let letter = f
            .host
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        rows.push_str(&format!(
            r#"<div class="frow" data-search="{t} {h} {u}">
  <button class="open" data-cmd="navigate" data-v="{u}" title="{u}">
    <span class="glyph">{letter}</span>
    <span class="info"><span class="title">{t}</span><span class="meta">{h} · {u}</span></span>
  </button>
  <button class="btn danger" data-cmd="favremove" data-v="{u}" aria-label="Remove {t} from favorites">Remove</button>
</div>"#,
            t = esc(&f.title),
            h = esc(&f.host),
            u = esc(&f.url),
            letter = esc(&letter),
        ));
    }

    let extra = format!(
        r#"
.wrap {{ max-width:880px; margin:0 auto; padding:28px 20px 40px; }}
.head {{ display:flex; align-items:center; justify-content:space-between; margin-bottom:16px; }}
.head h1 {{ font-size:21px; display:flex; align-items:center; gap:11px; }}
.head h1 svg {{ color:var(--jb); }}
#filter {{ width:100%; font:inherit; font-size:13.5px; padding:11px 17px; margin-bottom:12px;
  border:1.5px solid var(--input-line); border-radius:12px; outline:none; background:var(--input-bg);
  color:var(--ink); transition:border-color .13s, box-shadow .13s; }}
#filter:focus {{ border-color:var(--jb); box-shadow:0 0 0 4px {a_foc}; }}
.frow {{ display:flex; align-items:center; gap:10px; padding:8px 10px 8px 8px; border:1px solid var(--line);
  border-radius:13px; margin-bottom:8px; background:var(--row-bg);
  transition:border-color .12s, transform .12s, box-shadow .12s; }}
.frow:hover {{ border-color:var(--jb); transform:translateY(-1px); box-shadow:0 6px 18px -12px rgba(16,24,40,.3); }}
.frow .open {{ flex:1; min-width:0; display:flex; align-items:center; gap:14px; background:none; border:none;
  padding:4px 6px; cursor:pointer; font:inherit; color:var(--ink); text-align:left; border-radius:10px; }}
.frow .glyph {{ width:38px; height:38px; border-radius:11px; flex-shrink:0; background:var(--glyph-bg);
  color:var(--glyph-ink); font-weight:700; font-size:16px; display:flex; align-items:center; justify-content:center; }}
.frow .info {{ flex:1; min-width:0; display:flex; flex-direction:column; gap:1px; }}
.frow .title {{ font-weight:600; font-size:.92rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.frow .meta {{ color:var(--sub); font-size:.76rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.frow .btn {{ flex-shrink:0; padding:7px 13px; font-size:.82rem; }}
.summary {{ color:var(--sub); font-size:.85rem; margin-bottom:12px; }}
.summary b {{ color:var(--ink); }}
.empty {{ color:var(--sub); text-align:center; padding:52px 12px; line-height:2.1; }}
.card {{ padding:16px 18px; }}
"#,
        a_foc = rgba_of(accent, if dark { 0.22 } else { 0.15 }),
    );

    format!(
        r#"{shell}<div class="wrap">
  <div class="head">
    <h1>{istar} Favorites</h1>
    <button class="btn" data-cmd="home">← Back</button>
  </div>
  <div class="card">
    <div class="summary"><b>{total}</b> starred · private to <b>{name}</b></div>
    <input id="filter" placeholder="Search favorites…"/>
    {rows}
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
document.getElementById('filter').addEventListener('input', function () {{
  var v = this.value.toLowerCase();
  document.querySelectorAll('.frow').forEach(function (r) {{
    var s = (r.getAttribute('data-search') || '').toLowerCase();
    r.style.display = (s.indexOf(v) !== -1) ? '' : 'none';
  }});
}});
</script></body></html>"#,
        shell = shell_themed(app, "Favorites", accent, &extra),
        istar = icon("star", 17),
        total = favorites.len(),
        name = esc(&app.name),
        rows = rows,
        ident = identity_js(app),
    )
}

// ================================================================ VAULT

/// VPN page for the lib-side dump test (no VpnService state to show yet —
/// renders the "Off" state + saved-config empty list).
pub fn vpn_dump_page(app: &jbl::App) -> String {
    // same installation root as the launcher section -> shared vpn.json
    let vpn = std::sync::Arc::new(crate::vpn::VpnService::new());
    vpn.use_data_dir(app.root.clone());
    crate::vpn_page::vpn_page(app, &vpn)
}

/// Saved passwords with show / copy / delete + search.
pub fn vault_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let vault = app.vault();

    let mut rows = String::new();
    if vault.is_empty() {
        rows.push_str(
            r#"<div class="empty">No passwords yet.<br>Sign in to any site — JarBrowser will offer to save it, exactly like Chrome.</div>"#,
        );
    }
    for (i, e) in vault.iter().enumerate() {
        let letter = e
            .host
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        rows.push_str(&format!(
            r#"<div class="vrow" data-search="{h} {u} {t}">
  <div class="glyph">{letter}</div>
  <div class="info">
    <div class="host">{h}</div>
    <div class="meta">{user} · saved {when}</div>
  </div>
  <div class="pw"><span class="dots">••••••••••</span><span class="plain" style="display:none"></span></div>
  <div class="acts">
    <button class="btn" data-cmd="pwdreveal" data-idx="{i}">Show</button>
    <button class="btn" data-cmd="pwdcopy" data-idx="{i}">Copy</button>
    <button class="btn" data-cmd="pwduser" data-idx="{i}" title="Copy username">Copy user</button>
    <button class="btn danger" data-cmd="pwddel" data-idx="{i}">Delete</button>
  </div>
</div>"#,
            h = esc(&e.host),
            u = esc(&e.user),
            t = esc(&e.title),
            letter = esc(&letter),
            user = if e.user.is_empty() {
                "(no username)".to_string()
            } else {
                esc(&e.user)
            },
            when = ago(e.created),
            i = i,
        ));
    }

    let extra = r#"
.wrap { max-width:880px; margin:0 auto; padding:28px 20px 36px; }
.head { display:flex; align-items:center; justify-content:space-between; margin-bottom:16px; }
.head h1 { font-size:21px; display:flex; align-items:center; gap:11px; }
#filter { width:100%; font:inherit; font-size:13.5px; padding:11px 17px; margin-bottom:14px;
  border:1.5px solid var(--input-line); border-radius:11px; outline:none; background:var(--input-bg);
  color:var(--ink); transition:border-color .13s, box-shadow .13s; }
#filter:focus { border-color:var(--jb); box-shadow:0 0 0 4px var(--jb-ring, rgba(127,127,127,.14)); }
#addform { margin:12px 0 16px; padding:14px 16px; border:1px solid var(--line); border-radius:12px;
  background:var(--soft); display:none; }
#addform.open { display:block; box-shadow:0 6px 18px rgba(23,32,56,.08); }
.af-row { display:flex; align-items:center; gap:10px; margin:7px 0; }
.af-row label { width:88px; color:var(--sub); font-size:.82rem; font-weight:600; }
.af-row input { flex:1; font:inherit; padding:8px 11px; border:1px solid var(--line); border-radius:9px; }
.af-row input:focus { outline:none; border-color:var(--jb); }
.af-btns { margin-top:12px; }
#af-err { color:#c0392b; margin:8px 0 0; display:none; }
#af-err.show { display:block; }

.vrow { display:flex; align-items:center; gap:14px; padding:13px 15px; border:1px solid var(--line);
  border-radius:13px; margin-bottom:9px; background:var(--row-bg); transition:border-color .12s, transform .12s, box-shadow .12s; }
.vrow:hover { border-color:var(--jb); transform:translateY(-1px); box-shadow:0 8px 22px -14px rgba(16,24,40,.35); }
.vrow { transition:border-color .12s, box-shadow .12s, transform .12s; }
.glyph { width:42px; height:42px; border-radius:12px; flex-shrink:0;
  background:var(--glyph-bg); color:var(--glyph-ink);
  font-weight:700; font-size:17px; display:flex; align-items:center; justify-content:center; }
.info { flex:1; min-width:0; }
.host { font-weight:640; font-size:.95rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.meta { color:var(--sub); font-size:.79rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.pw { width:160px; font-family:'Cascadia Code',Consolas,monospace; font-size:.86rem; color:var(--sub); }
.acts { display:flex; gap:6px; flex-shrink:0; }
.acts .btn { transition:background .12s, border-color .12s, transform .1s; }
.btn:active { transform:scale(.97); }
.btn { padding:7px 13px; font-size:.82rem; }
.empty { color:var(--sub); text-align:center; padding:46px 12px; line-height:2.1; }
.sec { margin-top:18px; }
"#;

    format!(
        r#"{shell}<div class="wrap">
  <div class="head">
    <h1>{ikey2} Passwords <span class="hint" style="font-weight:400">{n} saved</span></h1>
    <button class="btn" data-cmd="home">← Back</button>
  </div>
  <div class="card">
    <input id="filter" placeholder="Search logins…"/>
    <button class="btn" id="addrow-btn"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg> Add manually</button>
    <div id="addform">
      <div class="af-row"><label>Site</label><input id="af-host" placeholder="example.com" spellcheck="false"/></div>
      <div class="af-row"><label>Username</label><input id="af-user" placeholder="you@example.com" spellcheck="false" autocomplete="off"/></div>
      <div class="af-row"><label>Password</label><input id="af-pass" type="password" placeholder="••••••••" autocomplete="off"/></div>
      <div class="af-row af-btns">
        <button class="btn primary" id="af-save" data-cmd="pwdsave2">Save login</button>
        <button class="btn ghost" id="af-cancel">Cancel</button>
      </div>
      <p class="hint" id="af-err"></p>
    </div>
    {rows}
    <p class="hint sec">Sealed with {seal} — only you can open this jar. Saved logins autofill on their sites, and anything you add by hand is kept just as safe.</p>
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
document.getElementById('addrow-btn').addEventListener('click', function (e) {{ e.stopImmediatePropagation(); window.__jarbAF.toggle(); }});
document.getElementById('af-cancel').addEventListener('click', function (e) {{ e.stopImmediatePropagation(); window.__jarbAF.cancel(); }});
document.getElementById('af-save').addEventListener('click', function (e) {{ e.stopImmediatePropagation(); window.__jarbAF.send(); }});
document.getElementById('af-pass').addEventListener('keydown', function (e) {{ if (e.key==='Enter') window.__jarbAF.send(); }});
(function () {{
  var form = document.getElementById('addform');
  var btn = document.getElementById('addrow-btn');
  function readData(extra) {{
    var d = extra || {{}};
    d.cmd = 'pwdsave2';
    d.host = (document.getElementById('af-host').value || '').trim();
    d.user = (document.getElementById('af-user').value || '').trim();
    d.pass = document.getElementById('af-pass').value || '';
    return d;
  }}
  window.__jarbAF = {{
    toggle: function () {{
      form.classList.toggle('open');
      document.getElementById('af-err').classList.remove('show');
      if (form.classList.contains('open')) document.getElementById('af-host').focus();
    }},
    cancel: function () {{
      form.classList.remove('open');
      ['af-host','af-user','af-pass'].forEach(function (i) {{ document.getElementById(i).value=''; }});
      document.getElementById('af-err').classList.remove('show');
    }},
    send: function () {{
      var d = readData();
      var er = document.getElementById('af-err');
      if (!d.host || !d.pass) {{
        er.textContent = 'Site and password are required.';
        er.classList.add('show');
        return;
      }}
      er.style.display = 'none';
      JarBrowser.send(d);
    }},
    error: function (msg) {{ var er = document.getElementById('af-err'); er.textContent = msg; er.classList.add('show'); }},
    done: function () {{ window.__jarbAF.cancel(); }}
  }};
}})();
document.getElementById('filter').addEventListener('input', function () {{
  var v = this.value.toLowerCase();
  var rows = document.querySelectorAll('[data-search]');
  for (var i = 0; i < rows.length; i++) {{
    var s = (rows[i].getAttribute('data-search') || '').toLowerCase();
    rows[i].style.display = (s.indexOf(v) !== -1) ? '' : 'none';
  }}
}});
</script></body></html>"#,
        shell = shell_themed(app, "Passwords", accent, extra),
        rows = rows,
        n = vault.len(),
        ikey2 = icon("key", 17),
        seal = if cfg!(windows) { "Windows DPAPI" } else { "AES-256-GCM" },
        ident = identity_js(app),
    )
}

// ================================================================ SETTINGS


/// The installation-wide **Network** card: how this installation reaches the
/// internet. Rendered on BOTH settings pages (a jar's own Settings and the
/// launcher's), because the mode is shared by every window.
///
/// - `system` — the OS decides: a system VPN (TUN), a system proxy, PAC/WPAD.
/// - `direct` — no VPN at all: our local proxy dials out directly and the
///   webviews ignore the OS proxy (what the app always did).
/// - `tunnel` — the app's own VPN config routes this browser, nothing else.
pub fn net_mode_card(app: &jbl::App) -> String {
    let mode = app.settings().net_mode();
    let on = |m: jbl::NetMode| if mode == m { " on" } else { "" };
    format!(
        r#"<div class="card">
  <h3>Network</h3>
  <p class="hint">How this installation reaches the internet — shared by the launcher and every jar.</p>
  <div class="engines chips" id="netmode">
    <button class="eng chip{o_sys}" data-cmd="netmode" data-v="system">{iglobe} System internet</button>
    <button class="eng chip{o_dir}" data-cmd="netmode" data-v="direct">{ibrowser} No VPN</button>
    <button class="eng chip{o_tun}" data-cmd="netmode" data-v="tunnel">{ibolt} Browser VPN</button>
  </div>
  <p class="hint"><b>System internet</b> — use whatever your computer uses: a system VPN, a system proxy or a PAC script is followed.<br/>
  <b>No VPN</b> — never through a VPN, not even your system's: the browser dials out directly.<br/>
  <b>Browser VPN</b> — a config from the VPN panel routes <i>this browser only</i>; the rest of your system is untouched.</p>
  <p class="hint">Switching is instant and needs no restart — nothing is reloaded. A tunnel can only be started in <b>Browser VPN</b> mode.</p>
</div>
<script>
(function () {{
  var box = document.getElementById('netmode');
  if (!box) return;
  box.addEventListener('click', function (e) {{
    var b = e.target.closest ? e.target.closest('[data-cmd=netmode]') : null;
    if (!b) return;
    // optimistic paint: the Rust side saves + toasts, we only move the dot
    box.querySelectorAll('[data-cmd=netmode]').forEach(function (x) {{
      x.classList.toggle('on', x === b);
    }});
  }}, true);
}})();
</script>"#,
        o_sys = on(jbl::NetMode::System),
        o_dir = on(jbl::NetMode::Direct),
        o_tun = on(jbl::NetMode::Tunnel),
        iglobe = icon("globe", 14),
        ibrowser = icon("browser", 14),
        ibolt = icon("bolt", 14),
    )
}

pub fn settings_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let engine = app.engine();

    let mut chips = String::new();
    for (k, label, _u) in jbl::ENGINES.iter() {
        let sel = if *k == engine { " on" } else { "" };
        chips.push_str(&format!(
            r#"<button class="eng{sel}" data-cmd="engine" data-engine="{k}">{label}</button>"#
        ));
    }

    let never: Vec<String> = app
        .never_save()
        .iter()
        .map(|h| format!(r#"<span class="pill">{}</span>"#, esc(h)))
        .collect();
    let never_html = if never.is_empty() {
        r#"<span class="hint">No sites on the never-save list.</span>"#.to_string()
    } else {
        format!(
            r#"{} <button class="btn danger" data-cmd="delneversave" style="margin-left:6px">Clear list</button>"#,
            never.join(" ")
        )
    };

    let pref = app.theme_pref();
    let theme_chips = format!(
        r#"<button class="eng{ld}" data-cmd="theme" data-v="light">{isun} Light</button><button class="eng{dd}" data-cmd="theme" data-v="dark">{imoon} Dark</button><button class="eng{sd}" data-cmd="theme" data-v="sync">{isync} {sync_label}</button>"#,
        ld = if pref == "light" { " on" } else { "" },
        dd = if pref == "dark" { " on" } else { "" },
        sd = if pref == "sync" { " on" } else { "" },
        isun = icon("sun", 14),
        imoon = icon("moon", 14),
        isync = icon("browser", 14),
        sync_label = if cfg!(windows) { "Sync with Windows" } else { "Sync with system" },
    );
    let os_now = if jbl::os_theme() == "dark" { "dark" } else { "light" };

    let extra = r#"
.wrap { max-width:800px; margin:0 auto; padding:28px 20px 36px; }
.head { display:flex; align-items:center; justify-content:space-between; margin-bottom:16px; }
.head h1 { font-size:21px; }
.card+.card { margin-top:14px; }
.card h3 { font-size:15.5px; margin-bottom:2px; }
.engines { display:flex; gap:7px; flex-wrap:wrap; margin-top:11px; }
.eng { padding:7px 16px; border-radius:999px; background:var(--soft); color:var(--sub);
  border:1px solid transparent; cursor:pointer; font:inherit; font-size:.88rem;
  transition:background .13s, color .13s; }
.eng:hover { background:var(--soft-h); color:var(--ink); }
.eng.on { background:var(--jb); color:VARON; font-weight:640; }
.row { display:flex; align-items:center; justify-content:space-between; gap:16px; padding:13px 0;
  border-top:1px solid var(--line); }
.row:first-of-type { border-top:none; }
.pill { display:inline-block; padding:3px 11px; border-radius:999px; background:var(--soft);
  color:var(--sub); font-size:.8rem; margin:2px; }
.danger-zone .btn { transition:background .12s, border-color .12s, transform .1s; }
.btn:active { transform:scale(.97); }
.btn { margin-right:8px; }
"#
    .replace("VARON", on_accent(accent));

    format!(
        r#"{shell}<div class="wrap">
  <div class="head"><h1>Settings</h1><button class="btn" data-cmd="home">← Back</button></div>

  <div class="card">
    <h3>Appearance</h3>
    <p class="hint">The look of this jar's own pages (start page, passwords, history…). Web pages keep their own colors.</p>
    <div class="engines">{theme_chips}</div>
    <p class="hint"><b>{sync_label}</b> follows your computer: it is <b>{os_now}</b> right now, and it switches with the system theme. This is the default for a new jar.</p>
  </div>

  {net_card}

  <div class="card">
    <h3>Search engine</h3>
    <p class="hint">Used for searches from the address bar and the start page.</p>
    <div class="engines">{chips}</div>
  </div>

  <div class="card">
    <h3>Privacy &amp; data</h3>
    <div class="row">
      <span>Clear <b>all</b> cookies &amp; site data of <b>{name}</b><br/>
      <span class="hint">Signs you out of every site in this browser.</span></span>
      <button class="btn danger" data-cmd="clearcookies">Clear all</button>
    </div>
    <div class="row">
      <span>Per-site cookies &amp; sessions</span>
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
    <p class="hint">Everything for this browser lives in:</p>
    <p><code>{data}</code></p>
    <p class="hint">Move the exe anywhere — it always reads its data from here.</p>
    <div><button class="btn" data-cmd="opendata">{ifolder} Open folder</button></div>
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
</script></body></html>"#,
        shell = shell_themed(app, "Settings", accent, &extra),
        chips = chips,
        theme_chips = theme_chips,
        sync_label = if cfg!(windows) { "Sync with Windows" } else { "Sync with system" },
        os_now = os_now,
        net_card = net_mode_card(app),
        never = never_html,
        name = esc(&app.name),
        data = esc(app.profile.to_string_lossy().as_ref()),
        ident = identity_js(app),
        ifolder = icon("folder", 14),
    )
}

// ================================================================ SITE DATA

/// Per-site cookies + session info + visit stats.
/// `cookies` = (host, name, is_session) rows gathered from the live profile.
pub fn sitedata_page(app: &jbl::App, cookies: &[(String, String, bool)]) -> String {
    let accent = jbl::color_hex(app.color);
    let sites = app.sites();

    // cookie count per host + session cookie count
    let mut by_host: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut sessions = 0usize;
    for (h, _n, is_s) in cookies {
        *by_host.entry(h.clone()).or_insert(0) += 1;
        if *is_s {
            sessions += 1;
        }
    }

    let mut rows = String::new();
    if sites.is_empty() && by_host.is_empty() {
        rows.push_str(r#"<div class="empty">No site data yet — browse a little first.</div>"#);
    }
    for s in sites.iter() {
        let ck = by_host.get(&s.host).copied().unwrap_or(0);
        let letter = s
            .host
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        let visits = if s.visits == 1 {
            "1 visit".to_string()
        } else {
            format!("{} visits", s.visits)
        };
        rows.push_str(&format!(
            r#"<div class="srow" data-search="{h}">
  <div class="glyph">{letter}</div>
  <div class="info">
    <div class="host">{h}</div>
    <div class="meta">{visits} · last {when} · {ck}</div>
  </div>
  <div class="acts"><button class="btn" data-cmd="clearsite" data-host="{h}">Clear cookies</button></div>
</div>"#,
            h = esc(&s.host),
            letter = esc(&letter),
            visits = visits,
            when = ago(s.last),
            ck = if ck == 0 { "no cookies".to_string() } else { format!("{} cookies", ck) },
        ));
    }

    let extra = r#"
.wrap { max-width:880px; margin:0 auto; padding:28px 20px 36px; }
.head { display:flex; align-items:center; justify-content:space-between; margin-bottom:16px; }
.head h1 { font-size:21px; }
.summary { display:flex; gap:18px; margin:0 0 15px; color:var(--sub); font-size:.85rem; }
.summary b { color:var(--ink); }
.srow { display:flex; align-items:center; gap:14px; padding:12px 15px; border:1px solid var(--line);
  border-radius:13px; margin-bottom:9px; background:var(--row-bg); transition:border-color .12s, transform .12s; }
.srow:hover { border-color:var(--jb); transform:translateY(-1px); }
.glyph { width:42px; height:42px; border-radius:12px; flex-shrink:0;
  background:var(--glyph-bg); color:var(--glyph-ink);
  font-weight:700; font-size:17px; display:flex; align-items:center; justify-content:center; }
.info { flex:1; min-width:0; }
.host { font-weight:640; font-size:.95rem; }
.meta { color:var(--sub); font-size:.79rem; }
.acts { flex-shrink:0; }
.acts .btn { transition:background .12s, border-color .12s, transform .1s; }
.btn:active { transform:scale(.97); }
.btn { padding:7px 13px; font-size:.82rem; }
.empty { color:var(--sub); text-align:center; padding:46px 12px; line-height:2.1; }
"#;

    format!(
        r#"{shell}<div class="wrap">
  <div class="head"><h1>Site Data</h1><button class="btn" data-cmd="home">← Back</button></div>
  <div class="card">
    <div class="summary">
      <span><b>{sn}</b> sites</span>
      <span><b>{cn}</b> cookies</span>
      <span><b>{sc}</b> session cookies</span>
    </div>
    {rows}
    <p class="hint">“Clear cookies” removes that site’s cookies and signs you out of it — other sites are untouched. Session cookies are your login sessions.</p>
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
</script></body></html>"#,
        shell = shell_themed(app, "Site Data", accent, extra),
        sn = sites.len(),
        cn = cookies.len(),
        sc = sessions,
        rows = rows,
        ident = identity_js(app),
    )
}

// ================================================================ HISTORY

/// days since unix epoch -> civil date (Howard Hinnant's algorithm; no
/// chrono dependency, no timezone surprises — grouping is by calendar day
/// of the recorded unix timestamps).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];

/// Day bucket label for a timestamp: Today / Yesterday / weekday / date.
fn day_label(ts: u64) -> String {
    let day = (ts / 86400) as i64;
    let today = (jbl::now() / 86400) as i64;
    match today - day {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => {
            // 1970-01-01 was a Thursday: weekday index (Mon=0)
            let wd = ((day % 7) + 7 + 3) % 7;
            WEEKDAYS[wd as usize].into()
        }
        _ => {
            let (y, m, d) = civil_from_days(day);
            format!("{} {}, {}", MONTHS[(m - 1) as usize], d, y)
        }
    }
}

/// Time-of-entry label: relative (timezone-proof, no clock times).
fn when_h(ts: u64) -> String {
    let s = jbl::now().saturating_sub(ts);
    match s / 3600 {
        0 => match s / 60 {
            0 => "just now".into(),
            m => format!("{}m ago", m),
        },
        h if h < 24 => format!("{}h ago", h),
        _ => day_label(ts),
    }
}

/// The per-jar browsing history: grouped by day, searchable, clearable.
pub fn history_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let entries = app.history();
    let dark = app.theme() == "dark";

    // group entries into day buckets (they arrive newest-first)
    let mut groups: Vec<(String, Vec<&jbl::HistoryEntry>)> = Vec::new();
    for e in &entries {
        let label = day_label(e.ts);
        match groups.last_mut() {
            Some((l, v)) if *l == label => v.push(e),
            _ => groups.push((label, vec![e])),
        }
    }
    let total = entries.len();

    let mut rows = String::new();
    if entries.is_empty() {
        rows.push_str(
            r#"<div class="empty">No history yet in this jar.<br>Every page you visit lands here — private to this browser.</div>"#,
        );
    }
    for (label, list) in &groups {
        rows.push_str(&format!(
            r#"<div class="day" data-day="{n}">{l} <span class="cnt">{n}</span></div>"#,
            l = esc(label),
            n = list.len(),
        ));
        for e in list.iter() {
            let letter = e
                .host
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "?".into());
            rows.push_str(&format!(
                r#"<button class="hrow" data-cmd="navigate" data-v="{u}" data-search="{t} {h} {u}">
  <span class="glyph">{letter}</span>
  <span class="info">
    <span class="title">{t}</span>
    <span class="meta">{h}</span>
  </span>
  <span class="gotime">{when}</span>
</button>"#,
                u = esc(&e.url),
                t = esc(&e.title),
                h = esc(&e.host),
                letter = esc(&letter),
                when = when_h(e.ts),
            ));
        }
    }

    let extra = format!(
        r#"
.wrap {{ max-width:880px; margin:0 auto; padding:28px 20px 40px; }}
.head {{ display:flex; align-items:center; justify-content:space-between; margin-bottom:16px; }}
.head h1 {{ font-size:21px; display:flex; align-items:center; gap:11px; }}
.head h1 svg {{ color:var(--jb); }}
html {{ scroll-behavior:smooth; }}
.day {{ display:flex; align-items:baseline; gap:9px; margin:22px 2px 8px; color:var(--sub);
  font-size:.72rem; font-weight:700; letter-spacing:.1em; text-transform:uppercase;
  position:sticky; top:0; padding:6px 0; z-index:2;
  background:var(--bg-veil);
  -webkit-backdrop-filter:blur(8px); backdrop-filter:blur(8px); }}
#filter {{ width:100%; font:inherit; font-size:13.5px; padding:11px 17px; margin-bottom:6px;
  border:1.5px solid var(--input-line); border-radius:12px; outline:none; background:var(--input-bg);
  color:var(--ink); transition:border-color .13s, box-shadow .13s; }}
#filter:focus {{ border-color:var(--jb); box-shadow:0 0 0 4px {a_foc}; }}

.day .cnt {{ font-weight:500; letter-spacing:0; text-transform:none; opacity:.7; }}
.hrow {{ display:flex; align-items:center; gap:14px; width:100%; text-align:left; padding:11px 14px;
  border:1px solid var(--line); border-radius:13px; margin-bottom:8px; background:var(--row-bg);
  cursor:pointer; font:inherit; color:var(--ink);
  transition:border-color .12s, transform .12s, box-shadow .12s; }}
.hrow:hover {{ border-color:var(--jb); transform:translateY(-1px); box-shadow:0 6px 18px -12px rgba(16,24,40,.3); }}
.hrow .glyph {{ width:38px; height:38px; border-radius:11px; flex-shrink:0; background:var(--glyph-bg);
  color:var(--glyph-ink); font-weight:700; font-size:16px; display:flex; align-items:center; justify-content:center; }}
.hrow .info {{ flex:1; min-width:0; display:flex; flex-direction:column; gap:1px; }}
.hrow .title {{ font-weight:600; font-size:.92rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.hrow .meta {{ color:var(--sub); font-size:.76rem; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.hrow .gotime {{ color:var(--sub); font-size:.74rem; flex-shrink:0; }}
.hrow {{ animation:hrowin .22s ease-out both; }}
@keyframes hrowin {{ from {{ opacity:0; transform:translateY(4px); }} to {{ opacity:1; transform:none; }} }}
.actions {{ display:flex; justify-content:space-between; align-items:center; margin-bottom:14px; gap:10px; flex-wrap:wrap; }}
.summary {{ color:var(--sub); font-size:.85rem; }}
.summary b {{ color:var(--ink); }}
.empty {{ color:var(--sub); text-align:center; padding:52px 12px; line-height:2.1; }}
.card {{ padding:16px 18px; }}
"#,
        a_foc = rgba_of(accent, if dark { 0.22 } else { 0.15 }),
    );

    format!(
        r#"{shell}<div class="wrap">
  <div class="head">
    <h1>{ihist} History</h1>
    <button class="btn" data-cmd="home">← Back</button>
  </div>
  <div class="card">
    <div class="actions">
      <span class="summary"><b>{total}</b> pages · private to <b>{name}</b></span>
      <button class="btn danger" data-cmd="clearhistory">{itrash} Clear history</button>
    </div>
    <input id="filter" placeholder="Search history…"/>
    {rows}
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
document.getElementById('filter').addEventListener('input', function () {{
  var v = this.value.toLowerCase();
  document.querySelectorAll('.hrow').forEach(function (r) {{
    var s = (r.getAttribute('data-search') || '').toLowerCase();
    r.style.display = (s.indexOf(v) !== -1) ? '' : 'none';
  }});
  // hide day headers whose rows are all filtered out
  document.querySelectorAll('.day').forEach(function (d) {{
    var any = false, el = d.nextElementSibling;
    while (el && !el.classList.contains('day')) {{
      if (el.classList.contains('hrow') && el.style.display !== 'none') {{ any = true; break; }}
      el = el.nextElementSibling;
    }}
    d.style.display = any ? '' : 'none';
  }});
}});
</script></body></html>"#,
        shell = shell_themed(app, "History", accent, &extra),
        ihist = icon("history", 17),
        itrash = icon("trash", 14),
        total = total,
        name = esc(&app.name),
        rows = rows,
        ident = identity_js(app),
    )
}

// ================================================================ USER_JS

/// `USER_JS` with the process-wide hotkey pad substituted in. The pad must be
/// built at runtime: a literal in the page source could be read back out of an
/// exposed function's `toString()`.
pub fn user_js() -> String {
    USER_JS.replace("__JB_HK_PAD__", &jbl::hotkey_pad_hex())
}

/// Injected into every tab page: password capture (Chrome-style bubble),
/// autofill, paste feedback, dots counter, toasts, data-cmd wiring.
/// Pure vanilla JS, inline styles only, CSP-safe.
pub const USER_JS: &str = r##"
(function () {
  'use strict';
  if (window.__jarBrowserInstalled) return;
  try { if (window.top !== window) return; } catch (e) {}
  window.__jarBrowserInstalled = true;

  // ---- hotkey capability token ----
  // window.ipc is reachable from page JS, so a trusted keydown is not enough:
  // a site could post {cmd:'hotkey'} itself (and `p` toggles the tunnel, `w`
  // closes the tab). Rust hands this document a one-time pad that stays in
  // this closure — never on window — and requires
  //     idx = (n - 1 + sidSum) % 64,  t = pad[idx] ^ (n & 0xff)
  // with n rising by EXACTLY one per document id. See jbl::hotkey_token_ok.
  var HK_PAD = '__JB_HK_PAD__';
  var HK_N = 0;
  var HK_SID = (function () {
    try {
      var a = new Uint8Array(8);
      crypto.getRandomValues(a);
      return Array.prototype.map.call(a, function (b) { return ('0' + b.toString(16)).slice(-2); }).join('');
    } catch (e) { return String(Date.now()) + Math.random().toString(36).slice(2); }
  })();
  var HK_SIDSUM = (function () {
    var s = 0;
    for (var i = 0; i < HK_SID.length; i++) s += HK_SID.charCodeAt(i);
    return s % 64;
  })();
  function hkProof() {
    HK_N++;
    var idx = (HK_N - 1 + HK_SIDSUM) % 64;
    var b = parseInt(HK_PAD.substr(idx * 2, 2), 16) ^ (HK_N & 0xff);
    return { n: HK_N, t: (b < 16 ? '0' : '') + b.toString(16), sid: HK_SID };
  }

  var ID = { name: 'JarBrowser', colorHex: '#FFB020', colorIdx: 0, profile: '', isLauncher: false, dark: false };
  var pastedFields = new WeakSet();

  // Every message carries this document's privilege token when it has one.
  // Rust only honours privileged commands (vault, settings, VPN, history,
  // favorites…) from a document whose token matches the one it handed to the
  // INTERNAL page it rendered — a web page never has one, so it cannot drive
  // them even in the window between a click on "Passwords" and the moment
  // WebView2 swaps the document.
  function send(o) {
    try {
      if (window.__jarbPriv && !o.tok) o.tok = window.__jarbPriv;
      window.ipc.postMessage(JSON.stringify(o));
    } catch (e) {}
  }
  function esc(s) {
    return String(s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  // ---- CSS (one style element; accent injected at runtime) ----
  var CSS = [
    '#jbsave{position:fixed;bottom:24px;left:50%;transform:translateX(-50%);z-index:2147483400;',
    'background:#fff;border-radius:14px;box-shadow:0 14px 44px rgba(0,0,0,.28);padding:13px 16px;',
    'display:flex;align-items:center;gap:15px;font-family:Segoe UI,system-ui,sans-serif;',
    'max-width:92vw;font-size:13px;color:#1a2333;animation:jbpop .18s ease-out;}',
    '@keyframes jbpop{from{opacity:0;transform:translateX(-50%) translateY(8px)}to{opacity:1;transform:translateX(-50%) translateY(0)}}',
    '#jbsave .t{line-height:1.55;}#jbsave b{color:#0b57d0;}',
    '#jbsave button{border:none;border-radius:9px;padding:8px 16px;font-size:12.5px;cursor:pointer;font-family:inherit;font-weight:600;}',
    '#jbsave .ok{background:#14631f;color:#fff;}#jbsave .ok:hover{background:#187a27;}',
    '#jbsave .no{background:#eef1f8;color:#555;font-weight:500;}#jbsave .no:hover{background:#e2e7f2;}',
    '#jbtoast{position:fixed;top:18px;left:50%;transform:translateX(-50%);z-index:2147483300;',
    'display:flex;align-items:center;gap:10px;background:#20293a;color:#f2f6fb;padding:12px 22px 12px 16px;',
    'border-radius:12px;font-size:13.5px;font-weight:500;font-family:Segoe UI,system-ui,sans-serif;',
    'border:1px solid #2c3548;box-shadow:0 12px 40px rgba(0,0,0,.35);',
    'animation:jbtoastin .22s cubic-bezier(.2,.9,.3,1.2);max-width:86vw;}',
    '#jbtoast .ic{width:20px;height:20px;border-radius:50%;display:flex;align-items:center;justify-content:center;',
    'font-size:11px;flex-shrink:0;font-weight:700;}',
    '#jbtoast.ok{border-color:#1f4633;}#jbtoast.ok .ic{background:#16a34a;color:#04120a;}',
    '#jbtoast.err{border-color:#5b2a28;}#jbtoast.err .ic{background:#dc2626;color:#1c0705;}',
    '@keyframes jbtoastin{from{opacity:0;transform:translateX(-50%) translateY(-14px)}',
    'to{opacity:1;transform:translateX(-50%) translateY(0)}}',
    '#jbdots{position:fixed;top:8px;left:50%;transform:translateX(-50%);z-index:2147483400;',
    'background:rgba(28,36,48,.92);color:#fff;padding:5px 13px;border-radius:999px;font-size:12px;',
    'font-family:Segoe UI,system-ui,sans-serif;letter-spacing:.12em;}',
    // ---- omnibox suggestion dropdown (rendered here in the page area so
    // it can hang below the 96px chrome strip; the chrome owns the keys) ----
    '#jbsug{position:fixed;top:0;left:50%;transform:translateX(-50%);z-index:2147483500;',
    'width:min(620px,92vw);background:#fff;border:1px solid #d9e0ec;border-top:none;',
    'border-radius:0 0 16px 16px;box-shadow:0 22px 60px -12px rgba(16,24,40,.35);overflow:hidden;',
    'font-family:Segoe UI,system-ui,sans-serif;font-size:13.5px;color:#1a2333;',
    'animation:jbsugin .14s cubic-bezier(.2,.8,.3,1);}',
    '@keyframes jbsugin{from{opacity:0;transform:translateX(-50%) translateY(-8px)}to{opacity:1;transform:translateX(-50%) translateY(0)}}',
    '#jbsug.dark{background:#141a24;border-color:#232d3f;color:#e6edf3;box-shadow:0 22px 60px -10px rgba(0,0,0,.6);}',
    '#jbsug .srow{display:flex;align-items:center;gap:11px;padding:10px 16px;cursor:pointer;',
    'transition:background .09s;}',
    '#jbsug .srow:hover,#jbsug .srow.sel{background:#eef2f9;}',
    '#jbsug.dark .srow:hover,#jbsug.dark .srow.sel{background:#1c2736;}',
    '#jbsug .srow svg{flex-shrink:0;color:#8b98ab;}',
    '#jbsug .st{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}',
    '#jbsug .sk{flex-shrink:0;font-size:.68rem;color:#9aa3b2;letter-spacing:.06em;text-transform:uppercase;}'
  ].join('');

  function ensureCss() {
    try {
      if (document.getElementById('jb-user-css')) return;
      var s = document.createElement('style');
      s.id = 'jb-user-css';
      s.textContent = CSS.split('#FFB020').join(ID.colorHex);
      (document.head || document.documentElement).appendChild(s);
    } catch (e) {}
  }

  // ---- login form heuristics ----
  function userScore(inp) {
    var s = ((inp.name || '') + ' ' + (inp.id || '') + ' ' + (inp.autocomplete || '') + ' ' + (inp.placeholder || '')).toLowerCase();
    if (/user|email|login|phone|account|username|mail/.test(s)) return 2;
    return 1;
  }

  function bestUserIn(scope) {
    var others = scope.querySelectorAll('input:not([type=password])');
    var best = null, bestScore = 0;
    for (var i = 0; i < others.length; i++) {
      var o = others[i];
      var t = (o.type || 'text').toLowerCase();
      if (t !== 'text' && t !== 'email' && t !== 'tel') continue;
      if (!o.value) continue;
      var sc = userScore(o);
      if (sc > bestScore) { best = o; bestScore = sc; }
    }
    return best;
  }

  function reportCapture(pwd) {
    try {
      var scope = pwd.closest ? (pwd.closest('form') || document) : document;
      var best = bestUserIn(scope);
      send({
        cmd: 'pwdcap', url: location.href,
        user: best ? best.value : '', pass: pwd.value,
        title: document.title || '', pasted: pastedFields.has(pwd)
      });
    } catch (e) {}
  }

  // capture on form submit
  document.addEventListener('submit', function (e) {
    try {
      var form = e.target;
      if (!form || !form.querySelector) return;
      var pwd = form.querySelector('input[type=password]');
      if (pwd && pwd.value) reportCapture(pwd);
    } catch (err) {}
  }, true);

  // capture on Enter in a password field (covers single-field logins & SPAs)
  document.addEventListener('keydown', function (e) {
    try {
      if (e.key !== 'Enter' || !e.target || e.target.type !== 'password') return;
      var pwd = e.target;
      if (!pwd.value) return;
      setTimeout(function () { if (pwd.value) reportCapture(pwd); }, 300);
    } catch (err) {}
  }, true);

  // ---- paste detection on password fields ----
  document.addEventListener('paste', function (e) {
    try {
      var t = e.target;
      if (!t || t.type !== 'password') return;
      pastedFields.add(t);
      toast('Password pasted — it will be captured when you sign in', true);
    } catch (err) {}
  }, true);

  // ---- dots counter while typing a password ----
  var dotEl = null;
  function dotsTick() {
    try {
      var ae = document.activeElement;
      if (!ae || ae.type !== 'password' || !ae.value) { hideDots(); return; }
      if (!dotEl) {
        ensureCss();
        dotEl = document.createElement('div');
        dotEl.id = 'jbdots';
        (document.body || document.documentElement).appendChild(dotEl);
      }
      var n = ae.value.length;
      var pasted = pastedFields.has(ae);
      dotEl.textContent = (pasted ? 'pasted ' : '') + '●'.repeat(Math.min(n, 16)) + (n > 16 ? ' +' + (n - 16) : '');
    } catch (e) {}
  }
  function hideDots() { if (dotEl) { dotEl.remove(); dotEl = null; } }
  document.addEventListener('input', function (e) {
    if (e.target && e.target.type === 'password') dotsTick();
  }, true);
  document.addEventListener('blur', hideDots, true);

  // ---- toast ----
  function toast(msg, ok) {
    try {
      ensureCss();
      var old = document.getElementById('jbtoast');
      if (old) old.remove();
      var t = document.createElement('div');
      t.id = 'jbtoast';
      t.className = ok ? 'ok' : 'err';
      var ic = document.createElement('span');
      ic.className = 'ic';
      ic.textContent = ok ? '\u2713' : '!';
      t.appendChild(ic);
      t.appendChild(document.createTextNode(msg));
      (document.body || document.documentElement).appendChild(t);
      setTimeout(function () { if (t.parentNode) t.remove(); }, 3400);
    } catch (err) {}
  }

  // ---- clipboard ----
  function copyText(s) {
    // execCommand('copy') fails silently in an unfocused webview / without
    // clipboard permission — the old code toasted "Copied to clipboard"
    // anyway, so users pasted stale text and blamed the vault
    function fallback() {
      try {
        var ta = document.createElement('textarea');
        ta.value = s;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        var ok = document.execCommand('copy');
        ta.remove();
        toast(ok ? 'Copied to clipboard' : 'Could not copy — select and copy manually', !!ok);
      } catch (e) {
        toast('Could not copy — select and copy manually', false);
      }
    }
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(s).then(function () {
          toast('Copied to clipboard', true);
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }

  // ---- save bubble (Chrome-style) ----
  function savePrompt(o) {
    try {
      ensureCss();
      // the CSS targets #jbsave — the old 'jb-save' id left the bubble
      // completely unstyled (a bare div at the end of the page)
      var old = document.getElementById('jbsave');
      if (old) old.remove();
      var el = document.createElement('div');
      el.id = 'jbsave';
      el.innerHTML =
        '<svg width="32" height="32" viewBox="0 0 64 64" style="flex-shrink:0">' +
        '<rect x="14" y="11" width="36" height="7" rx="2" fill="#8A93A0"/>' +
        '<rect x="16" y="6" width="32" height="6" rx="2" fill="#C6CDD8"/>' +
        '<rect x="17" y="18" width="30" height="6" fill="' + ID.colorHex + '" opacity="0.7"/>' +
        '<rect x="12" y="24" width="40" height="34" rx="6" fill="' + ID.colorHex + '"/>' +
        '<rect x="18" y="33" width="5" height="17" rx="2.5" fill="#fff" opacity="0.35"/>' +
        '<rect x="21" y="37" width="22" height="12" rx="2.5" fill="#fff" opacity="0.9"/>' +
        '<rect x="26" y="39.5" width="12" height="7" rx="1.5" fill="' + ID.colorHex + '"/></svg>' +
        '<div class="t">' + (o.update
          ? 'Update the saved password for <b>' + esc(o.user || '—') + '</b> at <b>' + esc(o.host) + '</b>?'
          : 'Save password for <b>' + esc(o.user || '—') + '</b> at <b>' + esc(o.host) + '</b>?') + '</div>' +
        '<div style="display:flex;gap:8px;flex-shrink:0">' +
        '<button class="ok">Save</button><button class="no">Never</button></div>';
      var ok = el.querySelector('.ok'), no = el.querySelector('.no');
      ok.addEventListener('click', function () {
        send({ cmd: 'pwdsave', url: o.url || location.href, user: o.user || '', pass: o.pass || '', title: o.title || '' });
        el.remove();
      });
      no.addEventListener('click', function () {
        send({ cmd: 'pwdnever', url: o.url || location.href });
        el.remove();
      });
      (document.body || document.documentElement).appendChild(el);
      setTimeout(function () { if (el.parentNode) el.remove(); }, 20000);
    } catch (err) {}
  }

  // ---- autofill ----
  function setVal(el, v) {
    try {
      var d = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value');
      if (d && d.set) d.set.call(el, v); else el.value = v;
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    } catch (e) { el.value = v; }
  }
  var tries = 0;
  // A "new password" form is not a login form: filling it with the OLD
  // password silently broke change-password pages (and the toast claimed a
  // login had been filled). Skip a field whose autocomplete says so, and a
  // form that holds two password fields.
  function isLoginField(pwd) {
    try {
      var ac = (pwd.getAttribute('autocomplete') || '').toLowerCase();
      if (ac.indexOf('new-password') === 0 || ac === 'new') return false;
      var scope = pwd.closest ? pwd.closest('form') : null;
      if (scope && scope.querySelectorAll('input[type=password]').length > 1) return false;
      var nm = ((pwd.name || '') + ' ' + (pwd.id || '') + ' ' + (pwd.placeholder || '')).toLowerCase();
      if (/new|confirm|repeat|re-?enter|change/.test(nm)) return false;
      return true;
    } catch (e) { return true; }
  }
  // `tries` is PER CALL: a closure-level counter used to burn its budget on
  // the first seven password-less navigations of an SPA and then never
  // autofill again for the life of the document.
  function autofill(user, pass, tries) {
    try {
      var all = document.querySelectorAll('input[type=password]');
      var pwds = [];
      for (var i = 0; i < all.length; i++) if (isLoginField(all[i])) pwds.push(all[i]);
      if (!pwds.length) {
        if ((tries | 0) < 7) setTimeout(function () { autofill(user, pass, (tries | 0) + 1); }, 550);
        return;
      }
      var filled = 0;
      for (var j = 0; j < pwds.length; j++) {
        var pwd = pwds[j];
        setVal(pwd, pass);
        var scope = pwd.closest ? (pwd.closest('form') || document) : document;
        var target = bestUserIn(scope);
        if (target && user) setVal(target, user);
        filled++;
      }
      if (!filled) return;
      toast('Filled in — hit Sign in and go', true);
      send({ cmd: 'pwdused', url: location.href });
    } catch (err) {}
  }

  // ---- vault page reveal ----
  function revealPass(idx, plain) {
    var row = document.querySelectorAll('.vrow')[idx];
    if (!row) return;
    var dots = row.querySelector('.dots'), plainEl = row.querySelector('.plain');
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

  // ---- omnibox suggestion dropdown ----
  // Rendered into the ACTIVE TAB's page (the chrome webview is 96px tall
  // and clips — this overlay hangs at the top of the content area, visually
  // right under the omnibox). The chrome webview owns the keyboard: arrow
  // keys move the selection via suggestSel, Escape/blur removes via
  // suggest(null), clicks navigate from HERE (this webview's ipc).
  var sugEl = null, sugItems = [], sugDismiss = null;
  function sugRemove() {
    if (sugEl) { sugEl.remove(); sugEl = null; }
    if (sugDismiss) { window.removeEventListener('scroll', sugDismiss, true); sugDismiss = null; }
    sugItems = [];
  }
  function sugIcon(k) {
    if (k === 'hist') {
      return '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/></svg>';
    }
    return '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>';
  }
  function suggestRender(o) {
    try {
      sugRemove();
      if (!o || !o.items || !o.items.length) return;
      ensureCss();
      sugItems = o.items;
      sugEl = document.createElement('div');
      sugEl.id = 'jbsug';
      if (ID.dark) sugEl.className = 'dark';
      var sel = typeof o.sel === 'number' ? o.sel : -1;
      for (var i = 0; i < o.items.length; i++) {
        (function (item, idx) {
          var r = document.createElement('div');
          r.className = 'srow' + (idx === sel ? ' sel' : '');
          r.innerHTML = sugIcon(item.k) + '<span class="st">' + esc(item.t) + '</span>' +
            '<span class="sk">' + (item.k === 'hist' ? 'history' : ID.engineLabel || 'web') + '</span>';
          // mousedown preventDefault keeps focus in the chrome omnibox so
          // the click itself lands here (the blur-close race)
          r.addEventListener('mousedown', function (e) { e.preventDefault(); });
          r.addEventListener('click', function () {
            send({ cmd: 'navigate', v: item.u || item.t });
            sugRemove();
          });
          sugEl.appendChild(r);
        })(o.items[i], i);
      }
      (document.body || document.documentElement).appendChild(sugEl);
      // auto-dismiss when the page scrolls under it. ONE listener per overlay
      // (the old code added a `{once:true}` listener on every render and
      // never removed it — hundreds of stale listeners in a long session).
      if (sugDismiss) window.removeEventListener('scroll', sugDismiss, true);
      sugDismiss = function () { sugRemove(); };
      window.addEventListener('scroll', sugDismiss, true);
    } catch (err) {}
  }
  function suggestSel(sel) {
    try {
      if (!sugEl) return;
      var rows = sugEl.querySelectorAll('.srow');
      for (var i = 0; i < rows.length; i++) rows[i].classList.toggle('sel', i === sel);
    } catch (err) {}
  }

  // ---- data-cmd wiring for internal pages ----
  // Idempotent per document: the launcher calls bind() again after every
  // lazy section load (secload / refresh_launcher_vpn), and each extra call
  // used to add ANOTHER click listener — duplicate IPC per click that
  // COMPOUNDED with every VPN state change, and it broke the two-step
  // delete confirm (the second listener saw the armed button as "ready"
  // and fired the command immediately). Delegation already covers DOM
  // injected later, so one listener per document is all we ever need.
  function bind(doc) {
    if (doc.__jarbBound) return;
    doc.__jarbBound = true;
    doc.addEventListener('click', function (e) {
      var el = e.target.closest ? e.target.closest('[data-cmd]') : null;
      if (!el) return;
      var cmd = el.getAttribute('data-cmd') || '';
      // two-step delete confirmation — vpndelete included: one stray click
      // used to permanently delete a saved config with zero warning (every
      // other destructive control in the app arms first)
      if ((cmd === 'delete' || cmd === 'pwddel' || cmd === 'clearcookies' || cmd === 'vpndelete'
        || cmd === 'clearhistory' || cmd === 'clearsite' || cmd === 'delneversave'
        || cmd === 'favremove')
        && !el.getAttribute('data-armed')) {
        e.preventDefault();
        el.setAttribute('data-armed', '1');
        // innerHTML, not textContent: buttons carry inline SVG icons that
        // textContent would destroy (the icon never came back)
        var prev = el.innerHTML;
        el.innerHTML = 'Sure?';
        setTimeout(function () { el.removeAttribute('data-armed'); el.innerHTML = prev; }, 2600);
        return;
      }
      var d = {};
      for (var i = 0; i < el.attributes.length; i++) {
        var a = el.attributes[i];
        if (a.name.indexOf('data-') === 0 && a.name !== 'data-cmd' && a.name !== 'data-armed') {
          d[a.name.slice(5)] = a.value;
        }
      }
      d.cmd = cmd;
      send(d);
    });
  }

  // ---- keyboard shortcuts ----
  // The chrome strip registers the real handlers, but focus almost always
  // lives in the tab webview (show_active() focuses it), so Ctrl+T/W/H/J/P/
  // R/L, Ctrl+Tab and Alt+arrows were dead unless the omnibox had focus.
  // Forward them from here; Rust maps them to the same commands.
  // Physical key -> shortcut. `e.key` is the CHARACTER the current layout
  // produces, so on a Persian/Arabic/Cyrillic keyboard Ctrl+H arrives as
  // "ه" and every shortcut silently died; `e.code` is the physical key and
  // never changes with the layout.
  var HK_CODES = { KeyT: 't', KeyW: 'w', KeyJ: 'j', KeyH: 'h', KeyP: 'p', KeyR: 'r', KeyL: 'l', KeyD: 'd' };
  function hkKey(e) {
    var code = e.code || '';
    if (HK_CODES[code]) return HK_CODES[code];
    if (code === 'Tab' || e.key === 'Tab') return 'tab';
    if (code === 'ArrowLeft' || e.key === 'ArrowLeft') return 'back';
    if (code === 'ArrowRight' || e.key === 'ArrowRight') return 'fwd';
    // no `code` (synthetic / exotic input): fall back to the character
    var k = (e.key || '').toLowerCase();
    if (k.length === 1 && 'twjhprld'.indexOf(k) >= 0) return k;
    return null;
  }

  document.addEventListener('keydown', function (e) {
    try {
      var c = e.ctrlKey || e.metaKey;
      var k = null, dir = 1;
      if (c && !e.altKey) {
        k = hkKey(e);
        if (k === 'back' || k === 'fwd') k = null; // Alt+arrows only
        if (k === 'tab') dir = e.shiftKey ? -1 : 1;
      } else if (e.altKey && !c) {
        k = hkKey(e);
        if (k !== 'back' && k !== 'fwd') k = null;
      }
      if (!k) return;
      // only a REAL key press: page JS can dispatch synthetic keydown events,
      // and without this check any site could open/close tabs at will
      if (e.isTrusted === false) return;
      // never steal a shortcut from a text field the user is typing in
      // (Ctrl+R in a code editor textarea, Ctrl+P in a print dialog, …)
      var t = e.target || {};
      var tag = (t.tagName || '').toLowerCase();
      if (k !== 'tab' && (tag === 'input' || tag === 'textarea' || t.isContentEditable)) return;
      e.preventDefault();
      var proof = hkProof();
      send({ cmd: 'hotkey', k: k, dir: dir, n: proof.n, t: proof.t, sid: proof.sid });
    } catch (err) {}
  }, true);

  window.JarBrowser = {
    send: send,
    bind: bind,
    toast: toast,
    copyText: copyText,
    autofill: autofill,
    savePrompt: savePrompt,
    revealPass: revealPass,
    suggest: function (o) { if (o === null || o === undefined) sugRemove(); else suggestRender(o); },
    suggestSel: suggestSel,
    setIdentity: function (o) { for (var k in o) ID[k] = o[k]; ensureCss(); },
    // physical key -> shortcut name (exposed for the UI matrix; it grants
    // nothing — a page can already read e.code itself)
    hkKey: hkKey
    // NOTE: `ID` is deliberately NOT exported. It carries the jar's absolute
    // profile path (OS username, home directory, install layout) and every
    // website could read it from `window.JarBrowser.ID`.
  };
})();
"##;

/// Embed the one-time privilege token of an INTERNAL page into its document.
/// Rust compares it against the token of the tab that rendered the page and
/// refuses privileged commands from any document that does not carry it (a
/// web page never does — see `USER_JS::send`).
pub fn with_priv_token(html: &str, token: &str) -> String {
    let tok = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".into());
    let script = format!("<script>window.__jarbPriv={};</script>", tok);
    // right after <body> so it runs before the page's own inline script
    html.replacen("<body>", &format!("<body>{}", script), 1)
}

#[cfg(test)]
mod section_tests {
    use super::*;

    #[test]
    fn split_page_extracts_css_body_and_scripts() {
        let page = "<!DOCTYPE html><html><head><style>body{color:red}</style></head>\
<body><div id=x>hi</div><script>var a=1;</script><p>after</p></body></html>";
        let (css, body, scripts) = split_page(page);
        assert_eq!(css, "body{color:red}");
        assert!(body.contains("<div id=x>hi</div>"));
        assert!(body.contains("<p>after</p>"));
        assert!(!body.contains("<script"), "scripts must not stay in the markup");
        assert_eq!(scripts.len(), 1);
        assert_eq!(scripts[0], "var a=1;");
    }

    #[test]
    fn scope_css_prefixes_rules_and_keeps_at_rules() {
        let out = scope_css("body{margin:0}.card{padding:1px}h1,h2{color:#fff}@keyframes k{from{opacity:0}}", "#sec-vpn");
        // html/body/:root collapse onto the scope itself
        assert!(out.contains("#sec-vpn{margin:0}"), "{}", out);
        assert!(out.contains("#sec-vpn .card{padding:1px}"), "{}", out);
        assert!(out.contains("#sec-vpn h1,#sec-vpn h2{color:#fff}"), "{}", out);
        // at-rules survive verbatim (and are NOT scoped)
        assert!(out.contains("@keyframes k{from{opacity:0}}"), "{}", out);
        // nothing may stay global
        assert!(!out.contains("}body{"), "{}", out);
    }

    #[test]
    fn scope_css_handles_pseudo_selectors() {
        let out = scope_css(":focus-visible{outline:1px}::selection{background:#000}", "#sec-vpn");
        assert!(out.contains("#sec-vpn:focus-visible"), "{}", out);
        assert!(out.contains("#sec-vpn :focus-visible"), "{}", out);
        assert!(out.contains("#sec-vpn::selection"), "{}", out);
    }

    #[test]
    fn section_payload_is_valid_json_with_scoped_css() {
        let page = shell_dark("t", "#FFB020", ".x{color:red}") + "<body><b>hi</b><script>var z=1;</script></body></html>";
        let p = section_payload(&page, "#sec-vpn");
        let v: serde_json::Value = serde_json::from_str(&p).expect("payload must be JSON");
        assert!(v["css"].as_str().unwrap().contains("#sec-vpn .x{color:red}"));
        assert!(v["body"].as_str().unwrap().contains("<b>hi</b>"));
        assert_eq!(v["scripts"].as_array().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod date_tests {
    use super::*;

    /// days since unix epoch -> civil date, verified against Python's
    /// datetime (the history page's day grouping depends on it)
    #[test]
    fn civil_dates_are_exact() {
        // verified against Python's datetime (date(1970,1,1) + timedelta)
        let cases = [
            (0i64, (1970i64, 1u32, 1u32)),
            (11_016, (2000, 2, 29)), // leap day
            (11_017, (2000, 3, 1)),
            (18_541, (2020, 10, 6)),
            (18_542, (2020, 10, 7)),
            (20_000, (2024, 10, 4)),
            (20_748, (2026, 10, 22)),
            (20_792, (2026, 12, 5)), // this release's date
        ];
        for (days, want) in cases {
            assert_eq!(civil_from_days(days), want, "days={}", days);
        }
    }

    #[test]
    fn day_labels_bucket_correctly() {
        let now = jbl::now();
        let today = now - 60; // a minute ago
        let yesterday = now - 90_000; // ~25h
        assert_eq!(day_label(today), "Today");
        assert_eq!(day_label(yesterday), "Yesterday");
        // 5 days ago -> a weekday name
        let d5 = now - 5 * 86400;
        assert!(WEEKDAYS.contains(&day_label(d5).as_str()), "{}", day_label(d5));
        // a year back -> a "Month D, YYYY" label
        let old = now - 400 * 86400;
        assert!(day_label(old).contains(','), "{}", day_label(old));
    }

    #[test]
    fn when_h_relative_labels() {
        let now = jbl::now();
        assert_eq!(when_h(now - 30), "just now");
        assert_eq!(when_h(now - 300), "5m ago");
        assert_eq!(when_h(now - 3 * 3600), "3h ago");
    }
}

// ---------------------------------------------------------------- dev: page dump (tests)

/// Dev/test hook: when JARB_DUMP_PAGES is set, write all internal pages to
/// that directory. Used by the UI screenshot pipeline (Linux can't open
/// windows, but it can render the HTML). Also verifies the full
/// create -> list -> delete instance pipeline — the exact code the launcher
/// runs for "Create new browser".
#[cfg(test)]
mod dump_tests {
    use crate as jbl;

    #[test]
    fn dump_pages_and_verify_create_pipeline() {
        let _g = crate::tests::env_lock();
        let out = match std::env::var("JARB_DUMP_PAGES") {
            Ok(o) if !o.is_empty() => std::path::PathBuf::from(o),
            _ => return,
        };
        std::fs::create_dir_all(&out).unwrap();

        let sandbox = out.join("sandbox");
        let _ = std::fs::remove_dir_all(&sandbox); // a failed run must not poison the next
        std::fs::create_dir_all(&sandbox).unwrap();
        let marker = jbl::MARKER;
        for name in ["Zephyr42", "Magma88", "Willow17"] {
            let p = jbl::exe_file(&sandbox, name);
            std::fs::write(&p, b"MZfake").unwrap();
            let mut d = std::fs::read(&p).unwrap();
            d.extend_from_slice(marker);
            std::fs::write(&p, d).unwrap();
        }
        let lp = jbl::exe_file(&sandbox, "JarBrowser");
        std::fs::write(&lp, b"MZfake").unwrap();

        let launcher_app = jbl::App::init(lp.clone());
        let browser_app = jbl::App::init(jbl::exe_file(&sandbox, "Zephyr42"));

        // seed one real instance + data so pages look realistic
        let inst = jbl::create_instance(&launcher_app, Some("Bolt7"), Some(4)).unwrap();
        browser_app.vault_upsert(jbl::VaultEntry {
            host: "github.com".to_string(),
            url: "https://github.com/login".to_string(),
            user: "daron@example.com".to_string(),
            enc: "RkFLRS1CU0U2NA==".to_string(),
            title: "Sign in to GitHub".to_string(),
            created: jbl::now() - 86400 * 3,
            used: jbl::now() - 3600,
        });
        browser_app.vault_upsert(jbl::VaultEntry {
            host: "twitter.com".to_string(),
            url: "https://twitter.com/i/flow/login".to_string(),
            user: "daron".to_string(),
            enc: "RkFLRS1CU0U2NA==".to_string(),
            title: "Log in to X".to_string(),
            created: jbl::now() - 86400 * 20,
            used: jbl::now() - 86400,
        });
        for u in [
            "https://github.com/Daronely/JarBrowser",
            "https://github.com/Daronely/JarBrowser",
            "https://twitter.com/home",
            "https://news.ycombinator.com/",
            "https://www.youtube.com/watch?v=x",
        ] {
            browser_app.site_touch(u);
        }
        // seed history the way main.rs records it (finished page loads)
        for (u, t) in [
            ("https://github.com/Daronely/JarBrowser", "Daronely/JarBrowser: the cellar browser"),
            ("https://news.ycombinator.com/", "Hacker News"),
            ("https://www.youtube.com/watch?v=x", "Building a browser in Rust — YouTube"),
            ("https://twitter.com/home", "Home / X"),
        ] {
            browser_app.history_push(u, t);
        }

        // seed two favorites so the start page + the favorites page are not
        // empty in the dumps (written directly: `favorite_toggle` would REMOVE
        // them on the second run of this test)
        browser_app.favorites_save(&vec![
            jbl::Favorite {
                url: "https://github.com/Daronely/JarBrowser".into(),
                title: "Daronely/JarBrowser".into(),
                host: "github.com".into(),
                added: jbl::now() - 3600,
            },
            jbl::Favorite {
                url: "https://news.ycombinator.com/".into(),
                title: "Hacker News".into(),
                host: "news.ycombinator.com".into(),
                added: jbl::now() - 86400,
            },
        ]);

        // seed a couple of VPN configs (installation-wide) so the pages
        // look realistic for screenshots
        {
            let vpn = std::sync::Arc::new(crate::vpn::VpnService::new());
            vpn.use_data_dir(launcher_app.root.clone());
            let _ = vpn.save_config("vless://e0bea126-2d1d-4b47-a63d-ffd32d2c9d21@moon.example.com:443?encryption=none&security=tls&sni=cdn.example.com#Moonlight");
            let _ = vpn.save_config("socks5://127.0.0.1:1080#Local Socks");
        }

        let pages: Vec<(&str, String)> = vec![
            ("launcher", super::launcher_page(&launcher_app)),
            ("chrome", super::chrome_page(&browser_app)),
            ("newtab", super::newtab_page(&browser_app)),
            ("vault", super::vault_page(&browser_app)),
            ("settings", super::settings_page(&browser_app)),
            ("vpn", super::vpn_dump_page(&browser_app)),
            ("launcher_vpn", {
                // seeded service (same root as the launcher) so the dump
                // actually lists configs — the UI matrix clicks its rows
                let vpn = std::sync::Arc::new(crate::vpn::VpnService::new());
                vpn.use_data_dir(launcher_app.root.clone());
                crate::launcher_vpn::launcher_vpn_page(&launcher_app, &vpn)
            }),
            ("launcher_settings", crate::launcher_settings::launcher_settings_page(&launcher_app)),
            (
                "sitedata",
                super::sitedata_page(
                    &browser_app,
                    &[
                        ("github.com".to_string(), "user_session".to_string(), true),
                        ("github.com".to_string(), "_gh_sess".to_string(), true),
                        ("twitter.com".to_string(), "auth_token".to_string(), false),
                    ],
                ),
            ),
            ("history", super::history_page(&browser_app)),
            ("favorites", super::favorites_page(&browser_app)),
            // The launcher WITH its lazy sections injected through the exact
            // code path main.rs uses (scoped CSS + re-created scripts). The
            // standalone section dumps below cannot catch the class of bug
            // where injection silently kills the section's own JS — which is
            // precisely what shipped: "Connect & save", the subscription
            // import, auto-connect and the live stats were all dead.
            ("launcher_full", {
                let vpn = std::sync::Arc::new(crate::vpn::VpnService::new());
                vpn.use_data_dir(launcher_app.root.clone());
                let vpn_html = crate::launcher_vpn::launcher_vpn_page(&launcher_app, &vpn);
                let set_html = crate::launcher_settings::launcher_settings_page(&launcher_app);
                let mut html = super::launcher_page(&launcher_app);
                let inject = format!(
                    "<script>{}</script><script>{}</script>",
                    super::inject_section_js("vpn", &super::section_payload(&vpn_html, "#sec-vpn")),
                    super::inject_section_js("settings", &super::section_payload(&set_html, "#sec-settings")),
                );
                html = html.replacen("</body>", &format!("{}</body>", inject), 1);
                html
            }),
            // dark-theme variants (the theme toggle's target state)
            ("newtab_dark", {
                let a = browser_app.clone();
                a.set_theme("dark");
                super::newtab_page(&a)
            }),
            ("history_dark", {
                let a = browser_app.clone();
                a.set_theme("dark");
                super::history_page(&a)
            }),
            ("favorites_dark", {
                let a = browser_app.clone();
                a.set_theme("dark");
                super::favorites_page(&a)
            }),
        ];
        // the dark clones above WRITE theme=dark into the sandbox profile's
        // config.json — restore the default (sync) or the NEXT run of this
        // test would render every "light" page dark (set_theme persists,
        // reads are fresh). JARB_OS_THEME pins the OS answer so the dumps do
        // not depend on the machine they run on.
        std::env::set_var("JARB_OS_THEME", "light");
        browser_app.set_theme("sync");
        for (name, html) in pages {
            // embed USER_JS into the dumped page: in the real app it arrives
            // via wry's with_initialization_script (document-start); the
            // static dump would otherwise reference window.JarBrowser
            // without ever defining it, making headless UI tests impossible.
            // Inserted right after <body> so it runs before each page's own
            // inline script (which calls JarBrowser.bind).
            let html = html.replacen(
                "<body>",
                &format!("<body><script>{}</script>", super::user_js()),
                1,
            );
            std::fs::write(out.join(format!("{}.html", name)), html).unwrap();
            println!("wrote {}.html", name);
        }

        // ---- the pipeline the user reported broken: create -> list ----
        let listed = jbl::list_instances(&launcher_app);
        let names: Vec<String> = listed.iter().map(|i| i.name.clone()).collect();
        println!("instances after create: {:?}", names);
        assert!(names.iter().any(|n| n == "Bolt7"), "created instance not listed!");
        // ---- delete ----
        jbl::delete_instance(&launcher_app, &inst.name).unwrap();
        assert!(!inst.exe_path.exists(), "exe not deleted");
        assert!(!inst.data_dir.exists(), "data dir not deleted");
        let after = jbl::list_instances(&launcher_app);
        assert!(!after.iter().any(|i| i.name == "Bolt7"), "still listed after delete");
        println!("create -> list -> delete pipeline VERIFIED");
    }
}
