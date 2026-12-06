//! JarBrowser 3.0 — Windows GUI entry point (tao + wry).
//!
//! Two window kinds, one binary:
//! - `JarBrowser.exe` (launcher): a manager window — the browser list with
//!   create / launch / delete / open-data actions. Creating a browser writes
//!   a *new exe* with a random name & jar color; each is fully isolated.
//! - any other exe name (browser): a tabbed browser window — tab strip +
//!   toolbar + address bar (chrome webview) on top, page webviews as tabs
//!   below. Popups open as tabs. Internal pages (new tab, passwords,
//!   settings, site data) are rendered into tabs.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
use std::arch::global_asm;

// Trampolines for the five WebView2Loader.dll imports; real addresses are
// filled by loader::init at startup (the DLL is embedded in this exe and
// extracted to C:\JarBrowser\bin). Keeps the exe fully standalone.
#[cfg(windows)]
global_asm!(
    r#"
.section .data
.globl JARB_PTR_CompareBrowserVersions
.balign 8
JARB_PTR_CompareBrowserVersions: .quad 0
.globl JARB_PTR_CreateCoreWebView2Environment
.balign 8
JARB_PTR_CreateCoreWebView2Environment: .quad 0
.globl JARB_PTR_CreateCoreWebView2EnvironmentWithOptions
.balign 8
JARB_PTR_CreateCoreWebView2EnvironmentWithOptions: .quad 0
.globl JARB_PTR_GetAvailableCoreWebView2BrowserVersionString
.balign 8
JARB_PTR_GetAvailableCoreWebView2BrowserVersionString: .quad 0
.globl JARB_PTR_GetAvailableCoreWebView2BrowserVersionStringWithOptions
.balign 8
JARB_PTR_GetAvailableCoreWebView2BrowserVersionStringWithOptions: .quad 0

.section .text
.globl CompareBrowserVersions
CompareBrowserVersions:
    jmp qword ptr [rip + JARB_PTR_CompareBrowserVersions]
.globl CreateCoreWebView2Environment
CreateCoreWebView2Environment:
    jmp qword ptr [rip + JARB_PTR_CreateCoreWebView2Environment]
.globl CreateCoreWebView2EnvironmentWithOptions
CreateCoreWebView2EnvironmentWithOptions:
    jmp qword ptr [rip + JARB_PTR_CreateCoreWebView2EnvironmentWithOptions]
.globl GetAvailableCoreWebView2BrowserVersionString
GetAvailableCoreWebView2BrowserVersionString:
    jmp qword ptr [rip + JARB_PTR_GetAvailableCoreWebView2BrowserVersionString]
.globl GetAvailableCoreWebView2BrowserVersionStringWithOptions
GetAvailableCoreWebView2BrowserVersionStringWithOptions:
    jmp qword ptr [rip + JARB_PTR_GetAvailableCoreWebView2BrowserVersionStringWithOptions]
"#
);

use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use jarbrowser_lib as jbl;
use jarbrowser_lib::ui;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use wry::{
    PageLoadEvent, ProxyConfig, ProxyEndpoint, Rect, WebContext, WebView, WebViewBuilder,
    http::Request,
};

#[cfg(windows)]
mod loader;
#[cfg(windows)]
mod win_icon;

/// Height of the chrome (tab strip + toolbar) strip, logical px.
const CHROME_H: f64 = 96.0;

/// The window is frameless (its own caption buttons live in the chrome
/// strip), so a thin strip of the PARENT window is left free around the
/// webviews: that is where the OS hit-test can start a resize drag on every
/// edge and corner (a child webview swallows the mouse, so the parent would
/// never see it). Collapsed to 0 while maximized.
const GUTTER: f64 = 6.0;

/// The window background behind the gutters — the chrome strip's own colour,
/// so the frame reads as part of the UI.
const FRAME_RGB: (u8, u8, u8) = (11, 15, 22);

/// True while a jar is being sealed on the background thread; further
/// create requests bounce until it finishes (dedup, storm-proof).
static CREATING: AtomicBool = AtomicBool::new(false);

/// Tab webview ids. wry defaults to the container HWND / WebView pointer,
/// which the OS recycles as soon as a webview drops — a queued TabMeta or
/// popup event from a destroyed tab could then land on a NEW tab (wrong
/// title, wrong history entry, autofill for the wrong host). Explicit ids
/// never repeat, so stale events resolve to nothing.
static NEXT_TAB_ID: AtomicU64 = AtomicU64::new(1);

/// One tab of a browser window: a child webview + last known url/title.
struct Tab {
    wv: WebView,
    url: String,
    title: String,
    /// a navigation is in flight (the chrome strip shows a spinner + bar)
    loading: bool,
    /// the one-time privilege token of the INTERNAL document currently in
    /// this tab ("" while a web page is). Privileged IPC must carry it — see
    /// `ui::with_priv_token` and the gate in `tab_msg`.
    priv_tok: String,
    /// the save-password bubble Rust offered on this tab: (host, password).
    /// `pwdsave` / `pwdnever` are only honoured while it is pending and only
    /// for that host + password, so a page cannot write (or overwrite) the
    /// vault entry of its own site on its own.
    pending_pwd: Option<(String, String)>,
}

/// A window: launcher (single webview, is_launcher=true) or browser
/// (chrome webview + tab webviews + an optional VPN dock at the bottom).
struct Win {
    window: Window,
    /// launcher: the whole window. browser: the top chrome strip.
    chrome: WebView,
    tabs: Vec<Tab>,
    active: usize,
    last_size: (f64, f64),
    scale: f64,
    is_launcher: bool,
    /// this window's own identity (theme, favorites, vault…) — the chrome
    /// strip needs it to paint per-tab state (the favorites star).
    app: jbl::App,
    /// deferred new-tab request (needs the shared WebContext)
    pending_tab: Option<Option<String>>,
    /// browser only: the VPN panel docked at the bottom (None = closed)
    vpn_dock: Option<WebView>,
    /// deferred dock toggle request (needs the shared WebContext)
    pending_dock: Option<bool>,
    /// last-seen jar-shelf fingerprint; focus only reloads when it changes
    shelf_sig: u64,
    /// the omnibox query the latest in-flight suggestion request carries
    /// (stale network replies are dropped against it)
    suggest_q: String,
    /// last tab-list payload pushed to the chrome strip (skip identical
    /// re-renders: rebuilding the strip mid-click eats the click)
    tabs_sent: String,
    /// our own maximize state (Windows maximizes to the monitor work area
    /// itself; the OS maximize would cover the taskbar on a frameless window)
    maximized: bool,
    /// true while the OS (not our caption button) maximized the window — the
    /// only case where `is_maximized()` going false means "the user restored
    /// it", so our own state has to follow
    os_max: bool,
    /// outer position + inner size to restore when un-maximizing
    restore: Option<(i32, i32, u32, u32)>,
    /// last outer position while NOT maximized (what an OS maximize should
    /// restore to; reading it from the maximized window stored the maximized
    /// geometry, so "restore" never went back)
    last_pos: Option<(i32, i32)>,
}

impl Win {
    fn tab_index_by_hwnd(&self, hwnd: u64) -> Option<usize> {
        self.tabs
            .iter()
            .position(|t| t.wv.id().parse::<u64>().ok() == Some(hwnd))
    }

    fn tab_url_by_hwnd(&self, hwnd: u64) -> Option<String> {
        self.tabs
            .iter()
            .find(|t| t.wv.id().parse::<u64>().ok() == Some(hwnd))
            .map(|t| t.url.clone())
    }

    /// the resize gutter for this window (0 while maximized)
    fn gutter(&self) -> f64 {
        if self.maximized { 0.0 } else { GUTTER }
    }

    /// content rect of tab webviews: below the chrome, above the VPN dock,
    /// inside the resize gutters.
    fn content_rect(&self, w: f64, h: f64) -> Rect {
        let dock = if self.vpn_dock.is_some() { jbl::vpn_page::DOCK_H } else { 0.0 };
        let g = self.gutter();
        Rect {
            position: LogicalPosition::new(g, CHROME_H).into(),
            size: LogicalSize::new((w - 2.0 * g).max(0.0), (h - CHROME_H - dock - g).max(0.0)).into(),
        }
    }

    /// tab list push + VPN bolt state sync (chrome shows dock open/closed)
    fn sync_tabs(&mut self) {
        // one read of favorites.json per push, not one per tab
        let favs = self.app.favorites();
        let tabs: Vec<serde_json::Value> = self
            .tabs
            .iter()
            .map(|t| {
                serde_json::json!({
                    "title": if t.title.is_empty() { "New Tab".into() } else { t.title.clone() },
                    "url": t.url,
                    "loading": t.loading,
                    // only the active tab's star state is painted, but every
                    // row carries it so the payload stays a pure function of
                    // the tab list (the strip's "skip identical" guard)
                    "fav": !t.url.is_empty() && favs.iter().any(|f| f.url == t.url),
                })
            })
            .collect();
        let payload = serde_json::to_string(&tabs).unwrap_or_else(|_| "[]".into());
        let key = format!("{}|{}", payload, self.active);
        if key == self.tabs_sent {
            return; // nothing changed — re-rendering the strip mid-click
                    // swallows the click (WebView2 "press twice" class)
        }
        self.tabs_sent = key;
        eval(
            &self.chrome,
            &format!(
                "if(window.JarChrome)JarChrome.setTabs({},{});",
                payload, self.active
            ),
        );
    }

    /// reflect dock-open state into the toolbar bolt
    fn sync_vpn_bolt(&self) {
        let on = self.vpn_dock.is_some();
        eval(
            &self.chrome,
            &format!("if(window.JarChrome)JarChrome.setVpn({});", if on { "true" } else { "false" }),
        );
    }

    fn show_active(&mut self) {
        for (i, t) in self.tabs.iter().enumerate() {
            let _ = t.wv.set_visible(i == self.active);
        }
        if let Some(t) = self.tabs.get(self.active) {
            let _ = t.wv.focus();
        }
        self.sync_tabs();
    }

    fn relayout(&mut self) {
        let phys = self.window.inner_size();
        let w = phys.width as f64 / self.scale;
        let h = phys.height as f64 / self.scale;
        self.last_size = (w, h);
        let g = self.gutter();
        if self.is_launcher {
            // the launcher's page fills the window inside the gutters
            let _ = self.chrome.set_bounds(Rect {
                position: LogicalPosition::new(g, g).into(),
                size: LogicalSize::new((w - 2.0 * g).max(0.0), (h - 2.0 * g).max(0.0)).into(),
            });
            return;
        }
        let chrome = Rect {
            position: LogicalPosition::new(g, g).into(),
            size: LogicalSize::new((w - 2.0 * g).max(0.0), (CHROME_H - g).max(0.0)).into(),
        };
        let _ = self.chrome.set_bounds(chrome);
        let content = self.content_rect(w, h);
        for t in &self.tabs {
            let _ = t.wv.set_bounds(content);
        }
        if let Some(d) = &self.vpn_dock {
            let _ = d.set_bounds(Rect {
                position: LogicalPosition::new(g, (h - jbl::vpn_page::DOCK_H - g).max(0.0)).into(),
                size: LogicalSize::new((w - 2.0 * g).max(0.0), jbl::vpn_page::DOCK_H.min(h)).into(),
            });
        }
    }

    /// Create a tab webview as a child of this window. Handlers get their
    /// identity via an Arc<AtomicU64> slot we fill right after build.
    /// When the VPN is connected the webview is built with a SOCKS5 proxy,
    /// so only this browser's traffic goes through the tunnel.
    fn new_tab(&mut self, ctx: &mut WebContext, app: &jbl::App, url: Option<String>) {
        let rect = self.content_rect(self.last_size.0, self.last_size.1);
        let slot = Arc::new(AtomicU64::new(0));
        let (s_ipc, s_title, s_load) = (slot.clone(), slot.clone(), slot.clone());
        // our own never-reused id (see NEXT_TAB_ID)
        let tab_id = NEXT_TAB_ID.fetch_add(1, Ordering::SeqCst);
        let id_str = tab_id.to_string();

        let b = WebViewBuilder::new_with_web_context(ctx)
            .with_id(&id_str)
            .with_bounds(rect)
            .with_initialization_script(ui::user_js())
            .with_ipc_handler({
                let proxy = current_proxy();
                move |req: Request<String>| {
                    let hwnd = s_ipc.load(Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::TabMsg(hwnd, req.body().to_string()));
                }
            })
            .with_document_title_changed_handler({
                let proxy = current_proxy();
                move |title| {
                    let hwnd = s_title.load(Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::TabMeta(hwnd, title, String::new()));
                }
            })
            .with_on_page_load_handler({
                let proxy = current_proxy();
                move |ev: PageLoadEvent, url: String| {
                    let hwnd = s_load.load(Ordering::SeqCst);
                    let finished = matches!(ev, PageLoadEvent::Finished);
                    // the loading animation (tab spinner + shimmer bar) is
                    // driven from here: Started/Finished are the only honest
                    // signal that a navigation is in flight
                    let _ = proxy.send_event(UserEvent::TabLoad(hwnd, !finished));
                    let _ = proxy.send_event(UserEvent::TabMeta(
                        hwnd,
                        String::new(),
                        if finished { url } else { String::new() },
                    ));
                }
            })
            .with_new_window_req_handler({
                let proxy = current_proxy();
                let s_win = slot.clone();
                move |uri, _f| {
                    // popups (target=_blank) become a new tab in the window
                    // that OWNS this tab (not an arbitrary browser window)
                    let hwnd = s_win.load(Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::NewTab(hwnd, uri));
                    wry::NewWindowResponse::Deny
                }
            })
            .with_clipboard(true)
            .with_devtools(false)
            // downloads land in the configured folder; toast when done
            .with_download_started_handler({
                let dir = app.downloads_dir();
                move |_url, path: &mut std::path::PathBuf| {
                    if let Some(name) = path.file_name() {
                        *path = dir.join(name);
                    }
                    true
                }
            })
            .with_download_completed_handler({
                let proxy = current_proxy();
                let s_ipc2 = slot.clone();
                move |_url, path, ok| {
                    // resolve the tab (hwnd slot) and toast on its chrome
                    let hwnd = s_ipc2.load(Ordering::SeqCst);
                    let name = path
                        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                        .unwrap_or_else(|| "file".into());
                    let _ = proxy.send_event(UserEvent::DownloadDone(hwnd, name, ok));
                }
            });

        // route this tab through the local proxy. The endpoint is CONSTANT for
        // the life of the process (the local SOCKS5 listener switches between
        // "direct" and "through the tunnel" internally), so every webview in
        // the process is created with byte-identical WebView2 environment
        // options — which is what keeps tab creation working after a connect.
        let b = match proxy_config() {
            Some(p) => b.with_proxy_config(p),
            None => b,
        };

        let tab_url = url.clone().unwrap_or_default();
        let title = match url.as_deref() {
            Some(_) => String::new(),
            None => "New Tab".to_string(),
        };
        // an internal page (the start page) gets its own privilege token; a
        // web page gets none, so it can never drive a privileged command
        let priv_tok = if url.is_some() { String::new() } else { new_priv_token() };
        let b = match url {
            Some(u) => b.with_url(&u),
            None => b.with_html(ui::with_priv_token(&ui::newtab_page(app), &priv_tok)),
        };

        let wv = match b.build_as_child(&self.window) {
            Ok(wv) => wv,
            Err(e) => {
                // a failed tab must not kill the whole browser
                eprintln!("[jarbrowser] tab webview failed: {}", e);
                toast(&self.chrome, &format!("This tab could not open: {}", e), false);
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(app.root.join("crash.log"))
                {
                    use std::io::Write;
                    let _ = writeln!(f, "tab webview failed: {}", e);
                }
                return;
            }
        };
        let hwnd: u64 = wv.id().parse().unwrap_or(0);
        slot.store(hwnd, Ordering::SeqCst);
        // a tab opened on a URL is navigating right now; the start page is
        // local and its load events flip this back within a frame
        let loading = !tab_url.is_empty();
        self.tabs.push(Tab {
            wv,
            url: tab_url,
            title,
            loading,
            priv_tok,
            pending_pwd: None,
        });
        self.active = self.tabs.len() - 1;
        self.show_active();
    }

    /// Create (or refresh) the VPN dock webview at the bottom of the window.
    fn open_vpn_dock(&mut self, ctx: &mut WebContext, app: &jbl::App, vpn: &Arc<jbl::vpn::VpnService>) {
        let (w, h) = self.last_size;
        let g = self.gutter();
        let rect = Rect {
            position: LogicalPosition::new(g, (h - jbl::vpn_page::DOCK_H - g).max(0.0)).into(),
            size: LogicalSize::new((w - 2.0 * g).max(0.0), jbl::vpn_page::DOCK_H.min(h)).into(),
        };
        let p = current_proxy();
        let wid = self.window.id();
        let b = WebViewBuilder::new_with_web_context(ctx)
            .with_bounds(rect)
            .with_html(jbl::vpn_page::vpn_page(app, vpn))
            .with_initialization_script(ui::user_js())
            .with_ipc_handler(move |req: Request<String>| {
                let _ = p.send_event(UserEvent::DockMsg(wid, req.body().to_string()));
            })
            // the dock never navigates to the web
            .with_navigation_handler(|uri| !uri.starts_with("http"));
        // same proxy options as every other webview (see LOCAL_PROXY)
        let b = match proxy_config() {
            Some(pc) => b.with_proxy_config(pc),
            None => b,
        };
        match b.build_as_child(&self.window) {
            Ok(wv) => {
                // the dock owns focus on open: its first click must land
                // (pick-a-config chips), not vanish into focus negotiation
                let _ = wv.focus();
                self.vpn_dock = Some(wv);
                self.relayout();
                self.sync_vpn_bolt();
            }
            Err(e) => {
                eprintln!("[jarbrowser] vpn dock failed: {}", e);
                toast(&self.chrome, &format!("VPN panel failed: {}", e), false);
            }
        }
    }

    fn close_vpn_dock(&mut self) {
        self.vpn_dock = None;
        self.relayout();
        self.sync_vpn_bolt();
        if let Some(t) = self.tabs.get(self.active) {
            let _ = t.wv.focus();
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            return; // always keep one tab
        }
        if idx < self.tabs.len() {
            self.tabs.remove(idx);
            // closing a tab LEFT of the active one must keep the same tab
            // active (the old code silently switched to the next tab)
            if idx < self.active {
                self.active -= 1;
            } else if self.active >= self.tabs.len() {
                self.active = self.tabs.len() - 1;
            }
            self.show_active();
        }
    }

    /// load an internal page into the active tab (used by chrome buttons)
    fn render_internal(&mut self, app: &jbl::App, html: String, title: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            // a FRESH privilege token per render: the previous document (which
            // may have been a hostile web page still draining its IPC queue)
            // cannot use it, and the new page gets it embedded in its HTML.
            let tok = new_priv_token();
            let _ = tab.wv.load_html(&ui::with_priv_token(&html, &tok));
            tab.priv_tok = tok;
            tab.title = title.to_string();
            tab.url = String::new();
            tab.loading = true;
            tab.pending_pwd = None;
            eval(
                &tab.wv,
                &format!(
                    "if(window.JarBrowser)JarBrowser.setIdentity({});",
                    app_identity(app)
                ),
            );
            // the freshly-rendered page must own keyboard focus, else the
            // first click after opening it lands nowhere (the classic
            // "press it twice" WebView2 behavior when the hosting webview
            // was never focused)
            let _ = tab.wv.focus();
        }
        self.sync_tabs();
    }

    /// The webview an internal-page reply must land in: the active TAB.
    /// Internal pages (vault, settings, history…) live in tab webviews — the
    /// chrome strip is 96px tall and has none of their DOM, so replying
    /// there made "Show", "Copy" and the add-form error silently no-op.
    fn page_wv(&self) -> Option<&WebView> {
        self.tabs.get(self.active).map(|t| &t.wv)
    }
}

fn app_identity(app: &jbl::App) -> String {
    serde_json::json!({
        "name": app.name,
        "colorHex": jbl::color_hex(app.color),
        "colorIdx": app.color,
        "profile": app.profile.to_string_lossy(),
        "isLauncher": app.is_launcher,
        // the injected overlay (omnibox dropdown, save bubble, toasts) themes
        // itself from these two — omitting them left a light dropdown on dark
        // pages and labelled every engine row "web"
        "dark": app.theme() == "dark",
        "engineLabel": jbl::ENGINES
            .iter()
            .find(|(k, _, _)| *k == app.engine())
            .map(|(_, l, _)| *l)
            .unwrap_or("web"),
    })
    .to_string()
}

#[cfg(windows)]
mod tray;

enum UserEvent {
    /// tray icon: bring the launcher back (Windows)
    #[cfg(windows)]
    TrayShow,
    /// tray menu: really quit (Windows)
    #[cfg(windows)]
    TrayQuit,
    ChromeMsg(WindowId, String),
    TabMsg(u64, String),
    /// VPN dock webview IPC (payload routed like chrome commands); the
    /// window id keeps multi-window docks from steering the wrong window
    DockMsg(WindowId, String),
    TabMeta(u64, String, String),
    /// a tab started / finished loading (hwnd, loading) — drives the spinner
    /// in the tab and the shimmer bar under the strip
    TabLoad(u64, bool),
    /// launch a browser exe by name (from the launcher UI)
    Launch(String),
    /// a page requested a popup / new window -> new tab in the OWNING window
    /// (hwnd identifies it; 0 = unknown, fall back to the first browser)
    NewTab(u64, String),
    /// periodic VPN status push to the open VPN dock (from the poll thread)
    VpnTick,
    /// VPN state changed (connected / disconnected) — windows may need rebuild
    VpnChanged,
    /// a tab finished a download (hwnd, file name, ok)
    DownloadDone(u64, String, bool),
    /// jar creation finished on the background thread (name, color); the
    /// launcher UI reloads and celebrates the new jar
    CreateDone(String, usize),
    /// jar creation failed on the background thread (error text)
    CreateFailed(String),
    /// jar recolor finished on the background thread (name)
    RecolorDone(String),
    /// jar deletion finished on the background thread (name, result)
    DeleteDone(String, Result<(), String>),
    /// network search suggestions arrived (window, query, items)
    SuggestReady(WindowId, String, Vec<SugItem>),
    /// subscription fetch finished (window, url, body | error)
    SubImported(WindowId, String, Result<String, String>),
    /// the launcher's jar shelf changed on disk (sig) — reload without focus
    ShelfChanged(u64),
    /// a jar's card badges (logins / sites) changed — patch them in place
    BadgesChanged(Vec<(String, usize, usize)>),
    /// a site favicon arrived (window, host, data URI)
    FaviconReady(WindowId, String, String),
    /// the caption bar's Close button (the frameless window has no OS one)
    WinClose(WindowId),
}

/// One omnibox suggestion row. `k` = "hist" (this jar's history) or "net"
/// (the search engine's autocomplete).
#[derive(serde::Serialize, Clone, Debug)]
struct SugItem {
    t: String,
    /// url for history rows; "" for plain search completions
    u: String,
    k: &'static str,
}

thread_local! {
    static PROXY: std::cell::RefCell<Option<EventLoopProxy<UserEvent>>> =
        const { std::cell::RefCell::new(None) };
}

/// Set once the tray icon exists: closing the launcher then hides it.
static TRAY_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn current_proxy() -> EventLoopProxy<UserEvent> {
    PROXY.with(|p| p.borrow().clone().unwrap())
}

thread_local! {
    /// The ONE local proxy endpoint every webview is built with. Set once in
    /// main(), before the first webview exists, and NEVER changed: WebView2
    /// refuses a second environment for the same user-data folder with
    /// different browser arguments, so a tab created with `--proxy-server`
    /// while its siblings were created without it fails to build at all (the
    /// "VPN on → white page, new tabs never open" bug).
    static LOCAL_PROXY: std::cell::RefCell<Option<(String, String, bool)>> =
        const { std::cell::RefCell::new(None) };
}

/// `socks` selects the SOCKS5 front-end (Windows / Chromium) over the HTTP
/// front-end (Linux / WebKitGTK, which cancels every load when handed a
/// `socks5://` proxy URI).
fn set_local_proxy(ep: Option<(String, String, bool)>) {
    LOCAL_PROXY.with(|c| *c.borrow_mut() = ep);
}

/// The proxy configuration every webview must be built with (identical for
/// the launcher, the chrome strip, every tab and the VPN dock). `None` means
/// "no proxy of ours" — the webviews then use the OS network stack, which is
/// how the "System internet" network mode honours a system VPN / proxy / PAC.
fn proxy_config() -> Option<ProxyConfig> {
    LOCAL_PROXY.with(|c| {
        c.borrow().clone().map(|(host, port, socks)| {
            let endpoint = ProxyEndpoint { host, port };
            if socks {
                ProxyConfig::Socks5(endpoint)
            } else {
                ProxyConfig::Http(endpoint)
            }
        })
    })
}

thread_local! {
    /// the shared VPN service + its runtime, set once in main(), so IPC
    /// handlers buried in tab_msg can reach them without threading
    /// parameters through every call.
    static VPN_CTX: std::cell::RefCell<
        Option<(Arc<jbl::vpn::VpnService>, Arc<tokio::runtime::Runtime>)>,
    > = const { std::cell::RefCell::new(None) };
}

fn vpn_ctx() -> (Arc<jbl::vpn::VpnService>, Arc<tokio::runtime::Runtime>) {
    VPN_CTX.with(|c| c.borrow().clone()).expect("vpn ctx initialized")
}

fn init_proxy(p: &EventLoopProxy<UserEvent>) {
    PROXY.with(|c| *c.borrow_mut() = Some(p.clone()));
}

fn jstr(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// A fresh 128-bit privilege token for one internal document. It is embedded
/// in that page's HTML (`ui::with_priv_token`) and must accompany every
/// privileged IPC message from it — a web page never sees one.
fn new_priv_token() -> String {
    use rand::RngCore;
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn eval(wv: &WebView, js: &str) {
    let _ = wv.evaluate_script(js);
}

fn toast(wv: &WebView, msg: &str, ok: bool) {
    eval(
        wv,
        &format!(
            "if(window.JarBrowser)JarBrowser.toast({},{});",
            jstr(msg),
            if ok { "true" } else { "false" }
        ),
    );
}

fn window_icon(app: &jbl::App) -> Option<Icon> {
    // the launcher wears the README logo; every jar keeps its own jar colour
    if app.is_launcher {
        Icon::from_rgba(ui::launcher_icon_rgba(), 64, 64).ok()
    } else {
        Icon::from_rgba(ui::icon_rgba(app.color), 32, 32).ok()
    }
}

fn main() {
    // ---- WebKitGTK compatibility (fixes the Ubuntu SIGABRT crash) ----
    // The DMABUF renderer aborts on some Mesa/GTK combos; the EGL path and the
    // X11 backend are the stable ones. Only set what the user hasn't set.
    #[cfg(not(windows))]
    {
        for k in ["WEBKIT_DISABLE_DMABUF_RENDERER", "WEBKIT_DISABLE_COMPOSITING_MODE"] {
            if std::env::var_os(k).is_none() {
                std::env::set_var(k, "1");
            }
        }
        // wry's WebKitGTK backend is X11-only: every webview is an X11 child
        // window (`build_as_child` returns UnsupportedWindowHandle on Wayland),
        // so the app could not even create its chrome strip on a Wayland
        // session. Always run on X11 — under XWayland when the session is
        // Wayland — unless the user explicitly picked a backend.
        if std::env::var_os("GDK_BACKEND").is_none() {
            std::env::set_var("GDK_BACKEND", "x11");
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                eprintln!(
                    "[jarbrowser] Wayland session detected — running on X11 (XWayland), which the WebKitGTK webviews require"
                );
            }
        }
    }

    // log panics to a file next to the data so crash reports have a cause
    #[cfg(not(windows))]
    {
        // the same data root the app resolves (XDG_DATA_HOME / JARBROWSER_HOME
        // / ~/.local/share/jarbrowser) — the old code ignored XDG_DATA_HOME and
        // wrote a second crash.log somewhere the user never looked
        let log_dir = std::env::var_os("JARBROWSER_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| {
                std::env::var_os("XDG_DATA_HOME")
                    .map(std::path::PathBuf::from)
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.join("jarbrowser"))
            })
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share/jarbrowser")))
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
        let _ = std::fs::create_dir_all(&log_dir);
        let log_path = log_dir.join("crash.log");
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Ok(mut f) = std::fs::File::create(&log_path) {
                use std::io::Write;
                let _ = writeln!(f, "JarBrowser {} panic at {}", env!("CARGO_PKG_VERSION"), jbl::now());
                let _ = writeln!(f, "{}", info);
            }
            default_hook(info);
        }));
    }

    let app = jbl::App::init(std::env::current_exe().unwrap_or_else(|_| "JarBrowser.exe".into()));

    // One window per profile. Without this, a second copy shared the profile's
    // WebView2 user-data folder and failed with a baffling error (or opened a
    // window that could not build a tab); now it says so in one sentence.
    // Held for the whole process — dropping it would release the lock.
    let _instance_lock = match jbl::acquire_instance_lock(&app) {
        Ok(l) => l,
        Err(msg) => fatal(&msg),
    };

    // ---- VPN: one service per process, shared by all windows ----
    let vpn = Arc::new(jbl::vpn::VpnService::new());
    // VPN configs are shared installation-wide (root/vpn.json): the launcher
    // manages them; every jar's quick panel picks from the same list
    vpn.use_data_dir(app.root.clone());
    let vpn_rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("vpn runtime"),
    );

    #[cfg(windows)]
    if let Err(e) = loader::init(&app.root.join("bin")) {
        fatal(&format!(
            "JarBrowser could not start WebView2.\n\n{}\n\nIf the WebView2 Runtime is missing, install it from:\nhttps://developer.microsoft.com/microsoft-edge/webview2/",
            e
        ));
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    init_proxy(&proxy);

    // System tray: closing the LAUNCHER hides it instead of quitting (the
    // icon brings it back; the menu quits for real). `JARB_NO_TRAY=1` opts
    // out and keeps "close = quit".
    #[cfg(windows)]
    if app.is_launcher && std::env::var_os("JARB_NO_TRAY").is_none() {
        let rgba = ui::icon_rgba(0);
        let size = (rgba.len() / 4).isqrt() as u32;
        if tray::install(proxy.clone(), rgba, size) {
            TRAY_ACTIVE.store(true, std::sync::atomic::Ordering::SeqCst);
            app.log("tray icon installed (close hides the launcher)");
        } else {
            app.log("tray icon unavailable — closing the launcher quits");
        }
    }

    // poll thread: push VpnTick every second while a tunnel exists, and
    // fire VpnChanged when the PROXY availability flips (connected <-> not),
    // so every browser tab is rebuilt with — or without — the SOCKS5 route.
    // (Firing on every state string change rebuilt every page twice per
    // connect — once for "connecting", once for "connected" — and again on
    // a failed attempt, destroying scroll position, forms and video state.)
    {
        let proxy2 = proxy.clone();
        let vpn2 = vpn.clone();
        // shelf watching is LAUNCHER-ONLY: a browser jar never lists jars.
        // The scan runs on THIS thread (never the UI thread) and only fires
        // when the signature actually changes, so the launcher always shows
        // jars the moment they appear — no window-focus dance required.
        let watch_shelf = app.is_launcher;
        let app2 = app.clone();
        std::thread::Builder::new()
            .name("jarb-vpn-poll".into())
            .spawn(move || {
                let mut last_proxy_up = false;
                // the UI surfaces must re-render on EVERY state change, not just
                // on the proxy flip: a failed connect leaves the handle in
                // place with state "error", so `up` never changes and the
                // dock / launcher section sat on "Connecting…" forever with
                // the error text unreachable
                let mut last_state = String::new();
                let mut last_shelf: u64 = jbl::shelf_signature(&app2);
                let mut last_badges: Vec<(String, usize, usize)> = Vec::new();
                let mut shelf_ticker = 0u32;
                loop {
                    if let Some(h) = vpn2.current() {
                        let st = h.status();
                        let _ = proxy2.send_event(UserEvent::VpnTick);
                        let up = st.state == "connected" && h.socks_port() != 0;
                        if up != last_proxy_up {
                            last_proxy_up = up;
                            let _ = proxy2.send_event(UserEvent::VpnChanged);
                        }
                        let state_key = format!("{}|{}", st.state, st.key);
                        if state_key != last_state {
                            last_state = state_key;
                            let _ = proxy2.send_event(UserEvent::VpnChanged);
                        }
                    } else {
                        if last_proxy_up {
                            last_proxy_up = false;
                        }
                        if !last_state.is_empty() {
                            last_state.clear();
                            let _ = proxy2.send_event(UserEvent::VpnChanged);
                        }
                    }
                    // every ~2s: re-fingerprint the jar folder (a jar was
                    // sealed by this launcher, or copied in / deleted from
                    // outside it — both must show up without waiting for a
                    // focus event)
                    if watch_shelf && shelf_ticker.is_multiple_of(2) {
                        let sig = jbl::shelf_signature(&app2);
                        if sig != last_shelf {
                            last_shelf = sig;
                            let _ = proxy2.send_event(UserEvent::ShelfChanged(sig));
                        }
                        // badges change on every page load / saved password;
                        // they are patched into the DOM in place so the
                        // launcher never reloads (and never eats a click)
                        let badges = jbl::shelf_badges(&app2);
                        if badges != last_badges {
                            last_badges = badges.clone();
                            let _ = proxy2.send_event(UserEvent::BadgesChanged(badges));
                        }
                    }
                    shelf_ticker = shelf_ticker.wrapping_add(1);
                    std::thread::sleep(std::time::Duration::from_millis(1000));
                }
            })
            .expect("vpn poll thread");
    }
    VPN_CTX.with(|c| {
        *c.borrow_mut() = Some((vpn.clone(), vpn_rt.clone()));
    });

    // ---- the ONE local proxy every webview is pointed at ----
    // Bound BEFORE the first webview exists: its port is baked into every
    // WebView2 environment, and those must all be created with identical
    // options (see LOCAL_PROXY). While no tunnel is up it simply dials direct,
    // so browsing works exactly as before; connecting the VPN only flips the
    // route inside it — no page ever reloads and no tab can fail to build.
    //
    // The Network setting decides whether it exists at all:
    //   system  — no proxy of ours: the webviews use the OS network stack, so
    //             a system VPN / system proxy / PAC is honoured (needs a
    //             restart to switch to or from — the endpoint is baked in).
    //   direct  — the proxy dials out directly and the webviews ignore the OS
    //             proxy: no VPN of any kind, not even the system's.
    //   tunnel  — same proxy, but a config from the VPN panel routes this
    //             browser only.
    // JARB_NO_PROXY=1 forces the "system" behaviour for one run.
    let net_mode = app.settings().net_mode();
    let env_off = std::env::var_os("JARB_NO_PROXY").is_some();
    // Every mode now runs the same local proxy and differs only in the route
    // inside it, so switching modes is instant (no window is ever rebuilt).
    // `JARB_NO_PROXY=1` still opts out of the hop entirely.
    let want_proxy = !env_off;
    vpn.set_mode(net_mode);
    match if !want_proxy {
        Err("JARB_NO_PROXY is set — the webviews use the OS network stack".to_string())
    } else {
        // the binds MUST happen on the runtime that drives the accept loops
        vpn_rt.block_on(vpn.start_local_proxy(vpn_rt.handle()))
    } {
        Ok((socks_port, http_port)) => {
            // Windows/Chromium gets the SOCKS5 front-end (hostnames are
            // resolved by the proxy — no DNS leak).
            //
            // Linux/WebKitGTK gets NO webview proxy at all: WebKitGTK cancels
            // every page load as soon as ANY proxy is configured (verified
            // Windows/Chromium gets the SOCKS5 front-end (the proxy resolves
            // hostnames — no DNS leak); Linux/WebKitGTK gets the HTTP one.
            // Both were just proven to serve by Inbound::self_test, so pointing
            // a webview at them cannot hang the browser.
            let socks = cfg!(windows);
            let port = if socks { socks_port } else { http_port };
            set_local_proxy(Some(("127.0.0.1".to_string(), port.to_string(), socks)));
            app.log(&format!(
                "local proxy: socks5 127.0.0.1:{} · http 127.0.0.1:{} (webviews use {}) · network mode {}",
                socks_port,
                http_port,
                if socks { "socks5" } else { "http" },
                net_mode.as_str()
            ));
        }
        Err(e) => {
            // no proxy of ours: every webview is still created with identical
            // (empty) options, so the browser works — on the OS network stack
            eprintln!("[jarbrowser] {}", e);
            app.log(&format!("{} (network mode {})", e, net_mode.as_str()));
            set_local_proxy(None);
        }
    }

    let mut ctx = WebContext::new(Some(app.wv2.clone()));
    let mut wins: HashMap<WindowId, Win> = HashMap::new();

    // Windows can't rewrite the resources of a RUNNING exe (sharing
    // violation), so a launcher self-recolor records the wanted icon and we
    // stamp it here, before the window exists.
    #[cfg(windows)]
    if app.is_launcher {
        apply_pending_launcher_icon(&app);
    }

    // auto-connect the most recent saved config when enabled in settings —
    // and only in "Browser VPN" mode: in the other two modes a tunnel must not
    // come up behind the user's back.
    if app.settings().vpn_auto_connect && net_mode == jbl::NetMode::Tunnel {
        if let Some((_key, raw)) = vpn.configs().into_iter().last() {
            let raw = raw.clone();
            if let Err(e) = vpn.connect(&raw, vpn_rt.handle().clone()) {
                eprintln!("[jarbrowser] vpn auto-connect: {}", e);
            }
        }
    }

    if app.is_launcher {
        open_launcher(&event_loop, &mut ctx, &proxy, &app, &mut wins);
    } else {
        // `MyJar.exe https://example.com` opens that page in the first tab —
        // the launcher uses it for "open link in this jar", and it makes a jar
        // usable as a default browser from any app.
        let start = std::env::args()
            .skip(1)
            .find(|a| !a.starts_with('-'))
            .map(|a| match jbl::classify_input(&a) {
                jbl::Target::Url(u) => u,
                jbl::Target::Search(q) => jbl::search_url(&app.engine(), &q),
            });
        open_browser(&event_loop, &mut ctx, &proxy, &app, &mut wins, start);
    }

    event_loop.run(move |event, _el, control_flow| {
        *control_flow = ControlFlow::Wait;

        // deferred tab creation (needs &mut WebContext)
        let reqs: Vec<(WindowId, Option<String>)> = {
            let mut t = Vec::new();
            for (wid, w) in wins.iter_mut() {
                if let Some(u) = w.pending_tab.take() {
                    t.push((*wid, u));
                }
            }
            t
        };
        for (wid, u) in reqs {
            if let Some(w) = wins.get_mut(&wid) {
                w.new_tab(&mut ctx, &app, u);
            }
        }
        // deferred VPN dock toggles (same constraint: need &mut WebContext)
        let docks: Vec<(WindowId, bool)> = {
            let mut t = Vec::new();
            for (wid, w) in wins.iter_mut() {
                if let Some(open) = w.pending_dock.take() {
                    t.push((*wid, open));
                }
            }
            t
        };
        for (wid, open) in docks {
            if let Some(w) = wins.get_mut(&wid) {
                if w.is_launcher {
                    continue;
                }
                if open && w.vpn_dock.is_none() {
                    w.open_vpn_dock(&mut ctx, &app, &vpn);
                } else if !open {
                    w.close_vpn_dock();
                }
            }
        }

        match event {
            #[cfg(windows)]
            Event::UserEvent(UserEvent::TrayShow) => {
                for w in wins.values() {
                    if w.is_launcher {
                        w.window.set_visible(true);
                        w.window.set_focus();
                    }
                }
            }
            #[cfg(windows)]
            Event::UserEvent(UserEvent::TrayQuit) => {
                // a real quit (the menu's Quit item); the tray's own window
                // close path never reaches here, so nothing else has to know
                std::process::exit(103);
            }
            Event::UserEvent(UserEvent::ChromeMsg(wid, payload)) => {
                if let Some(w) = wins.get_mut(&wid) {
                    chrome_msg(&app, &proxy, &vpn, &vpn_rt, w, wid, &payload);
                }
            }
            Event::UserEvent(UserEvent::TabMeta(hwnd, title, url)) => {
                for (wid, w) in wins.iter_mut() {
                    if let Some(idx) = w.tab_index_by_hwnd(hwnd) {
                        let finished = !url.is_empty() && url != "about:blank";
                        if !title.is_empty() {
                            w.tabs[idx].title = title.clone();
                        }
                        if finished {
                            w.tabs[idx].url = url.clone();
                        }
                        w.sync_tabs();
                        if finished {
                            // autofill if we have this site's password
                            let host = jbl::host_of(&url);
                            if let Some(e) = app.vault_match_host(&host) {
                                if let Ok(plain) = decrypt_pw(&e.enc) {
                                    eval(
                                        &w.tabs[idx].wv,
                                        &format!(
                                            "if(window.JarBrowser)JarBrowser.autofill({},{});",
                                            jstr(&e.user), jstr(&plain)
                                        ),
                                    );
                                }
                            }
                            app.site_touch(&url);
                            // every finished navigation lands in this jar's
                            // history (Ctrl+H reads it back)
                            let title = w.tabs[idx].title.clone();
                            app.history_push(&url, &title);
                            // …and asks for the site's real favicon (the tab
                            // strip shows it instead of a letter tile)
                            let host = jbl::host_of(&url);
                            if !host.is_empty() && jbl::favicon::cached(&host).is_none() {
                                let (vpn2, rt2) = vpn_ctx();
                                let socks = vpn2.local_port();
                                let proxy2 = current_proxy();
                                let wid2 = *wid;
                                rt2.spawn(async move {
                                    if let Some(data) = jbl::favicon::fetch(&host, socks).await {
                                        let _ = proxy2.send_event(UserEvent::FaviconReady(
                                            wid2, host, data,
                                        ));
                                    }
                                });
                            }
                        }
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::TabLoad(hwnd, loading)) => {
                for w in wins.values_mut() {
                    if let Some(idx) = w.tab_index_by_hwnd(hwnd) {
                        if w.tabs[idx].loading != loading {
                            w.tabs[idx].loading = loading;
                            w.sync_tabs();
                        }
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::TabMsg(hwnd, payload)) => {
                let tab_url = wins
                    .values()
                    .find_map(|w| w.tab_url_by_hwnd(hwnd))
                    .unwrap_or_default();
                tab_msg(&mut wins, &app, hwnd, &payload, &tab_url);
            }
            Event::UserEvent(UserEvent::DockMsg(wid, payload)) => {
                // the dock's commands are chrome-level commands (connect,
                // disconnect, close...) — route through chrome_msg for the
                // window that OWNS this dock
                if let Some(w) = wins.get_mut(&wid) {
                    let (vpn, vpn_rt) = vpn_ctx();
                    let proxy = current_proxy();
                    chrome_msg(&app, &proxy, &vpn, &vpn_rt, w, wid, &payload);
                }
            }
            Event::UserEvent(UserEvent::CreateDone(name, color)) => {
                // jar sealed (or recolored) on the background thread: refresh
                // the shelf and celebrate. The pulse + toast + busy-clear
                // are EMBEDDED in the reloaded page (`fresh` param) — evals
                // fired right after load_html landed on the OLD document
                // (WebView2 replaces it asynchronously) and were lost, which
                // is exactly why a fresh jar could sit in the folder while
                // the launcher list never showed it.
                for w in wins.values_mut() {
                    if w.is_launcher {
                        reload_launcher(&app, w, Some(&name), None);
                        break;
                    }
                }
                let _ = color;
            }
            Event::UserEvent(UserEvent::CreateFailed(err)) => {
                for w in wins.values_mut() {
                    if w.is_launcher {
                        toast(&w.chrome, &err, false);
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::RecolorDone(name)) => {
                for w in wins.values_mut() {
                    if w.is_launcher {
                        let mut msg = format!("\u{201c}{}\u{201d} got a new jar color", name);
                        if name.eq_ignore_ascii_case(&app.name)
                            && app.settings().launcher_icon_color.is_some()
                        {
                            msg.push_str(" — the exe icon updates on the next launch");
                        }
                        // the note rides INSIDE the reloaded document: a toast
                        // evaluated after load_html lands on the old one
                        reload_launcher(&app, w, None, Some((&msg, true)));
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::DeleteDone(name, result)) => {
                for w in wins.values_mut() {
                    if w.is_launcher {
                        let (msg, ok) = match result {
                            Ok(()) => (format!("\u{201c}{}\u{201d} deleted, data folder too", name), true),
                            Err(e) => (e, false),
                        };
                        reload_launcher(&app, w, None, Some((&msg, ok)));
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::Launch(name)) => {
                // a double-click on the Launch button sends `launch` twice
                // (two clicks) — only the first one may open a window
                static LAST: std::sync::Mutex<(u128, String)> =
                    std::sync::Mutex::new((0, String::new()));
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                {
                    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
                    if last.1 == name && now.saturating_sub(last.0) < 700 {
                        return;
                    }
                }
                let exe = jbl::exe_file(&app.jars_dir, &name);
                if exe.exists() {
                    let spawned = Command::new(&exe).spawn();
                    // remember the launch only when it actually happened, so a
                    // failed attempt does not swallow the user's retry
                    if spawned.is_ok() {
                        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = (now, name.clone());
                    }
                    if let Err(e) = spawned {
                        for w in wins.values() {
                            if w.is_launcher {
                                toast(&w.chrome, &format!("Could not launch {}: {}", name, e), false);
                            }
                        }
                    }
                } else {
                    for w in wins.values() {
                        if w.is_launcher {
                            toast(&w.chrome, &format!("\"{}\" is missing.", name), false);
                        }
                    }
                }
            }
            Event::UserEvent(UserEvent::DownloadDone(hwnd, name, ok)) => {
                for w in wins.values() {
                    if w.tab_index_by_hwnd(hwnd).is_some() {
                        let msg = if ok {
                            format!("Downloaded: {}", name)
                        } else {
                            format!("Download failed: {}", name)
                        };
                        toast(&w.chrome, &msg, ok);
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::SuggestReady(wid, q, net)) => {
                // merge the engine's completions with this jar's history
                // matches; a reply for a query the user already abandoned is
                // dropped (suggest_q moved on)
                if let Some(w) = wins.get_mut(&wid) {
                    if w.suggest_q == q {
                        let app_hist = history_suggestions(&app, &q);
                        let mut items: Vec<SugItem> = Vec::new();
                        for it in app_hist.into_iter().chain(net) {
                            if items.iter().any(|x| x.t.eq_ignore_ascii_case(&it.t)) {
                                continue; // dedupe by text
                            }
                            items.push(it);
                            if items.len() >= 10 {
                                break;
                            }
                        }
                        let payload = serde_json::to_string(&serde_json::json!({
                            "q": q, "items": items, "sel": -1,
                        }))
                        .unwrap_or_default();
                        if let Some(t) = w.tabs.get(w.active) {
                            eval(&t.wv, &format!("if(window.JarBrowser)JarBrowser.suggest({});", payload));
                        }
                        eval(
                            &w.chrome,
                            &format!(
                                "if(window.JarChrome)JarChrome.setSuggest({},{});",
                                jstr(&q),
                                serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
                            ),
                        );
                    }
                }
            }
            Event::UserEvent(UserEvent::SubImported(wid, url, res)) => {
                if let Some(w) = wins.get_mut(&wid) {
                    // configs are installation-wide, so a jar tab that asked
                    // for an import gets it too (the old code silently dropped
                    // the result for every non-launcher window)
                    let (msg, ok) = match res {
                        Ok(body) => {
                            let (added, skipped) = vpn.import_subscription(&body);
                            // remember the sub URL for one-click re-import
                            let mut st = app.settings();
                            st.vpn_sub_url = url.clone();
                            app.settings_save(&st);
                            (
                                format!(
                                    "Subscription: {} config{} imported{}",
                                    added,
                                    if added == 1 { "" } else { "s" },
                                    if skipped > 0 { format!(", {} skipped (unsupported)", skipped) } else { String::new() }
                                ),
                                true,
                            )
                        }
                        Err(e) => (format!("Subscription failed: {}", e), false),
                    };
                    if w.is_launcher {
                        refresh_launcher_vpn(&app, &vpn, w);
                        toast(&w.chrome, &msg, ok);
                        eval(&w.chrome, &format!("if(window.SubDone)SubDone({},{});", jstr(&msg), ok));
                    } else {
                        refresh_dock(&app, &vpn, w);
                        toast(&w.chrome, &msg, ok);
                    }
                }
            }
            Event::UserEvent(UserEvent::BadgesChanged(badges)) => {
                for w in wins.values_mut() {
                    if w.is_launcher {
                        let js = format!(
                            r#"(function(items){{items.forEach(function(it){{var c=document.querySelector('.card[data-name="'+CSS.escape(it[0])+'"]');if(!c)return;var b=c.querySelectorAll('.badge b');if(b[0])b[0].textContent=it[1];if(b[1])b[1].textContent=it[2];}});}})({});"#,
                            serde_json::to_string(&badges).unwrap_or_else(|_| "[]".into())
                        );
                        eval(&w.chrome, &js);
                    }
                }
            }
            Event::UserEvent(UserEvent::ShelfChanged(sig)) => {
                // the jar shelf changed on disk (a jar was sealed, renamed,
                // recolored or deleted — possibly by another process). The
                // launcher reloads without needing a window focus event.
                for w in wins.values_mut() {
                    if w.is_launcher && sig != w.shelf_sig {
                        reload_launcher(&app, w, None, None);
                    }
                }
            }
            Event::UserEvent(UserEvent::FaviconReady(wid, host, data)) => {
                if let Some(w) = wins.get_mut(&wid) {
                    eval(
                        &w.chrome,
                        &format!("if(window.JarChrome)JarChrome.setFav({},{});", jstr(&host), jstr(&data)),
                    );
                }
            }
            Event::UserEvent(UserEvent::VpnTick) => {
                vpn_tick(&vpn, &mut wins);
            }
            Event::UserEvent(UserEvent::VpnChanged) => {
                // The route switched INSIDE the local proxy, so no webview has
                // to be rebuilt: every page keeps its scroll position, forms
                // and video state (and tab creation can never fail here).
                // Only the UI surfaces re-render in place.
                for w in wins.values_mut() {
                    if let Some(d) = &w.vpn_dock {
                        let _ = d.load_html(&jbl::vpn_page::vpn_page(&app, &vpn));
                    }
                }
                // and re-render the launcher's VPN section (status card flips)
                for w in wins.values_mut() {
                    if w.is_launcher {
                        refresh_launcher_vpn(&app, &vpn, w);
                    }
                }
            }
            Event::UserEvent(UserEvent::NewTab(hwnd, url)) => {
                // the popup belongs to the window that owns the source tab;
                // hwnd 0 (unknown) falls back to the first browser window
                let owner = wins
                    .iter()
                    .find(|(_, w)| !w.is_launcher && w.tab_index_by_hwnd(hwnd).is_some())
                    .or_else(|| wins.iter().find(|(_, w)| !w.is_launcher))
                    .map(|(k, _)| *k);
                if let Some(wid) = owner {
                    if let Some(w) = wins.get_mut(&wid) {
                        w.pending_tab = Some(Some(url));
                    }
                }
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), window_id, .. } => {
                if let Some(w) = wins.get_mut(&window_id) {
                    // an OS maximize (Win+Up, a snap) on a frameless Windows
                    // window would cover the taskbar: clamp it back
                    #[cfg(windows)]
                    if !w.maximized && w.window.is_maximized() {
                        if let Some((x, y, ww, hh)) = work_area(&w.window) {
                            // restore to where the window WAS, not to the
                            // maximized geometry the event arrived with (the
                            // old code stored that, so "restore" did nothing)
                            let size = w.window.inner_size();
                            let keep = w
                                .last_pos
                                .map(|(px, py)| (px, py, size.width, size.height))
                                .or_else(|| {
                                    w.window.outer_position().ok().map(|p| {
                                        (p.x, p.y, size.width, size.height)
                                    })
                                });
                            w.restore = keep;
                            w.window.set_outer_position(tao::dpi::PhysicalPosition::new(x, y));
                            w.window.set_inner_size(tao::dpi::PhysicalSize::new(ww as u32, hh as u32));
                            w.maximized = true;
                            w.os_max = true;
                        }
                    }
                    // …and the reverse: the WM restored a window we clamped
                    // (Win+Down, a tiling WM, dragging it off the top edge).
                    // Our own state has to follow, or the 6 px resize gutter
                    // stays gone and the caption keeps showing "restore".
                    if w.os_max && w.maximized && !w.window.is_maximized() {
                        w.maximized = false;
                        w.os_max = false;
                    }
                    if !w.maximized {
                        if let Ok(p) = w.window.outer_position() {
                            w.last_pos = Some((p.x, p.y));
                        }
                    }
                    w.relayout();
                    sync_win_state(w);
                }
            }
            Event::WindowEvent { event: WindowEvent::ScaleFactorChanged { scale_factor, .. }, window_id, .. } => {
                // mixed-DPI multi-monitor: the webview bounds are computed
                // from the scale captured at window creation — without this,
                // moving a window between monitors left the chrome the wrong
                // size (96 logical px at the OLD scale). Re-derive + relayout.
                if let Some(w) = wins.get_mut(&window_id) {
                    w.scale = scale_factor;
                    w.relayout();
                }
            }
            Event::UserEvent(UserEvent::WinClose(window_id)) => {
                if hide_launcher_to_tray(&wins, window_id) {
                    return; // the launcher lives on in the tray
                }
                wins.remove(&window_id);
                if wins.is_empty() {
                    std::process::exit(103);
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } => {
                if hide_launcher_to_tray(&wins, window_id) {
                    return; // the launcher lives on in the tray
                }
                wins.remove(&window_id);
                if wins.is_empty() {
                    // FULL exit: the user closed every window. WebView2 spawns
                    // child processes (msedgewebview2.exe) that outlive the
                    // event loop, keeping ghost copies in Task Manager eating
                    // RAM. std::process::exit runs no destructors — nothing
                    // graceful to save — and guarantees every thread stops.
                    // On Linux the WebKit network/extension processes die
                    // with us too (same process group), and the VPN tunnels
                    // are torn down by the OS. 103 = user-visible clean exit.
                    std::process::exit(103);
                }
            }
            Event::WindowEvent { event: WindowEvent::Focused(f), window_id, .. } if f => {
                // a focused launcher re-reads the folder — BUT only when the
                // shelf actually changed (diff on disk). Reloading on every
                // focus used to eat the first click after alt-tab: the
                // load_html wiped the DOM mid-click (classic WebView2
                // "must click twice" bug).
                if let Some(w) = wins.get_mut(&window_id) {
                    if w.is_launcher {
                        let sig = jbl::shelf_signature(&app);
                        if sig != w.shelf_sig {
                            w.shelf_sig = sig;
                            reload_launcher(&app, w, None, None);
                        }
                    } else if let Some(t) = w.tabs.get(w.active) {
                        let _ = t.wv.focus();
                    }
                }
            }
            _ => {}
        }
    });
}

// ---------------------------------------------------------------- windows

fn open_launcher(
    el: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    app: &jbl::App,
    wins: &mut HashMap<WindowId, Win>,
) {
    let window = WindowBuilder::new()
        .with_title("JarBrowser")
        .with_inner_size(LogicalSize::new(1080.0, 720.0))
        .with_min_inner_size(LogicalSize::new(560.0, 420.0))
        .with_window_icon(window_icon(app))
        .with_decorations(false)
        .with_background_color((
            FRAME_RGB.0,
            FRAME_RGB.1,
            FRAME_RGB.2,
            255,
        ))
        .build(el)
        .unwrap_or_else(|e| {
            // a release Windows build has no console: eprintln! here meant a
            // silent death with no dialog and no log
            let msg = format!("JarBrowser could not create the launcher window: {}", e);
            eprintln!("[jarbrowser] {}", msg);
            app.log(&msg);
            fatal(&msg)
        });

    let wid = window.id();
    let scale = window.scale_factor();
    let p = proxy.clone();
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
    }
    let b = WebViewBuilder::new_with_web_context(ctx)
        .with_bounds(Rect {
            position: LogicalPosition::new(GUTTER, GUTTER).into(),
            size: LogicalSize::new(1080.0 - 2.0 * GUTTER, 720.0 - 2.0 * GUTTER).into(),
        })
        .with_html(ui::launcher_page(app))
        .with_initialization_script(ui::user_js())
        .with_ipc_handler(move |req: Request<String>| {
            let _ = p.send_event(UserEvent::ChromeMsg(wid, req.body().to_string()));
        })
        // launcher only shows its own page; block remote navigations
        .with_navigation_handler(|uri| !uri.starts_with("http"))
        .with_clipboard(true);
    // identical proxy options to every other webview: a webview built with a
    // different `--proxy-server` cannot share the user-data folder
    let b = match proxy_config() {
        Some(pc) => b.with_proxy_config(pc),
        None => b,
    };
    let view = b
        .build_as_child(&window)
        .unwrap_or_else(|e| webview_fatal("launcher", &e));

    wins.insert(
        wid,
        Win {
            window,
            chrome: view,
            tabs: Vec::new(),
            active: 0,
            last_size: (1080.0, 720.0),
            scale,
            is_launcher: true,
            pending_tab: None,
            vpn_dock: None,
            pending_dock: None,
            // NOT 0: a zero signature made the first window focus always
            // "change" and reload the page mid-click
            shelf_sig: jbl::shelf_signature(app),
            suggest_q: String::new(),
            tabs_sent: String::new(),
            maximized: false,
            os_max: false,
            restore: None,
            last_pos: None,
            app: app.clone(),
        },
    );
}

fn open_browser(
    el: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    app: &jbl::App,
    wins: &mut HashMap<WindowId, Win>,
    start_url: Option<String>,
) {
    let window = WindowBuilder::new()
        .with_title(format!("{} — JarBrowser", app.name))
        .with_inner_size(LogicalSize::new(1220.0, 820.0))
        .with_min_inner_size(LogicalSize::new(560.0, 420.0))
        .with_window_icon(window_icon(app))
        .with_decorations(false)
        .with_background_color((
            FRAME_RGB.0,
            FRAME_RGB.1,
            FRAME_RGB.2,
            255,
        ))
        .build(el)
        .unwrap_or_else(|e| {
            let msg = format!("JarBrowser could not create the browser window: {}", e);
            eprintln!("[jarbrowser] {}", msg);
            app.log(&msg);
            fatal(&msg)
        });

    let wid = window.id();
    let scale = window.scale_factor();
    let p = proxy.clone();

    // tao's undecorated shadow limits the parent-window hit test to the TOP
    // edge; without it every edge and corner resizes (through our gutters).
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
    }

    let b = WebViewBuilder::new_with_web_context(ctx)
        .with_bounds(Rect {
            position: LogicalPosition::new(GUTTER, GUTTER).into(),
            size: LogicalSize::new(1220.0 - 2.0 * GUTTER, CHROME_H - GUTTER).into(),
        })
        .with_html(ui::chrome_page(app))
        .with_initialization_script(ui::user_js())
        .with_ipc_handler(move |req: Request<String>| {
            let _ = p.send_event(UserEvent::ChromeMsg(wid, req.body().to_string()));
        })
        // chrome never navigates to the web; internal load_html must pass
        .with_navigation_handler(|uri| !uri.starts_with("http"));
    // identical proxy options to every tab webview (see LOCAL_PROXY)
    let b = match proxy_config() {
        Some(pc) => b.with_proxy_config(pc),
        None => b,
    };
    let chrome = b
        .build_as_child(&window)
        .unwrap_or_else(|e| webview_fatal("browser chrome", &e));

    let mut w = Win {
        window,
        chrome,
        tabs: Vec::new(),
        active: 0,
        last_size: (1220.0, 820.0),
        scale,
        is_launcher: false,
        pending_tab: None,
        vpn_dock: None,
        pending_dock: None,
        shelf_sig: jbl::shelf_signature(app),
        suggest_q: String::new(),
        tabs_sent: String::new(),
        maximized: false,
        os_max: false,
        restore: None,
        last_pos: None,
        app: app.clone(),
    };
    w.new_tab(ctx, app, start_url);
    wins.insert(wid, w);
}

// ---------------------------------------------------------------- IPC: chrome/launcher

fn chrome_msg(
    app: &jbl::App,
    proxy: &EventLoopProxy<UserEvent>,
    vpn: &Arc<jbl::vpn::VpnService>,
    vpn_rt: &Arc<tokio::runtime::Runtime>,
    w: &mut Win,
    wid: WindowId,
    payload: &str,
) {
    let v: serde_json::Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
    let str_of = |k: &str| v.get(k).and_then(|c| c.as_str()).unwrap_or("");

    match cmd {
        // ---- launcher actions ----
        // Create runs on a BACKGROUND thread: copying a ~3 MB exe and
        // (on Windows) rewriting its icon resources can take seconds, and
        // a frozen UI made users click again — creating three jars at once.
        // Dedup: while one creation is in flight, further requests bounce.
        "create" => {
            if CREATING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                // already sealing one — ignore (JS also blocks, this is the
                // hard guarantee for reload-lost clicks)
                return;
            }
            // PROXY is thread_local and ONLY set on the event-loop thread:
            // calling current_proxy() from the spawned thread would unwrap
            // None and panic (panic=abort in release — the whole app died
            // right after sealing the jar, which also skipped the marker
            // re-append, hiding the jar forever). Clone it IN instead.
            let proxy_bg = proxy.clone();
            let app2 = app.clone();
            std::thread::spawn(move || {
                // CREATING must be cleared on EVERY exit path: a panic inside
                // create_instance / the icon swap left it true forever, so
                // "New jar" was dead until the app restarted.
                struct CreatingGuard;
                impl Drop for CreatingGuard {
                    fn drop(&mut self) {
                        CREATING.store(false, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                let _guard = CreatingGuard;
                let result = jbl::create_instance(&app2, None, None).and_then(|inst| {
                    // stamp the new exe with its jar-color icon — but the icon
                    // is cosmetic and the marker is not: if the resource
                    // rewrite left the exe unmarked or unreadable, rebuild it
                    // from the known-good launcher exe. A jar that is missing
                    // from the launcher (and refuses to start) is exactly the
                    // bug this guards against.
                    if let Err(e) = icon_swapper(&inst.exe_path, inst.color) {
                        app2.log(&format!("icon swap failed for {}: {}", inst.name, e));
                    }
                    if let Err(e) = jbl::ensure_marker(&inst.exe_path) {
                        app2.log(&format!("resealing {}: {}", inst.name, e));
                        jbl::reseal_instance(&app2, &inst.name)?;
                    }
                    Ok(inst)
                });
                let _ = proxy_bg.send_event(match result {
                    Ok(inst) => UserEvent::CreateDone(inst.name, inst.color),
                    Err(e) => UserEvent::CreateFailed(e),
                });
            });
        }
        "launch" => {
            let name = str_of("name");
            let _ = proxy.send_event(UserEvent::Launch(name.to_string()));
        }
        "delete" => {
            // deleting the exe + wiping the profile's WebView2 cache can take
            // seconds — same freeze class as create/setcolor, so it runs on a
            // background thread and reports back via DeleteDone
            let name = str_of("name").to_string();
            let proxy_bg = proxy.clone();
            let app2 = app.clone();
            std::thread::spawn(move || {
                let result = jbl::delete_instance(&app2, &name);
                let _ = proxy_bg.send_event(UserEvent::DeleteDone(name, result));
            });
        }
        "opendata" => {
            let name = str_of("name");
            let dir = if name.is_empty() || name.eq_ignore_ascii_case(&app.name) {
                app.profile.clone()
            } else {
                app.root.join("profiles").join(name)
            };
            let _ = std::fs::create_dir_all(&dir);
            open_folder(&dir);
        }
        "refresh" => reload_launcher(app, w, None, None),

        // ---- launcher sections (Jars / VPN / Settings nav) ----
        "secload" => {
            let page = str_of("page");
            let html = match page {
                "vpn" => jbl::launcher_vpn::launcher_vpn_page(app, vpn),
                "settings" => jbl::launcher_settings::launcher_settings_page(app),
                _ => String::new(),
            };
            if !html.is_empty() {
                // sections render INSIDE the launcher webview: replace the
                // host div's content, not the whole document (keeps the nav).
                // The payload is scoped CSS + script-free markup + the
                // scripts to re-create — see ui::split_page for why.
                eval(&w.chrome, &ui::inject_section_js(page, &ui::section_payload(&html, &format!("#sec-{}", page))));
            }
        }
        "vpnauto" => {
            let on = v.get("on").and_then(|c| c.as_bool()).unwrap_or(false);
            let mut s = app.settings();
            s.vpn_auto_connect = on;
            app.settings_save(&s);
        }
        "netmode" => {
            let want = str_of("v");
            let Some(mode) = jbl::NetMode::parse(want) else {
                toast(&w.chrome, "Unknown network mode", false);
                return;
            };
            let prev = app.settings().net_mode();
            if prev == mode {
                return;
            }
            app.set_net_mode(mode);
            app.log(&format!("network mode {} -> {}", prev.as_str(), mode.as_str()));
            // every mode runs the same proxy and differs only in the route, so
            // this applies to the NEXT connection — instantly, no rebuild
            vpn.set_mode(mode);
            if mode == jbl::NetMode::Direct {
                // "No VPN" means no VPN: drop a tunnel that is still up
                vpn.disconnect();
                let _ = proxy.send_event(UserEvent::VpnChanged);
            }
            toast(
                &w.chrome,
                match mode {
                    jbl::NetMode::System => "Network: system internet \u{2014} following your computer's VPN/proxy",
                    jbl::NetMode::Direct => "Network: no VPN \u{2014} direct connection",
                    jbl::NetMode::Tunnel => "Network: browser VPN",
                },
                true,
            );
        }
        "setengine" => {
            let engine = str_of("engine");
            if jbl::ENGINES.iter().any(|(id, _, _)| *id == engine) {
                app.set_engine(engine);
                let js = "document.querySelectorAll('[data-cmd=setengine]').forEach(function(b){                          b.classList.toggle('on', b.getAttribute('data-engine')==='.E.');});"
                    .replace(".E.", engine);
                eval(&w.chrome, &js);
                toast(&w.chrome, &format!("Default engine: {}", engine), true);
            }
        }
        "savedownloads" => {
            let dir = str_of("dir");
            let mut s = app.settings();
            s.downloads_dir = dir.trim().to_string();
            app.settings_save(&s);
            // show the effective dir immediately
            let eff = app.downloads_dir();
            let js = format!(
                "(function(){{var e=document.getElementById('ddir');if(e)e.textContent={};}})();",
                serde_json::to_string(&eff.to_string_lossy().as_ref()).unwrap_or_default()
            );
            eval(&w.chrome, &js);
            toast(&w.chrome, "Downloads folder saved", true);
        }
        "openbrowsers" => open_folder(&app.jars_dir),
        "opendownloads" => open_folder(&app.downloads_dir()),
        "copybrowsers" => {
            let p = app.jars_dir.to_string_lossy().to_string();
            // JarBrowser.copyText has an execCommand fallback and toasts
            // HONESTLY: the old inline navigator.clipboard call silently
            // failed in a load_html document and still toasted "Path copied"
            eval(&w.chrome, &format!("if(window.JarBrowser)JarBrowser.copyText({});", jstr(&p)));
        }
        "rename" => {
            let old = str_of("name");
            let new = str_of("newname");
            // the outcome rides INSIDE the reloaded document (a toast fired
            // after load_html dies with the old one — every rename
            // confirmation and every rejected-name error used to vanish)
            let (msg, ok) = match jbl::rename_instance(app, old, new, &icon_swapper) {
                Ok(renamed) => (format!("Renamed to \u{201c}{}\u{201d}", renamed), true),
                Err(e) => (format!("{} — use letters, digits, - and _", e), false),
            };
            // reload regardless: a rejected name must visibly revert
            reload_launcher(app, w, None, Some((&msg, ok)));
        }
        "editjar" => {
            // rename + recolor in one shot. The panel used to send `rename`
            // then `setcolor` with the NEW name optimistically, so a rejected
            // rename (name taken, exe locked) made the recolor fail too and
            // the user lost their color change with a confusing toast.
            let old_name = str_of("name").to_string();
            let want = str_of("newname").to_string();
            let color = v.get("color").and_then(|c| c.as_u64()).map(|c| c as usize);
            let renamed = if want.trim().is_empty() || want == old_name {
                Ok(old_name.clone())
            } else {
                match jbl::rename_instance(app, &old_name, &want, &icon_swapper) {
                    Ok(n) => Ok(n),
                    Err(e) => {
                        let msg = format!("{} — use letters, digits, - and _", e);
                        reload_launcher(app, w, None, Some((&msg, false)));
                        Err(e)
                    }
                }
            };
            let Ok(final_name) = renamed else { return };
            match color {
                Some(c) => {
                    let proxy_bg = proxy.clone();
                    let app2 = app.clone();
                    std::thread::spawn(move || {
                        let _ = proxy_bg.send_event(match jbl::set_instance_color(
                            &app2,
                            &final_name,
                            c,
                            &icon_swapper,
                        ) {
                            Ok(()) => UserEvent::RecolorDone(final_name),
                            Err(e) => UserEvent::CreateFailed(e),
                        });
                    });
                }
                None => {
                    let note = if want != old_name {
                        Some((format!("Renamed to \u{201c}{}\u{201d}", final_name), true))
                    } else {
                        None
                    };
                    reload_launcher(app, w, None, note.as_ref().map(|(m, ok)| (m.as_str(), *ok)));
                }
            }
        }
        "setcolor" => {
            // icon re-stamping is disk-heavy: run off the UI thread (same
            // freeze class the create flow had) and report back via events
            let name = str_of("name").to_string();
            let color = v.get("color").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            let proxy_bg = proxy.clone();
            let app2 = app.clone();
            std::thread::spawn(move || {
                let _ = proxy_bg.send_event(match jbl::set_instance_color(
                    &app2,
                    &name,
                    color,
                    &icon_swapper,
                ) {
                    Ok(()) => UserEvent::RecolorDone(name),
                    Err(e) => UserEvent::CreateFailed(e),
                });
            });
        }

        // ---- VPN ----
        "vpnopen" => {
            if w.is_launcher {
                // nothing in the launcher sends this any more (the VPN nav
                // opens the section) — focus the section instead of the old
                // OpenVpn path, which spawned a browser window using the
                // LAUNCHER's own App (shared profile, isLauncher:true)
                eval(&w.chrome, "document.getElementById('secnav')                 .querySelector('[data-sec=vpn]').click();");
            } else {
                // a browser page (newtab quick button, dock command): open
                // THIS window's dock — never toggle it closed from a page
                if w.vpn_dock.is_none() {
                    w.pending_dock = Some(true);
                }
            }
        }
        "vpn" => {
            if w.is_launcher {
                // focus the launcher's VPN section
                eval(&w.chrome, "document.getElementById('secnav')                 .querySelector('[data-sec=vpn]').click();");
            } else {
                // toggle the browser's VPN dock (extension-style); the dock
                // needs the shared WebContext -> defer to the event loop
                let open = w.vpn_dock.is_some();
                w.pending_dock = Some(!open);
            }
        }
        "vpntoggle" => {
            // the toolbar bolt / Ctrl+P: toggle the dock in this window
            if !w.is_launcher {
                let open = w.vpn_dock.is_some();
                w.pending_dock = Some(!open);
            }
        }
        "vpnclose" => {
            // the dock's own Close button
            if !w.is_launcher {
                w.close_vpn_dock();
            }
        }
        "vpnconnect" => {
            let raw = str_of("raw");
            if raw.trim().is_empty() {
                toast(&w.chrome, "Paste a config first", false);
                return;
            }
            if app.settings().net_mode() != jbl::NetMode::Tunnel {
                toast(
                    &w.chrome,
                    "Network is not set to \u{201c}Browser VPN\u{201d} \u{2014} change it in Settings.",
                    false,
                );
                return;
            }
            match vpn.connect(raw, vpn_rt.handle().clone()) {
                Ok(()) => {
                    if w.is_launcher {
                        refresh_launcher_vpn(app, vpn, w);
                    } else {
                        refresh_dock(app, vpn, w);
                    }
                }
                Err(e) => toast(&w.chrome, &e, false),
            }
        }
        "vpndisconnect" => {
            vpn.disconnect();
            let _ = proxy.send_event(UserEvent::VpnChanged);
            if w.is_launcher {
                refresh_launcher_vpn(app, vpn, w);
            } else {
                refresh_dock(app, vpn, w);
            }
        }
        "vpndelete" => {
            // exact fingerprint — a name-only delete removed every server
            // sharing that name (and never matched names containing ':')
            let key = str_of("key");
            if key.is_empty() {
                return;
            }
            vpn.delete_config(key);
            if w.is_launcher {
                refresh_launcher_vpn(app, vpn, w);
            } else {
                // the dock never deletes; keep it stable
                refresh_dock(app, vpn, w);
            }
        }
        "vpnconnectsaved" => {
            let raw = vpn.find_config(str_of("key")).unwrap_or_default();
            if raw.is_empty() {
                toast(&w.chrome, "Config not found", false);
                return;
            }
            if app.settings().net_mode() != jbl::NetMode::Tunnel {
                toast(
                    &w.chrome,
                    "Network is not set to \u{201c}Browser VPN\u{201d} \u{2014} change it in Settings.",
                    false,
                );
                return;
            }
            match vpn.connect(&raw, vpn_rt.handle().clone()) {
                Ok(()) => {
                    if w.is_launcher {
                        refresh_launcher_vpn(app, vpn, w);
                    } else {
                        refresh_dock(app, vpn, w);
                    }
                }
                Err(e) => toast(&w.chrome, &e, false),
            }
        }

        // ---- VPN subscription import ----
        "vpnsub" => {
            let url = str_of("url").trim().to_string();
            if url.is_empty() {
                toast(&w.chrome, "Paste a subscription URL first", false);
                return;
            }
            // the fetch runs on the VPN runtime (background); replies via
            // SubImported so the UI never blocks on the network. It always goes
            // through the local proxy: that is "through the tunnel" while a
            // VPN is up and a plain direct dial otherwise — the same route the
            // browser itself takes, so a region-blocked panel imports.
            let socks = vpn.local_port();
            let proxy_bg = proxy.clone();
            let url2 = url.clone();
            vpn_rt.spawn(async move {
                let res = match socks {
                    Some(p) => jbl::vpn::httpget::http_get_via_socks(&url2, p).await,
                    None => jbl::vpn::httpget::http_get(&url2).await,
                };
                let _ = proxy_bg.send_event(UserEvent::SubImported(wid, url2, res));
            });
        }

        // ---- omnibox suggestions ----
        "suggest" => {
            let q = str_of("q").to_string();
            w.suggest_q = q.clone();
            if q.trim().len() < 2 {
                eval(&w.chrome, "if(window.JarChrome)JarChrome.setSuggest('',[]);");
                if let Some(t) = w.tabs.get(w.active) {
                    eval(&t.wv, "if(window.JarBrowser)JarBrowser.suggest(null);");
                }
                return;
            }
            // instant local half: matches from this jar's history
            let items = history_suggestions(app, &q);
            let payload = serde_json::to_string(&serde_json::json!({
                "q": q, "items": items, "sel": -1,
            }))
            .unwrap_or_default();
            if let Some(t) = w.tabs.get(w.active) {
                eval(&t.wv, &format!("if(window.JarBrowser)JarBrowser.suggest({});", payload));
            }
            // mirror it into the chrome strip too: the strip owns the arrow
            // keys, and it only knew about suggestions once the NETWORK half
            // came back (so arrow-key navigation was dead offline, and dead
            // for the first few hundred ms of every keystroke)
            eval(
                &w.chrome,
                &format!(
                    "if(window.JarChrome)JarChrome.setSuggest({},{});",
                    jstr(&q),
                    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
                ),
            );
            // network half: the engine's autocomplete, through the tunnel
            // when one is up (it is often the only way to reach it)
            let engine = app.engine();
            let q2 = q.clone();
            let socks = vpn.local_port();
            let proxy_bg = proxy.clone();
            vpn_rt.spawn(async move {
                let url = match engine_suggest_url(&engine, &q2) {
                    Some(u) => u,
                    None => return,
                };
                let body = match socks {
                    Some(p) => jbl::vpn::httpget::http_get_via_socks(&url, p).await,
                    None => jbl::vpn::httpget::http_get(&url).await,
                };
                if let Ok(body) = body {
                    let net = parse_suggest_json(&body);
                    let _ = proxy_bg.send_event(UserEvent::SuggestReady(wid, q2, net));
                }
            });
        }
        "sugsel" => {
            // keyboard selection moved — repaint the overlay highlight
            let sel = v.get("sel").and_then(|c| c.as_i64()).unwrap_or(-1) as i64;
            if let Some(t) = w.tabs.get(w.active) {
                eval(&t.wv, &format!("if(window.JarBrowser)JarBrowser.suggestSel({});", sel));
            }
        }
        "sugclose" => {
            // clear the pending query too: a network reply that lands after
            // Escape/blur used to re-open the dropdown over the page
            w.suggest_q.clear();
            if let Some(t) = w.tabs.get(w.active) {
                eval(&t.wv, "if(window.JarBrowser)JarBrowser.suggest(null);");
            }
        }

        // ---- history ----
        "history" => {
            w.render_internal(app, ui::history_page(app), "History");
        }
        "clearhistory" => {
            app.history_clear();
            w.render_internal(app, ui::history_page(app), "History");
            toast(&w.chrome, "Browsing history cleared for this jar", true);
            app.log("cleared history");
        }

        // ---- theme (light / dark / sync with the OS) ----
        // The switch lives in Settings: the page sends the value it wants,
        // and a missing value still toggles.
        "theme" => {
            let want = str_of("v");
            let next = match want {
                "dark" => "dark",
                "light" => "light",
                "sync" => "sync",
                _ => {
                    if app.theme() == "dark" {
                        "light"
                    } else {
                        "dark"
                    }
                }
            };
            if app.theme_pref() == next {
                return;
            }
            app.set_theme(next);
            // re-render the active INTERNAL page themed; web pages keep
            // their own colors (we never touch the web's styling)
            if let Some(t) = w.tabs.get(w.active) {
                if t.url.is_empty() {
                    let page = match t.title.as_str() {
                        "Passwords" => ui::vault_page(app),
                        "Settings" => ui::settings_page(app),
                        "Site Data" => ui::sitedata_page(app, &collect_cookies(w)),
                        "History" => ui::history_page(app),
                        "Favorites" => ui::favorites_page(app),
                        _ => ui::newtab_page(app),
                    };
                    w.render_internal(app, page, &t.title.clone());
                } else {
                    // a web page: still refresh identity so overlays (the
                    // suggestion dropdown) restyle immediately
                    eval(&t.wv, &format!("if(window.JarBrowser)JarBrowser.setIdentity({});", app_identity(app)));
                }
            }
            let msg = match next {
                "sync" => format!(
                    "Theme: following your system ({})",
                    if app.theme() == "dark" { "dark" } else { "light" }
                ),
                other => format!("Theme: {}", other),
            };
            toast(&w.chrome, &msg, true);
        }

        // ---- favorites ----
        "favtoggle" => {
            let Some(t) = w.tabs.get(w.active) else { return };
            if t.url.trim().is_empty() {
                toast(&w.chrome, "Only a web page can be starred", false);
                return;
            }
            let (url, title) = (t.url.clone(), t.title.clone());
            let on = app.favorite_toggle(&url, &title);
            w.sync_tabs();
            toast(
                &w.chrome,
                &if on {
                    format!("Added \u{201c}{}\u{201d} to favorites", if title.is_empty() { url.clone() } else { title })
                } else {
                    "Removed from favorites".to_string()
                },
                true,
            );
        }
        "favremove" => {
            let url = str_of("v");
            if app.favorite_remove(url) {
                w.render_internal(app, ui::favorites_page(app), "Favorites");
                toast(&w.chrome, "Removed from favorites", true);
            }
        }
        "favorites" => {
            w.render_internal(app, ui::favorites_page(app), "Favorites");
        }

        // ---- navigation ----
        "navigate" => {
            let raw = str_of("v");
            if raw.trim().is_empty() {
                return;
            }
            // any in-flight suggestion reply is stale now
            w.suggest_q.clear();
            let url = match jbl::classify_input(raw) {
                jbl::Target::Url(u) => u,
                jbl::Target::Search(q) => jbl::search_url(&app.engine(), &q),
            };
            if let Some(tab) = w.tabs.get_mut(w.active) {
                let _ = tab.wv.load_url(&url);
                tab.url = url;
                // a web navigation: no privilege token, no pending save
                // bubble, and the spinner starts right away (the page-load
                // handler would only fire once the first byte is in)
                tab.priv_tok.clear();
                tab.pending_pwd = None;
                tab.loading = true;
            }
            w.sync_tabs();
        }
        "back" => {
            if let Some(t) = w.tabs.get(w.active) {
                let _ = t.wv.go_back();
            }
        }
        "forward" => {
            if let Some(t) = w.tabs.get(w.active) {
                let _ = t.wv.go_forward();
            }
        }
        "reload" => {
            if let Some(t) = w.tabs.get(w.active) {
                let _ = t.wv.reload();
            }
        }
        "home" => {
            w.render_internal(app, ui::newtab_page(app), "New Tab");
        }
        "copytext" => {
            // the launcher's own "Copy link" buttons (VPN config rows)
            let text = str_of("text");
            if !text.is_empty() {
                eval(&w.chrome, &format!("if(window.JarBrowser)JarBrowser.copyText({});", jstr(text)));
            }
        }
        "hotkey" => {
            // forwarded from the VPN dock (it takes focus on open and has
            // USER_JS): without this arm its keydown forwarder swallowed every
            // shortcut while the dock was focused
            if w.is_launcher {
                return;
            }
            if !jbl::hotkey_token_ok(
                str_of("sid"),
                v.get("n").and_then(|c| c.as_u64()).unwrap_or(0),
                str_of("t"),
            ) {
                app.log("blocked a forged hotkey from the dock");
                return;
            }
            let key = str_of("k");
            let dir = v.get("dir").and_then(|c| c.as_i64()).unwrap_or(1);
            match key {
                "t" => w.pending_tab = Some(None),
                "w" => w.close_tab(w.active),
                "j" => w.render_internal(app, ui::vault_page(app), "Passwords"),
                "h" => w.render_internal(app, ui::history_page(app), "History"),
                "p" => w.pending_dock = Some(w.vpn_dock.is_none()),
                "d" => {
                    // Ctrl+D: star / unstar the page in the active tab
                    if let Some(t) = w.tabs.get(w.active) {
                        if t.url.trim().is_empty() {
                            toast(&w.chrome, "Only a web page can be starred", false);
                        } else {
                            let (url, title) = (t.url.clone(), t.title.clone());
                            let on = app.favorite_toggle(&url, &title);
                            w.sync_tabs();
                            toast(&w.chrome, if on { "Added to favorites" } else { "Removed from favorites" }, true);
                        }
                    }
                }
                "r" => {
                    if let Some(t) = w.tabs.get(w.active) {
                        let _ = t.wv.reload();
                    }
                }
                "l" => eval(&w.chrome, "if(window.JarChrome)JarChrome.focusOmni();"),
                "tab" => {
                    let n = w.tabs.len() as i64;
                    if n > 1 {
                        let cur = w.active as i64;
                        let d = if dir < 0 { -1 } else { 1 };
                        w.active = (((cur + d) % n + n) % n) as usize;
                        w.show_active();
                    }
                }
                "back" => {
                    if let Some(t) = w.tabs.get(w.active) {
                        let _ = t.wv.go_back();
                    }
                }
                "fwd" => {
                    if let Some(t) = w.tabs.get(w.active) {
                        let _ = t.wv.go_forward();
                    }
                }
                _ => {}
            }
        }
        "focusomni" => {
            // Ctrl+L forwarded from the active tab: the chrome strip owns the
            // omnibox, so ask it to take focus and select the URL
            eval(&w.chrome, "if(window.JarChrome)JarChrome.focusOmni();");
        }

        // ---- window caption (frameless: our own min / max / close) ----
        "windrag" => {
            // dragging the caption area; a maximized window restores first,
            // exactly like a real title bar
            if w.maximized {
                restore_window(w);
            }
            let _ = w.window.drag_window();
        }
        "winmin" => w.window.set_minimized(true),
        "winmax" => {
            if w.maximized {
                restore_window(w);
            } else {
                maximize_window(w);
            }
            sync_win_state(w);
        }
        "winclose" => {
            let _ = proxy.send_event(UserEvent::WinClose(wid));
        }

        // ---- tabs ----
        "newtab" => {
            let url = str_of("url");
            let url = if url.is_empty() { None } else { Some(url.to_string()) };
            w.pending_tab = Some(url);
        }
        "switchtab" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if idx < w.tabs.len() {
                w.active = idx;
                w.show_active();
            }
        }
        "closetab" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            w.close_tab(idx);
        }
        "duptab" => {
            // duplicate the active tab: re-open its URL in a new tab
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            let url = w.tabs.get(idx).map(|t| t.url.clone()).unwrap_or_default();
            if !url.is_empty() {
                w.pending_tab = Some(Some(url));
            }
        }
        "nexttab" => {
            // cycle: Ctrl+Tab / Ctrl+Shift+Tab (dir 1 / -1)
            let dir = if v.get("dir").and_then(|c| c.as_i64()).unwrap_or(1) < 0 { -1i64 } else { 1i64 };
            let n = w.tabs.len() as i64;
            if n > 1 {
                let cur = w.active as i64;
                let nxt = ((cur + dir) % n + n) % n;
                w.active = nxt as usize;
                w.show_active();
            }
        }

        // ---- internal pages ----
        "vault" => {
            w.render_internal(app, ui::vault_page(app), "Passwords");
        }
        "settings" => {
            w.render_internal(app, ui::settings_page(app), "Settings");
        }
        "sitedata" => {
            let cookies = collect_cookies(w);
            w.render_internal(app, ui::sitedata_page(app, &cookies), "Site Data");
        }
        "engine" => {
            let engine = str_of("engine");
            if !jbl::ENGINES.iter().any(|(id, _, _)| *id == engine) {
                return;
            }
            app.set_engine(engine);
            if w.is_launcher {
                reload_launcher(app, w, None, None);
            } else if w.tabs.get(w.active).map(|t| t.url.is_empty()).unwrap_or(false) {
                w.render_internal(app, ui::newtab_page(app), "New Tab");
            }
        }

        // ---- vault actions ----
        "pwdsave2" => {
            // manual entry from the vault page form
            let host = str_of("host");
            let user = str_of("user");
            let pass = str_of("pass");
            if host.is_empty() || pass.is_empty() {
                if let Some(wv) = w.page_wv() {
                    eval(wv, "if(window.__jarbAF)__jarbAF.error('Site and password are required.');");
                }
                return;
            }
            // host_of handles bare hosts AND full URLs — prefixing https://
            // unconditionally turned "https://x.com" into "https://https://…"
            let host = jbl::host_of(str_of("host"));
            let host = if host.is_empty() { str_of("host").trim().to_string() } else { host };
            match encrypt_pw(pass) {
                Ok(enc) => {
                    app.vault_upsert(jbl::VaultEntry {
                        host: host.clone(),
                        url: format!("https://{}", host),
                        user: if user.is_empty() { "(manual)".into() } else { user.to_string() },
                        enc,
                        title: "Saved manually".into(),
                        created: jbl::now(),
                        used: 0,
                    });
                    w.render_internal(app, ui::vault_page(app), "Passwords");
                    toast(&w.chrome, &format!("Saved login for {}", host), true);
                }
                Err(e) => {
                    if let Some(wv) = w.page_wv() {
                        eval(wv, &format!(
                            "if(window.__jarbAF)__jarbAF.error({});",
                            jstr(&e)
                        ));
                    }
                }
            }
        }
        "pwddel" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if app.vault_remove(idx) {
                w.render_internal(app, ui::vault_page(app), "Passwords");
                toast(&w.chrome, "Password deleted", true);
            }
        }
        "pwduser" => {
            // copy the username of a saved login
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if let Some(e) = app.vault().get(idx) {
                let user = if e.user == "(manual)" { String::new() } else { e.user.clone() };
                if user.is_empty() {
                    toast(&w.chrome, "No username saved for this login", false);
                } else if let Some(wv) = w.page_wv() {
                    eval(
                        wv,
                        &format!("if(window.JarBrowser)JarBrowser.copyText({});", jstr(&user)),
                    );
                }
            }
        }
        "pwdcopy" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if let Some(e) = app.vault().get(idx) {
                match decrypt_pw(&e.enc) {
                    Ok(plain) => {
                        if let Some(wv) = w.page_wv() {
                            eval(
                                wv,
                                &format!("if(window.JarBrowser)JarBrowser.copyText({});", jstr(&plain)),
                            );
                        }
                    }
                    Err(e) => toast(&w.chrome, &format!("Decrypt failed: {}", e), false),
                }
            }
        }
        "pwdreveal" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if let Some(e) = app.vault().get(idx) {
                match decrypt_pw(&e.enc) {
                    Ok(plain) => {
                        if let Some(wv) = w.page_wv() {
                            eval(
                                wv,
                                &format!(
                                    "if(window.JarBrowser)JarBrowser.revealPass({},{});",
                                    idx, jstr(&plain)
                                ),
                            );
                        }
                    }
                    Err(e) => toast(&w.chrome, &format!("Decrypt failed: {}", e), false),
                }
            }
        }

        // ---- settings / site data ----
        "clearcookies" => {
            let mut failed = 0usize;
            for t in &w.tabs {
                if t.wv.clear_all_browsing_data().is_err() {
                    failed += 1;
                }
            }
            if failed > 0 && failed == w.tabs.len() {
                // WebKitGTK has no "clear everything" call in some versions —
                // claiming success there would be a lie the user finds out
                // about at the next login
                toast(&w.chrome, "This webview cannot clear site data — remove the jar's profile folder instead", false);
            } else {
                toast(&w.chrome, "All cookies & site data cleared for this browser", true);
            }
            app.log("cleared all browsing data");
        }
        "clearsite" => {
            let host = str_of("host");
            let mut removed = 0usize;
            for t in &w.tabs {
                if let Ok(cks) = t.wv.cookies() {
                    for ck in cks.iter() {
                        let dom = ck.domain().unwrap_or("").trim_start_matches('.');
                        // the cookie may sit on the host, on one of its
                        // subdomains (accounts.example.com for example.com) OR
                        // on the parent domain (.example.com for
                        // www.example.com) — all three must go, or the site
                        // stays signed in after "Clear cookies"
                        if dom == host
                            || dom.ends_with(&format!(".{}", host))
                            || host.ends_with(&format!(".{}", dom))
                        {
                            let _ = t.wv.delete_cookie(ck);
                            removed += 1;
                        }
                    }
                }
            }
            toast(
                &w.chrome,
                &format!("Removed {} cookie(s) for {}", removed, host),
                removed > 0,
            );
            let cookies = collect_cookies(w);
            w.render_internal(app, ui::sitedata_page(app, &cookies), "Site Data");
        }
        "delneversave" => {
            app.never_save_clear();
            toast(&w.chrome, "Never-save list cleared", true);
            w.render_internal(app, ui::settings_page(app), "Settings");
        }
        "delsite" => {
            app.site_remove(str_of("host"));
            let cookies = collect_cookies(w);
            w.render_internal(app, ui::sitedata_page(app, &cookies), "Site Data");
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- window frame

/// Fill the monitor's WORK area (Windows) or ask the WM to maximize (Linux).
/// A frameless Windows window maximized by the OS covers the taskbar, so we
/// do the geometry ourselves there.
fn maximize_window(w: &mut Win) {
    let pos = w.window.outer_position().ok();
    let size = w.window.inner_size();
    if let Some(p) = pos {
        w.restore = Some((p.x, p.y, size.width, size.height));
    }
    #[cfg(windows)]
    {
        if let Some((x, y, ww, hh)) = work_area(&w.window) {
            w.window.set_outer_position(tao::dpi::PhysicalPosition::new(x, y));
            w.window.set_inner_size(tao::dpi::PhysicalSize::new(ww as u32, hh as u32));
            w.maximized = true;
            w.relayout();
            return;
        }
    }
    w.window.set_maximized(true);
    w.maximized = true;
    w.relayout();
}

fn restore_window(w: &mut Win) {
    w.maximized = false;
    // drop the OS maximize state FIRST: a maximized window ignores position
    // and size requests, so restoring without this did nothing at all
    if w.window.is_maximized() {
        w.window.set_maximized(false);
    }
    if let Some((x, y, ww, hh)) = w.restore.take() {
        w.window.set_outer_position(tao::dpi::PhysicalPosition::new(x, y));
        w.window.set_inner_size(tao::dpi::PhysicalSize::new(ww, hh));
    }
    w.relayout();
}

/// tell the caption buttons whether to show "maximize" or "restore"
fn sync_win_state(w: &mut Win) {
    let max = w.maximized || w.window.is_maximized();
    eval(
        &w.chrome,
        &format!("if(window.JarChrome)JarChrome.setWin({});", if max { "true" } else { "false" }),
    );
}

/// The monitor work area (physical px) the window sits on — Windows only.
#[cfg(windows)]
fn work_area(window: &Window) -> Option<(i32, i32, i32, i32)> {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    let hwnd = HWND(window.hwnd() as *mut core::ffi::c_void);
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let r = mi.rcWork;
            return Some((r.left, r.top, r.right - r.left, r.bottom - r.top));
        }
    }
    None
}

// ---------------------------------------------------------------- vpn glue

/// Push a fresh status payload into every open VPN surface: the launcher's
/// section, and every browser window's VPN dock.
fn vpn_tick(vpn: &Arc<jbl::vpn::VpnService>, wins: &mut HashMap<WindowId, Win>) {
    let st = vpn
        .current()
        .map(|h| serde_json::to_string(&h.status()).unwrap_or_default())
        .unwrap_or_else(|| "null".into());
    let push = format!("if(window.VpnUI)VpnUI.push({});", st);
    for w in wins.values() {
        if w.is_launcher {
            // the launcher's VPN section (only when it has been opened)
            eval(&w.chrome, &push);
        }
        if let Some(d) = &w.vpn_dock {
            eval(d, &push);
        }
    }
}

/// Re-render a browser window's VPN dock in place (after connect changes).
fn refresh_dock(app: &jbl::App, vpn: &Arc<jbl::vpn::VpnService>, w: &mut Win) {
    if let Some(d) = &w.vpn_dock {
        let _ = d.load_html(&jbl::vpn_page::vpn_page(app, vpn));
    }
}

/// Re-render the launcher's VPN section in place (keeps the nav + jars).
fn refresh_launcher_vpn(app: &jbl::App, vpn: &Arc<jbl::vpn::VpnService>, w: &mut Win) {
    let html = jbl::launcher_vpn::launcher_vpn_page(app, vpn);
    eval(&w.chrome, &ui::inject_section_js("vpn", &ui::section_payload(&html, "#sec-vpn")));
}

/// Closing the launcher while the tray is alive hides it instead of quitting.
/// Returns true when it did (the caller must then NOT remove the window).
fn hide_launcher_to_tray(wins: &HashMap<WindowId, Win>, wid: WindowId) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    if !TRAY_ACTIVE.load(SeqCst) {
        return false;
    }
    let Some(w) = wins.get(&wid) else {
        return false;
    };
    if !w.is_launcher {
        return false; // jars close normally — that is how you close a browser
    }
    w.window.set_visible(false);
    true
}

fn reload_launcher(app: &jbl::App, w: &mut Win, fresh: Option<&str>, note: Option<(&str, bool)>) {
    // only the launcher window ever reloads its own page
    if !w.is_launcher {
        return;
    }
    // the document is about to be replaced: the cached tab payload no longer
    // describes what the strip shows
    w.tabs_sent.clear();
    w.shelf_sig = jbl::shelf_signature(app);
    let mut html = ui::launcher_page(app);
    // Everything the reloaded page must know goes INTO the document: an eval
    // fired right after load_html runs on the OLD document (WebView2 swaps it
    // asynchronously) and dies with it. That is why the celebration below is
    // embedded — and why every confirmation / error toast used to vanish
    // (rename, recolor, delete all reload the shelf).
    let mut inject = String::new();
    if let Some(name) = fresh {
        let jname = serde_json::to_string(name).unwrap_or_default();
        inject.push_str(&format!("<script>window.__jarbFresh={};</script>", jname));
    }
    if let Some((msg, ok)) = note {
        inject.push_str(&format!(
            "<script>window.__jarbToast={{msg:{},ok:{}}};</script>",
            jstr(msg),
            if ok { "true" } else { "false" }
        ));
    }
    if !inject.is_empty() {
        html = html.replacen("</body>", &format!("{}</body>", inject), 1);
    }
    let _ = w.chrome.load_html(&html);
    eval(
        &w.chrome,
        &format!(
            "if(window.JarBrowser)JarBrowser.setIdentity({});",
            app_identity(app)
        ),
    );
}

/// This jar's history rows matching the omnibox query (title/url/host,
/// case-insensitive, newest first, capped).
fn history_suggestions(app: &jbl::App, q: &str) -> Vec<SugItem> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    app.history()
        .into_iter()
        .filter(|h| {
            h.title.to_lowercase().contains(&q)
                || h.url.to_lowercase().contains(&q)
                || h.host.to_lowercase().contains(&q)
        })
        .take(4)
        .map(|h| SugItem { t: h.title, u: h.url, k: "hist" })
        .collect()
}

/// The autocomplete endpoint per search engine (all reply
/// `[query, [suggestions...]]`-shaped JSON, fetched from Rust so CORS
/// never applies).
fn engine_suggest_url(engine: &str, q: &str) -> Option<String> {
    let q = jbl::url_encode(q);
    Some(match engine {
        "google" => format!("https://suggestqueries.google.com/complete/search?client=firefox&q={q}"),
        "bing" => format!("https://api.bing.com/osjson.aspx?query={q}"),
        "duckduckgo" => format!("https://duckduckgo.com/ac/?type=list&q={q}"),
        "youtube" => {
            format!("https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&q={q}")
        }
        "wikipedia" => {
            format!("https://en.wikipedia.org/w/api.php?action=opensearch&limit=8&search={q}")
        }
        _ => return None,
    })
}

/// Engine autocomplete -> suggestion rows (capped at 8). Two shapes exist:
///  * `[query, ["s1", "s2", …]]` — Google / Bing / YouTube / Wikipedia
///  * `[{"phrase": "s1"}, …]` — DuckDuckGo (its rows used to be dropped, so
///    picking DuckDuckGo silently gave no network suggestions at all)
fn parse_suggest_json(body: &str) -> Vec<SugItem> {
    let v: serde_json::Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let row = |s: &str| SugItem { t: s.to_string(), u: String::new(), k: "net" };
    let from_strings = |arr: &Vec<serde_json::Value>| -> Vec<SugItem> {
        arr.iter()
            .filter_map(|x| x.as_str())
            .filter(|s| !s.trim().is_empty())
            .take(8)
            .map(row)
            .collect()
    };
    if let Some(arr) = v.get(1).and_then(|l| l.as_array()) {
        return from_strings(arr);
    }
    if let Some(arr) = v.as_array() {
        return arr
            .iter()
            .filter_map(|x| x.get("phrase").and_then(|p| p.as_str()))
            .filter(|s| !s.trim().is_empty())
            .take(8)
            .map(row)
            .collect();
    }
    Vec::new()
}

fn collect_cookies(w: &Win) -> Vec<(String, String, bool)> {
    match w.tabs.get(w.active) {
        Some(t) => t
            .wv
            .cookies()
            .map(|cs| {
                cs.iter()
                    .map(|c| {
                        (
                            c.domain().unwrap_or("").trim_start_matches('.').to_string(),
                            c.name().to_string(),
                            c.expires().is_none(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        None => Vec::new(),
    }
}

// ---------------------------------------------------------------- IPC: tabs

fn tab_msg(
    wins: &mut HashMap<WindowId, Win>,
    app: &jbl::App,
    hwnd: u64,
    payload: &str,
    tab_url: &str,
) {
    let v: serde_json::Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
    let str_of = |k: &str| v.get(k).and_then(|c| c.as_str()).unwrap_or("");

    let (wid, idx) = match wins
        .iter()
        .find_map(|(k, w)| w.tab_index_by_hwnd(hwnd).map(|i| (*k, i)))
    {
        Some(x) => x,
        None => return,
    };

    // ---- origin gate ----
    // USER_JS (and therefore window.ipc) is injected into EVERY tab, including
    // remote pages, so any website can post arbitrary IPC. The gate used to be
    // "is tab.url empty?", which is a RACE: `render_internal` clears tab.url
    // the moment the user clicks Passwords/History/Settings, while the hostile
    // document is still running and its queued messages are still being
    // drained — every privileged command was accepted in that window.
    //
    // Now each internal render embeds a fresh 128-bit token in its document
    // (`ui::with_priv_token`) and USER_JS attaches it to every message. A web
    // page never sees a token, so it cannot drive the vault, cookies, history,
    // favorites, settings or the VPN — not even during that window.
    let tok = v.get("tok").and_then(|c| c.as_str()).unwrap_or("");
    let internal = {
        let want = wins
            .values()
            .find_map(|w| w.tabs.get(idx).map(|t| t.priv_tok.clone()))
            .unwrap_or_default();
        !want.is_empty() && !tok.is_empty() && tok == want
    };
    // `suggest` is deliberately NOT allowed from a web page: it answers with
    // this jar's history (titles + URLs) and the page can read the reply, so
    // a hostile site could dump the whole history by probing 2-char prefixes.
    // `vpnopen` / the internal-page commands are likewise internal-only.
    // `hotkey` stays open (shortcuts must work while reading a page) but the
    // forwarder only sends TRUSTED key events, so page JS cannot forge one.
    if !internal && !matches!(cmd, "pwdcap" | "pwdsave" | "pwdnever" | "pwdused" | "navigate" | "hotkey") {
        app.log(&format!("blocked \"{}\" from a web page", cmd));
        return;
    }

    // keyboard shortcuts forwarded by USER_JS: the chrome strip owns the real
    // handlers, but focus lives in the tab webview most of the time, so the
    // documented shortcuts (Ctrl+T/W/H/J/P/R/L, Ctrl+Tab, Alt+arrows) were
    // dead unless the omnibox happened to have focus.
    if cmd == "hotkey" {
        // window.ipc is reachable from page JS, so a web page could post this
        // command itself: the proof is what makes it a real key press.
        if !jbl::hotkey_token_ok(
            str_of("sid"),
            v.get("n").and_then(|c| c.as_u64()).unwrap_or(0),
            str_of("t"),
        ) {
            app.log("blocked a forged hotkey from a page");
            return;
        }
        let key = str_of("k");
        let dir = v.get("dir").and_then(|c| c.as_i64()).unwrap_or(1);
        let payload = match key {
            "t" => "{\"cmd\":\"newtab\"}",
            // close the tab that sent the hotkey (chrome_msg's closetab
            // defaults to index 0 without an explicit idx)
            "w" => &format!("{{\"cmd\":\"closetab\",\"idx\":{}}}", idx),
            "j" => "{\"cmd\":\"vault\"}",
            "h" => "{\"cmd\":\"history\"}",
            "p" => "{\"cmd\":\"vpntoggle\"}",
            "r" => "{\"cmd\":\"reload\"}",
            "l" => "{\"cmd\":\"focusomni\"}",
            "tab" => {
                let d = if dir < 0 { -1 } else { 1 };
                if d < 0 { "{\"cmd\":\"nexttab\",\"dir\":-1}" } else { "{\"cmd\":\"nexttab\",\"dir\":1}" }
            }
            "back" => "{\"cmd\":\"back\"}",
            "fwd" => "{\"cmd\":\"forward\"}",
            _ => return,
        };
        let (vpn, vpn_rt) = vpn_ctx();
        let proxy = current_proxy();
        if let Some(w) = wins.get_mut(&wid) {
            // act on the SENDING tab: chrome_msg works on w.active
            let prev = w.active;
            w.active = idx;
            chrome_msg(app, &proxy, &vpn, &vpn_rt, w, wid, payload);
            // restore the previous active tab ONLY when the command did not
            // move it: nexttab / closetab legitimately change w.active, and
            // blindly restoring left the strip highlighting (and the omnibox
            // navigating) a tab that was no longer on screen — or an index
            // past the end after closing the last tab
            if w.active == idx {
                w.active = prev;
            }
            if !w.tabs.is_empty() && w.active >= w.tabs.len() {
                w.active = w.tabs.len() - 1;
            }
            w.show_active();
        }
        return;
    }

    // internal-page commands re-dispatch through the chrome handler
    match cmd {
        "navigate" => {
            let raw = str_of("v");
            if !raw.trim().is_empty() {
                let url = match jbl::classify_input(raw) {
                    jbl::Target::Url(u) => u,
                    jbl::Target::Search(q) => jbl::search_url(&app.engine(), &q),
                };
                if let Some(w) = wins.get_mut(&wid) {
                    // a network reply for the query we just left must not
                    // re-open the dropdown over the page we navigated to
                    w.suggest_q.clear();
                    if let Some(tab) = w.tabs.get_mut(idx) {
                        let _ = tab.wv.load_url(&url);
                        tab.url = url;
                        // a web navigation: no privilege token, no pending
                        // save bubble, and the spinner starts now
                        tab.priv_tok.clear();
                        tab.pending_pwd = None;
                        tab.loading = true;
                    }
                    w.sync_tabs();
                }
            }
            return;
        }
        "engine" => {
            let engine = str_of("engine");
            if !jbl::ENGINES.iter().any(|(id, _, _)| *id == engine) {
                return;
            }
            app.set_engine(engine);
            if let Some(w) = wins.get_mut(&wid) {
                // re-render the page the chip lives on (Settings / New Tab) —
                // always loading the start page used to kick the user out of
                // Settings the moment they picked an engine
                let title = w.tabs.get(idx).map(|t| t.title.clone()).unwrap_or_default();
                let page = match title.as_str() {
                    "Settings" => ui::settings_page(app),
                    "Favorites" => ui::favorites_page(app),
                    _ => ui::newtab_page(app),
                };
                if let Some(tab) = w.tabs.get_mut(idx) {
                    // an internal re-render needs a FRESH privilege token, or
                    // the page it replaces keeps the right to drive privileged
                    // commands (see the gate above)
                    let tok = new_priv_token();
                    let _ = tab.wv.load_html(&ui::with_priv_token(&page, &tok));
                    tab.priv_tok = tok;
                    tab.title = if title == "Settings" { "Settings".into() } else if title == "Favorites" { "Favorites".into() } else { "New Tab".into() };
                    tab.url = String::new();
                    tab.loading = true;
                }
                w.sync_tabs();
            }
            return;
        }
        "vault" | "settings" | "sitedata" | "home" | "clearcookies" | "clearsite"
        | "delsite" | "delneversave" | "opendata" | "pwdcopy" | "pwduser" | "pwdreveal" | "pwddel"
        | "pwdsave2"
        // the VPN page lives in a tab: its commands arrive via TabMsg and must
        // re-dispatch through chrome_msg like the other internal pages
        | "vpn" | "vpntoggle" | "vpnclose" | "vpnopen" | "vpnconnect" | "vpndisconnect"
        | "vpndelete" | "vpnconnectsaved" | "vpnsub"
        | "history" | "clearhistory" | "theme" | "netmode" | "suggest" | "sugsel" | "sugclose"
        | "copytext" | "favorites" | "favtoggle" | "favremove" => {
            let (vpn, vpn_rt) = vpn_ctx();
            let proxy = current_proxy();
            if let Some(w) = wins.get_mut(&wid) {
                // act on the SENDING tab: chrome_msg works on w.active, and a
                // click that lands right after a tab switch must not re-render
                // (or paint the suggestion overlay into) a different tab
                let prev = w.active;
                w.active = idx;
                chrome_msg(app, &proxy, &vpn, &vpn_rt, w, wid, payload);
                if w.active == idx {
                    w.active = prev;
                }
                if !w.tabs.is_empty() && w.active >= w.tabs.len() {
                    w.active = w.tabs.len() - 1;
                }
            }
            return;
        }
        _ => {}
    }

    // password capture pipeline
    let w = match wins.get_mut(&wid) {
        Some(w) => w,
        None => return,
    };
    match cmd {
        "pwdcap" => {
            let user = str_of("user");
            let pass = str_of("pass");
            let title = str_of("title");
            let url = if tab_url.is_empty() { str_of("url") } else { tab_url };
            let host = jbl::host_of(url);
            if host.is_empty() || pass.is_empty() || app.is_never_save(&host) {
                return;
            }
            let is_update = app
                .vault_match_host(&host)
                .map(|e| decrypt_pw(&e.enc).map(|p| p == pass).unwrap_or(false))
                .unwrap_or(false);
            // remember WHAT we offered: pwdsave / pwdnever are only honoured
            // for this host + password (a page could otherwise overwrite the
            // user's real saved login for its own site with one post)
            w.tabs[idx].pending_pwd = Some((host.clone(), pass.to_string()));
            eval(
                &w.tabs[idx].wv,
                &format!(
                    "if(window.JarBrowser)JarBrowser.savePrompt({{url:{},host:{},user:{},pass:{},title:{},update:{}}});",
                    jstr(url), jstr(&host), jstr(user), jstr(pass), jstr(title),
                    if is_update { "true" } else { "false" }
                ),
            );
        }
        "pwdsave" => {
            // the host comes from the TAB's own url, never from the payload:
            // a web page must not be able to write (or overwrite) a vault
            // entry for some other site — and it may only save what the save
            // bubble actually offered (see `pending_pwd`)
            let url = if tab_url.trim().is_empty() { str_of("url") } else { tab_url };
            let host = jbl::host_of(url);
            let pass = str_of("pass");
            if host.is_empty() || pass.is_empty() {
                return;
            }
            match w.tabs[idx].pending_pwd.take() {
                Some((ph, pp)) if ph == host && pp == pass => {}
                _ => {
                    app.log("blocked a password save that no save bubble offered");
                    return;
                }
            }
            match encrypt_pw(pass) {
                Ok(enc) => {
                    app.vault_upsert(jbl::VaultEntry {
                        host,
                        url: url.to_string(),
                        user: str_of("user").to_string(),
                        enc,
                        title: str_of("title").to_string(),
                        created: jbl::now(),
                        used: jbl::now(),
                    });
                    app.log(&format!("password saved for {}", url));
                    toast(&w.chrome, "Password saved", true);
                }
                Err(e) => toast(&w.chrome, &format!("Could not save: {}", e), false),
            }
        }
        "pwdnever" => {
            let url = if tab_url.trim().is_empty() { str_of("url") } else { tab_url };
            let host = jbl::host_of(url);
            // only the site the bubble was offered for, and only while it is
            // pending — a page could otherwise silently add itself to the
            // never-save list (or remove the prompt for good)
            match w.tabs[idx].pending_pwd.take() {
                Some((ph, _)) if ph == host && !host.is_empty() => {}
                _ => {
                    app.log("blocked a never-save that no save bubble offered");
                    return;
                }
            }
            app.never_save_add(&host);
            toast(&w.chrome, "Never save passwords for this site", true);
        }
        "pwdused" => {
            let url = if tab_url.trim().is_empty() { str_of("url") } else { tab_url };
            let host = jbl::host_of(url);
            let mut vs = app.vault();
            if let Some(e) = vs.iter_mut().find(|e| e.host == host) {
                e.used = jbl::now();
            }
            app.vault_save_all(&vs);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- win32 helpers

fn icon_swapper(path: &std::path::Path, color: usize) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win_icon::swap_icon(path, color)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, color);
        Ok(())
    }
}

/// Stamp a deferred launcher self-recolor (see Settings.launcher_icon_color):
/// Windows refuses to rewrite the resources of a running exe, so the icon
/// lands here, before the window exists.
#[cfg(windows)]
fn apply_pending_launcher_icon(app: &jbl::App) {
    let mut s = app.settings();
    let Some(c) = s.launcher_icon_color else {
        return;
    };
    match icon_swapper(&app.exe_path, c) {
        Ok(()) => {
            s.launcher_icon_color = None;
            app.settings_save(&s);
        }
        Err(e) => eprintln!("[jarbrowser] deferred launcher icon: {}", e),
    }
}

#[cfg(windows)]
fn open_folder(path: &std::path::Path) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        // <= 32 is an error code, not a handle: ignoring it made "Open folder"
        // fail with no feedback at all
        let r = ShellExecuteW(
            None,
            windows::core::w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        if r.0 as isize <= 32 {
            eprintln!("[jarbrowser] ShellExecuteW failed for {} ({})", path.display(), r.0 as isize);
        }
    }
}

#[cfg(not(windows))]
fn open_folder(path: &std::path::Path) {
    // spawn + drop leaves a zombie for the life of the launcher; reap it on a
    // helper thread instead
    let p = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = std::process::Command::new("xdg-open").arg(&p).status();
    });
}

fn webview_fatal(which: &str, e: &wry::Error) -> ! {
    #[cfg(windows)]
    {
        fatal(&format!(
            "JarBrowser could not create the {} webview.\n\n{}\n\nThis is usually a missing or broken WebView2 Runtime. Install it from:\nhttps://developer.microsoft.com/microsoft-edge/webview2/",
            which, e
        ))
    }
    #[cfg(not(windows))]
    {
        let msg = format!(
            "JarBrowser could not create the {} webview:\n{}\n\nFix: sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0\n(log: ~/.local/share/jarbrowser/crash.log)",
            which, e
        );
        eprintln!("{}", msg);
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn fatal(msg: &str) -> ! {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_OK, MESSAGEBOX_STYLE,
    };
    let wide: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let cap: Vec<u16> = "JarBrowser".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let style: MESSAGEBOX_STYLE = MB_OK | MB_ICONERROR;
        let _ = MessageBoxW(None, PCWSTR(wide.as_ptr()), PCWSTR(cap.as_ptr()), style);
    }
    std::process::exit(1);
}

#[cfg(not(windows))]
fn fatal(msg: &str) -> ! {
    eprintln!("JarBrowser: {}", msg);
    // a .desktop launcher gives the user no terminal to read: try to say it
    // on the desktop too (best effort, both tools are optional)
    let _ = std::process::Command::new("zenity")
        .args(["--error", "--title", "JarBrowser", "--text", msg])
        .status();
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "JarBrowser", "JarBrowser", msg])
        .status();
    std::process::exit(1);
}

// ---------------------------------------------------------------- password crypto

/// Windows: DPAPI (CryptProtectData), scoped to the user.
#[cfg(windows)]
fn encrypt_pw(plain: &str) -> Result<String, String> {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as B64;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut data = plain.as_bytes().to_vec();
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|e| format!("CryptProtectData failed: {}", e))?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as _)));
        Ok(B64.encode(bytes))
    }
}

#[cfg(windows)]
fn decrypt_pw(b64: &str) -> Result<String, String> {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as B64;
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB, CryptUnprotectData,
    };

    let mut data = B64
        .decode(b64.trim())
        .map_err(|e| format!("bad base64: {}", e))?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|e| format!("CryptUnprotectData failed: {}", e))?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as _)));
        String::from_utf8(bytes).map_err(|_| "password is not valid UTF-8".into())
    }
}


// ---------------------------------------------------------------- password crypto (Linux)

/// Linux: AES-256-GCM with a per-profile key file (0600) under the profile dir.
/// Format: base64(nonce[12] || ciphertext || tag[16]).
#[cfg(not(windows))]
fn encrypt_pw(plain: &str) -> Result<String, String> {
    use aes_gcm::aead::{Aead, AeadCore, OsRng};
    use aes_gcm::{Aes256Gcm, KeyInit};
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as B64;

    let (key, _kpath) = linux_vault_key()?;
    let cipher = Aes256Gcm::new((&key).into());
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ct = cipher
        .encrypt(&nonce, plain.as_bytes())
        .map_err(|_| "encrypt failed".to_string())?;
    Ok(B64.encode([nonce.as_slice(), ct.as_slice()].concat()))
}

#[cfg(not(windows))]
fn decrypt_pw(b64: &str) -> Result<String, String> {
    use aes_gcm::aead::Aead;
    use aes_gcm::{Aes256Gcm, KeyInit};
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as B64;

    let raw = B64
        .decode(b64.trim())
        .map_err(|e| format!("bad base64: {}", e))?;
    if raw.len() < 12 + 16 {
        return Err("vault blob too short".into());
    }
    let (key, _) = linux_vault_key()?;
    let (nonce, ct) = raw.split_at(12);
    let pt = Aes256Gcm::new((&key).into())
        .decrypt(aes_gcm::Nonce::from_slice(nonce), ct)
        .map_err(|_| "wrong key or corrupted entry".to_string())?;
    String::from_utf8(pt).map_err(|_| "password is not valid UTF-8".into())
}

#[cfg(not(windows))]
fn linux_vault_key() -> Result<([u8; 32], std::path::PathBuf), String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    // JARBROWSER_HOME IS the data root (fallback_root semantics) — appending
    // "jarbrowser" to it put vault.key somewhere the rest of the app never
    // looks. XDG_DATA_HOME is a base dir, so it gets the "jarbrowser" suffix.
    let dir = if let Some(h) = std::env::var("JARBROWSER_HOME").ok().filter(|s| !s.is_empty()) {
        std::path::PathBuf::from(h)
    } else {
        std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
                    .join(".local/share")
            })
            .join("jarbrowser")
    };
    let kpath = dir.join("vault.key");
    if let Ok(k) = fs::read(&kpath) {
        if k.len() == 32 {
            let mut a = [0u8; 32];
            a.copy_from_slice(&k);
            return Ok((a, kpath));
        }
    }
    use aes_gcm::aead::OsRng;
    use aes_gcm::aead::rand_core::RngCore;
    let mut k = [0u8; 32];
    OsRng.fill_bytes(&mut k);
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(&kpath, k);
    let _ = fs::set_permissions(&kpath, fs::Permissions::from_mode(0o600));
    Ok((k, kpath))
}



