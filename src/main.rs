//! JarBrowser 2.0 — a tabbed, multi-profile search & session browser for Windows.
//!
//! Two modes in one binary:
//! - **Browser mode** (any exe whose name is not "JarBrowser"): a normal tabbed
//!   browser window. Tabs are child webviews stacked on one tao window; a
//!   chrome webview at the top of the same window renders the tab strip and
//!   the toolbar (back / reload / address bar / new tab). All data lives in
//!   `C:\JarBrowser\profiles\<exe name>` (cookies, sessions, passwords).
//! - **Manager mode** (JarBrowser.exe itself): the control panel — create new
//!   browsers (random name, random jar color), launch or delete them, open
//!   their data folders.
//!
//! "Create new browser" copies the exe next to itself; the copy is a fully
//! isolated browser. The exe never expires and works from any folder.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// `cargo test` on non-Windows hosts only compiles the pure-logic module
// (profile.rs has no GUI deps); the full app needs the Windows/WebView2 stack.
#[cfg(all(test, not(target_os = "windows")))]
mod profile;

#[cfg(not(all(test, not(target_os = "windows"))))]
mod loader;
#[cfg(not(all(test, not(target_os = "windows"))))]
mod profile;
#[cfg(not(all(test, not(target_os = "windows"))))]
mod selfrep;
#[cfg(not(all(test, not(target_os = "windows"))))]
mod ui;
#[cfg(not(all(test, not(target_os = "windows"))))]
mod vault;

use std::arch::global_asm;

// Trampolines for the five WebView2Loader.dll imports. The real addresses are
// filled at runtime by `loader::init` (DLL extracted from this very exe into
// C:\JarBrowser\bin and LoadLibrary'd from there). This is what makes the exe
// fully standalone: no external WebView2Loader.dll needed next to it.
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

use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, http::Request};

use crate::profile::Profile;

/// Height of the chrome (tab strip + toolbar) area, in logical px.
const CHROME_H: f64 = 104.0;

/// One tab: a child webview + its current state, owned by a BrowserWindow.
pub struct Tab {
    pub wv: WebView,
    /// current or last-known page URL (for the address bar)
    pub url: String,
    /// document title
    pub title: String,
}

/// A browser window: one chrome webview (tab strip + toolbar, occupying the
/// top CHROME_H px) plus tab content webviews below it.
pub struct BrowserWindow {
    pub window: Window,
    /// chrome = the app UI (tab strip + toolbar); occupies the top strip
    pub chrome: WebView,
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// logical size at last layout
    pub last_size: (f64, f64),
    pub scale: f64,
    /// deferred tab creation (a new tab needs the shared WebContext, which
    /// only the event loop closure can reach)
    pub pending_new_tab: Option<Option<String>>,
    /// manager mode: this window is the control panel, not a browser
    pub is_manager: bool,
}

#[derive(Debug)]
enum UserEvent {
    /// ipc message from the chrome webview of a window
    ChromeMsg(WindowId, String),
    /// a tab webview sent an ipc message (routed by sender hwnd)
    TabMsg(u64, String),
    /// a tab changed its title / url (id = sender container hwnd)
    TabMeta(u64, String, String),
    /// the manager asked to open a browser instance
    Launch(String),
    /// a page asked to open a popup / new window (-> new tab)
    NewTabRequest(String),
}

fn window_icon(p: &Profile) -> Option<Icon> {
    let rgba = p.window_icon_rgba();
    Icon::from_rgba(rgba, 32, 32).ok()
}

fn jstr(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn eval(wv: &WebView, js: &str) {
    let _ = wv.evaluate_script(js);
}

fn main() {
    let app = profile::Profile::init();

    // Boot the embedded WebView2 loader BEFORE creating any webview.
    if let Err(e) = loader::init(&app.base_dir.join("bin")) {
        let msg = format!(
            "JarBrowser: failed to prepare WebView2\n{}\n\nIf the WebView2 Runtime is missing, install it from:\nhttps://developer.microsoft.com/microsoft-edge/webview2/",
            e
        );
        fatal_dialog(&msg);
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    init_proxy(&proxy);

    let mut web_context = WebContext::new(Some(app.wv2_dir.clone()));
    let mut browsers: HashMap<WindowId, BrowserWindow> = HashMap::new();

    // Manager mode: JarBrowser.exe is the control panel; created exes browse.
    if is_manager(&app) {
        open_manager(&event_loop, &mut web_context, &proxy, &app, &mut browsers);
    } else {
        open_browser(
            &event_loop,
            &mut web_context,
            &proxy,
            &app,
            &mut browsers,
            None,
        );
    }

    event_loop.run(move |event, _event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;

        // deferred work that needs the shared WebContext
        let new_tab_reqs: Vec<(WindowId, Option<String>)> = {
            let mut take = Vec::new();
            for (wid, bw) in browsers.iter_mut() {
                if let Some(url) = bw.pending_new_tab.take() {
                    take.push((*wid, url));
                }
            }
            take
        };
        for (wid, url) in new_tab_reqs {
            if let Some(bw) = browsers.get_mut(&wid) {
                bw.new_tab(&mut web_context, &app, url);
            }
        }

        match event {
            Event::UserEvent(UserEvent::ChromeMsg(win, payload)) => {
                // needs &mut: look the window up mutably
                if let Some(bw) = browsers.get_mut(&win) {
                    handle_chrome_msg(bw, &app, &proxy, &payload);
                }
            }
            Event::UserEvent(UserEvent::TabMeta(hwnd, title, url)) => {
                for bw in browsers.values_mut() {
                    if let Some(idx) = bw.tab_index_by_hwnd(hwnd) {
                        // a non-empty url means NavigationCompleted (finished)
                        let finished = !url.is_empty() && url != "about:blank";
                        let tab_url = url.clone();
                        if !title.is_empty() {
                            bw.tabs[idx].title = title.clone();
                        }
                        if finished {
                            bw.tabs[idx].url = tab_url.clone();
                        }
                        let _ = bw.sync_tab(idx, &app);
                        // page finished: try autofill + record the site
                        if finished {
                            if let Some(entry) = app.vault_match(&tab_url) {
                                if let Ok(plain) = vault::decrypt(&entry.enc) {
                                    let js = format!(
                                        "if (window.JarBrowser) JarBrowser.autofill({}, {});",
                                        jstr(&entry.user), jstr(&plain)
                                    );
                                    eval(&bw.tabs[idx].wv, &js);
                                }
                            }
                            app.site_touch(&tab_url);
                        }
                        break;
                    }
                }
            }
            Event::UserEvent(UserEvent::TabMsg(hwnd, payload)) => {
                // messages from a tab's injected script (password capture etc.)
                let tab_url = browsers
                    .values()
                    .find_map(|bw| bw.tab_url_by_hwnd(hwnd))
                    .unwrap_or_default();
                handle_tab_msg(&mut browsers, &app, &proxy, hwnd, &payload, &tab_url);
            }
            Event::UserEvent(UserEvent::Launch(name)) => {
                let exe = app.exe_dir.join(format!("{}.exe", name));
                if exe.exists() {
                    let _ = Command::new(&exe).spawn();
                }
            }
            Event::UserEvent(UserEvent::NewTabRequest(url)) => {
                // open the popup as a new tab in the (single) browser window
                if let Some((wid, _)) = browsers
                    .iter()
                    .find(|(_, bw)| !bw.is_manager && bw.tab_index_by_hwnd(0).is_none())
                    .map(|(wid, _)| (*wid, ()))
                    .or_else(|| {
                        browsers
                            .iter()
                            .find(|(_, bw)| !bw.is_manager)
                            .map(|(wid, _)| (*wid, ()))
                    })
                {
                    if let Some(bw) = browsers.get_mut(&wid) {
                        bw.pending_new_tab = Some(Some(url));
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_size),
                window_id,
                ..
            } => {
                if let Some(bw) = browsers.get_mut(&window_id) {
                    bw.relayout(&app);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                browsers.remove(&window_id);
                if browsers.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(focused),
                window_id,
                ..
            } if focused => {
                if let Some(bw) = browsers.get(&window_id) {
                    if let Some(tab) = bw.tabs.get(bw.active) {
                        let _ = tab.wv.focus();
                    }
                }
            }
            _ => (),
        }
    });
}

/// Manager mode = the exe kept its default name.
fn is_manager(p: &Profile) -> bool {
    p.name.eq_ignore_ascii_case("JarBrowser")
}

// ---------------------------------------------------------------- windows

fn open_browser(
    event_loop: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    app: &Profile,
    browsers: &mut HashMap<WindowId, BrowserWindow>,
    start_url: Option<String>,
) {
    let window = WindowBuilder::new()
        .with_title(format!("{} — JarBrowser", app.name))
        .with_inner_size(LogicalSize::new(1200.0, 820.0))
        .with_min_inner_size(LogicalSize::new(520.0, 400.0))
        .with_window_icon(window_icon(app))
        .build(event_loop)
        .expect("failed to create window");

    let scale = window.scale_factor();
    let win_id = window.id();
    let proxy_ipc = proxy.clone();
    let proxy_popup = proxy.clone();

    // ---- chrome webview: occupies the top CHROME_H logical px, rest transparent
    let chrome_bounds = Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(1200.0, CHROME_H).into(),
    };
    let chrome = WebViewBuilder::new_with_web_context(ctx)
        .with_bounds(chrome_bounds)
        .with_transparent(true)
        .with_html(ui::chrome_page_full(app, &[]))
            .with_ipc_handler(move |req: Request<String>| {
                let _ = proxy_ipc.send_event(UserEvent::ChromeMsg(win_id, req.body().to_string()));
            })
            // chrome never navigates to the real web; internal navigations
        // (NavigateToString / about:blank from load_html) must pass through
        .with_navigation_handler(|uri| !uri.starts_with("http"))
            .build_as_child(&window)
            .expect("failed to create chrome webview");
    let _ = proxy_popup;

    let mut bw = BrowserWindow {
        window,
        chrome,
        tabs: Vec::new(),
        active: 0,
        last_size: (1200.0, 820.0),
        scale,
        pending_new_tab: None,
        is_manager: false,
    };

    // ---- first tab
    bw.new_tab(ctx, app, start_url);
    browsers.insert(win_id, bw);
}

fn open_manager(
    event_loop: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    app: &Profile,
    browsers: &mut HashMap<WindowId, BrowserWindow>,
) {
    // The manager is a single full-window webview (simplest, no tabs needed).
    let window = WindowBuilder::new()
        .with_title("JarBrowser — Control Panel")
        .with_inner_size(LogicalSize::new(1020.0, 700.0))
        .with_min_inner_size(LogicalSize::new(520.0, 400.0))
        .with_window_icon(window_icon(app))
        .build(event_loop)
        .expect("failed to create window");

    let win_id = window.id();
    let proxy_ipc = proxy.clone();
    let window_scale = window.scale_factor();

    let view = WebViewBuilder::new_with_web_context(ctx)
        .with_html(ui::manager_page_full(app))
        .with_initialization_script(ui::USER_JS)
        .with_ipc_handler(move |req: Request<String>| {
            let _ = proxy_ipc.send_event(UserEvent::ChromeMsg(win_id, req.body().to_string()));
        })
        .with_navigation_handler(|uri| !uri.starts_with("http"))
        .with_clipboard(true)
        .with_devtools(false)
        .build(&window) // full-window webview (auto-resizes via wry)
        .expect("failed to create manager webview");

    // reuse BrowserWindow with zero tabs; chrome = the whole page
    let bw = BrowserWindow {
        window,
        chrome: view,
        tabs: Vec::new(),
        active: 0,
        last_size: (1020.0, 700.0),
        scale: window_scale,
        pending_new_tab: None,
        is_manager: true,
    };
    browsers.insert(win_id, bw);
}

impl BrowserWindow {
    /// index of the tab whose webview container hwnd == sender
    fn tab_index_by_hwnd(&self, hwnd: u64) -> Option<usize> {
        self.tabs
            .iter()
            .position(|t| t.wv.id().parse::<u64>().ok() == Some(hwnd))
    }

    /// url of the tab whose webview container hwnd == sender
    fn tab_url_by_hwnd(&self, hwnd: u64) -> Option<String> {
        self.tabs
            .iter()
            .find(|t| t.wv.id().parse::<u64>().ok() == Some(hwnd))
            .map(|t| t.url.clone())
    }

    fn content_rect(&self, logical_w: f64, logical_h: f64) -> Rect {
        Rect {
            position: LogicalPosition::new(0.0, CHROME_H).into(),
            size: LogicalSize::new(logical_w, (logical_h - CHROME_H).max(0.0)).into(),
        }
    }

    /// push tab list + active state into the chrome webview
    fn sync_tabs(&self, app: &Profile) {
        let tabs_json: Vec<serde_json::Value> = self
            .tabs
            .iter()
            .map(|t| {
                serde_json::json!({
                    "title": if t.title.is_empty() { "New Tab".into() } else { t.title.clone() },
                    "url": t.url,
                })
            })
            .collect();
        let js = format!(
            "if (window.JarChrome) JarChrome.setTabs({}, {});",
            serde_json::to_string(&tabs_json).unwrap_or_else(|_| "[]".into()),
            self.active
        );
        eval(&self.chrome, &js);
        let _ = app;
    }

    fn sync_tab(&self, _idx: usize, app: &Profile) -> wry::Result<()> {
        self.sync_tabs(app);
        Ok(())
    }

    fn new_tab(&mut self, ctx: &mut WebContext, app: &Profile, url: Option<String>) {
        let logical = self.last_size;
        let rect = self.content_rect(logical.0, logical.1);

        // Tab handlers get their identity from a shared slot: we store the
        // freshly-built webview's container hwnd there right after
        // build_as_child, and every ipc/... message the tab emits carries it.
        // (The hwnd is only assigned inside build_as_child, so the closures
        // capture an Arc<AtomicU64> that we fill afterwards.)
        let slot: std::sync::Arc<std::sync::atomic::AtomicU64> =
            std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let slot_ipc = slot.clone();
        let slot_meta = slot.clone();
        let slot_load = slot.clone();

        // popups (target=_blank) open as a new tab with that URL;
        // no url = a fresh tab showing the start page
        let tab_title: String;
        let start_url = url.clone();
        let proxy_newtab = current_proxy();
        let mut builder = WebViewBuilder::new_with_web_context(ctx)
            .with_bounds(rect)
            .with_initialization_script(ui::USER_JS)
            .with_new_window_req_handler(move |uri, _features| {
                // target=_blank / window.open -> a new tab in this window
                let _ = proxy_newtab.send_event(UserEvent::NewTabRequest(uri));
                wry::NewWindowResponse::Deny
            })
            .with_ipc_handler({
                let proxy = current_proxy();
                move |req: Request<String>| {
                    let payload = req.body().to_string();
                    let hwnd = slot_ipc.load(std::sync::atomic::Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::TabMsg(hwnd, payload.clone()));
                }
            })
            .with_document_title_changed_handler({
                let proxy = current_proxy();
                move |title| {
                    let hwnd = slot_meta.load(std::sync::atomic::Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::TabMeta(hwnd, title, String::new()));
                }
            })
            .with_on_page_load_handler({
                let proxy = current_proxy();
                move |ev: PageLoadEvent, url: String| {
                    let finished = matches!(ev, PageLoadEvent::Finished);
                    let hwnd = slot_load.load(std::sync::atomic::Ordering::SeqCst);
                    let _ = proxy.send_event(UserEvent::TabMeta(
                        hwnd,
                        String::new(),
                        if finished { url } else { String::new() },
                    ));
                }
            })
            .with_clipboard(true)
            .with_devtools(false);

        match url {
            Some(u) => {
                builder = builder.with_url(&u);
                tab_title = String::new();
            }
            None => {
                // start page (with USER_JS injected and identity bound)
                builder = builder.with_html(ui::start_page_full(app));
                tab_title = "New Tab".into();
            }
        }

        let tab_wv = builder
            .build_as_child(&self.window)
            .expect("failed to create tab");

        // now we know the container hwnd — fill the slot so future messages
        // from this tab are routed correctly
        let tab_hwnd: u64 = tab_wv.id().parse().unwrap_or(0);
        slot.store(tab_hwnd, std::sync::atomic::Ordering::SeqCst);
        self.tabs.push(Tab {
            wv: tab_wv,
            url: start_url.unwrap_or_default(),
            title: tab_title,
        });
        self.active = self.tabs.len() - 1;
        self.show_active(app);
    }

    fn show_active(&mut self, app: &Profile) {
        for (i, t) in self.tabs.iter().enumerate() {
            let _ = t.wv.set_visible(i == self.active);
        }
        if let Some(t) = self.tabs.get(self.active) {
            let _ = t.wv.focus();
        }
        self.sync_tabs(app);
    }

    /// re-layout chrome + tabs after a resize
    fn relayout(&mut self, app: &Profile) {
        let phys = self.window.inner_size();
        let logical_w = phys.width as f64 / self.scale;
        let logical_h = phys.height as f64 / self.scale;
        self.last_size = (logical_w, logical_h);

        let chrome_rect = Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(logical_w, CHROME_H).into(),
        };
        let _ = self.chrome.set_bounds(chrome_rect);
        let content = self.content_rect(logical_w, logical_h);
        for t in &self.tabs {
            let _ = t.wv.set_bounds(content);
        }
        let _ = app;
    }
}

// The ipc handler of a tab needs to know WHICH tab sent the message and its
// URL. wry gives us `req.uri()` (the sender document URL) and the webview id
// (container hwnd). We capture the id at creation time via a thread_local
// proxy and compare against wv.id() when routing.

thread_local! {
    static PROXY: std::cell::RefCell<Option<EventLoopProxy<UserEvent>>> =
        const { std::cell::RefCell::new(None) };
}

fn current_proxy() -> EventLoopProxy<UserEvent> {
    PROXY.with(|p| p.borrow().clone().unwrap())
}

fn init_proxy(proxy: &EventLoopProxy<UserEvent>) {
    PROXY.with(|p| *p.borrow_mut() = Some(proxy.clone()));
}

// ---------------------------------------------------------------- messages

/// Commands from the chrome webview (tab strip / toolbar / vault / settings).
fn handle_chrome_msg(
    bw: &mut BrowserWindow,
    app: &Profile,
    proxy: &EventLoopProxy<UserEvent>,
    payload: &str,
) {
    let v: serde_json::Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");

    match cmd {
        // ---- navigation from the omnibox / toolbar ----
        "navigate" => {
            let raw = v.get("v").and_then(|c| c.as_str()).unwrap_or("");
            if raw.trim().is_empty() {
                return;
            }
            let url = match profile::classify_input(raw) {
                profile::Target::Url(u) => u,
                profile::Target::Search(s) => profile::search_url(&app.engine(), &s),
            };
            if let Some(tab) = bw.tabs.get_mut(bw.active) {
                let _ = tab.wv.load_url(&url);
                tab.url = url;
            }
        }
        "back" => {
            if let Some(tab) = bw.tabs.get(bw.active) {
                let _ = tab.wv.go_back();
            }
        }
        "forward" => {
            if let Some(tab) = bw.tabs.get(bw.active) {
                let _ = tab.wv.go_forward();
            }
        }
        "reload" => {
            if let Some(tab) = bw.tabs.get(bw.active) {
                let _ = tab.wv.reload();
            }
        }
        "home" => {
            if let Some(tab) = bw.tabs.get_mut(bw.active) {
                let _ = tab.wv.load_html(&ui::start_page_html(app));
                tab.url = String::new();
                tab.title = String::new();
                let js = format!(
                    "if (window.JarBrowser) JarBrowser.setIdentity({});",
                    app.identity_json()
                );
                eval(&tab.wv, &js);
            }
            bw.sync_tabs(app);
        }

        // ---- tabs ----
        "newtab" => {
            let url = v.get("url").and_then(|c| c.as_str()).map(|s| s.to_string());
            bw.pending_new_tab = Some(url);
        }
        "switchtab" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if idx < bw.tabs.len() {
                bw.active = idx;
                bw.show_active(app);
            }
        }
        "closetab" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            if bw.tabs.len() <= 1 {
                return; // keep at least one tab
            }
            if idx < bw.tabs.len() {
                bw.tabs.remove(idx);
                if bw.active >= bw.tabs.len() {
                    bw.active = bw.tabs.len() - 1;
                }
                bw.show_active(app);
            }
        }
        "focusomni" => {
            eval(&bw.chrome, "if (window.JarChrome) JarChrome.focusOmni();");
        }

        // ---- vault ----
        "vault" => render_vault(bw, app),
        "pwddel" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            app.vault_del(idx);
            render_vault(bw, app);
            toast(&bw.chrome, "Password deleted", true);
        }
        "pwdcopy" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            let vault = app.vault();
            if let Some(e) = vault.get(idx) {
                match vault::decrypt(&e.enc) {
                    Ok(plain) => {
                        // hand to the page's clipboard (execCommand copy)
                        let js = format!(
                            "if (window.JarBrowser) JarBrowser.copyText({});",
                            jstr(&plain)
                        );
                        eval(&bw.chrome, &js);
                    }
                    Err(err) => toast(&bw.chrome, &format!("Decrypt failed: {}", err), false),
                }
            }
        }
        "pwdreveal" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            let vault = app.vault();
            if let Some(e) = vault.get(idx) {
                match vault::decrypt(&e.enc) {
                    Ok(plain) => {
                        let js = format!(
                            "if (window.JarBrowser) JarBrowser.revealPass({}, {});",
                            idx, jstr(&plain)
                        );
                        eval(&bw.chrome, &js);
                    }
                    Err(err) => toast(&bw.chrome, &format!("Decrypt failed: {}", err), false),
                }
            }
        }

        // ---- settings ----
        "settings" => render_settings(bw, app),
        "sitedata" => render_sitedata(bw, app),
        "clearcookies" => {
            // clear cookies on every tab's webview (shared profile)
            for t in &bw.tabs {
                let _ = t.wv.clear_all_browsing_data();
            }
            toast(&bw.chrome, "Browsing data cleared for this browser", true);
            app.log("cleared all browsing data");
        }
        "clearsite" => {
            let host = v.get("host").and_then(|c| c.as_str()).unwrap_or("");
            let mut removed = 0usize;
            for t in &bw.tabs {
                if let Ok(cookies) = t.wv.cookies() {
                    for ck in cookies.iter() {
                        let dom = ck.domain().unwrap_or("").trim_start_matches('.');
                        if dom == host || host.ends_with(&format!(".{}", dom)) {
                            let _ = t.wv.delete_cookie(ck);
                            removed += 1;
                        }
                    }
                }
            }
            toast(
                &bw.chrome,
                &format!("Removed {} cookie(s) for {}", removed, host),
                true,
            );
            app.log(&format!("cleared cookies for {} ({} removed)", host, removed));
            render_sitedata(bw, app);
        }
        "delneversave" => {
            app.never_save_clear();
            toast(&bw.chrome, "Never-save list cleared", true);
            render_settings(bw, app);
        }
        "delsite" => {
            let host = v.get("host").and_then(|c| c.as_str()).unwrap_or("");
            app.site_remove(host);
            render_sitedata(bw, app);
        }
        "engine" => {
            let engine = v.get("engine").and_then(|c| c.as_str()).unwrap_or("google");
            app.set_engine(engine);
            render_settings(bw, app);
        }
        "opendata" => {
            let _ = std::fs::create_dir_all(&app.data_dir);
            selfrep::open_folder(&app.data_dir);
        }

        // ---- panels that live in a TAB: render into the active tab ----
        "panel" => render_manager_in_tab(bw, app),
        "launch" => {
            let name = v.get("name").and_then(|c| c.as_str()).unwrap_or("");
            let _ = proxy.send_event(UserEvent::Launch(name.to_string()));
        }
        "create" => {
            match selfrep::create_new(app) {
                Ok(inst) => {
                    render_manager(bw, app);
                    toast(&bw.chrome, &format!("Created {} — launch it from the list", inst.name), true);
                }
                Err(e) => {
                    toast(&bw.chrome, &format!("Could not create browser: {}", e), false);
                }
            }
        }
        "delete" => {
            let name = v.get("name").and_then(|c| c.as_str()).unwrap_or("");
            match selfrep::delete_instance(app, name) {
                Ok(()) => {
                    render_manager(bw, app);
                    toast(&bw.chrome, &format!("Deleted {} and its data", name), true);
                }
                Err(e) => {
                    toast(&bw.chrome, &e, false);
                }
            }
        }
        "openfolder" => {
            let name = v.get("name").and_then(|c| c.as_str()).unwrap_or("");
            let dir = if name == app.name || name.is_empty() {
                app.data_dir.clone()
            } else {
                app.base_dir.join("profiles").join(name)
            };
            let _ = std::fs::create_dir_all(&dir);
            selfrep::open_folder(&dir);
        }
        _ => {}
    }
}

/// re-render the manager page (works both for the manager window and the
/// in-tab panel)
fn render_manager(bw: &mut BrowserWindow, app: &Profile) {
    if bw.is_manager {
        // manager window: whole webview is the panel
        let instances = selfrep::list_instances(app);
        let html = ui::manager_page_html(app, &instances);
        let _ = bw.chrome.load_html(&html);
        eval(&bw.chrome, &format!(
            "if (window.JarBrowser) JarBrowser.setIdentity({});",
            app.identity_json()
        ));
    } else {
        render_manager_in_tab(bw, app);
    }
}

fn render_vault(bw: &mut BrowserWindow, app: &Profile) {
    let html = ui::vault_page_html(app);
    if let Some(tab) = bw.tabs.get_mut(bw.active) {
        let _ = tab.wv.load_html(&html);
        tab.url = String::new();
        tab.title = "Passwords".into();
        eval(&tab.wv, &format!(
            "if (window.JarBrowser) JarBrowser.setIdentity({});",
            app.identity_json()
        ));
    }
    bw.sync_tabs(app);
}

fn render_settings(bw: &mut BrowserWindow, app: &Profile) {
    let html = ui::settings_page_html(app);
    if let Some(tab) = bw.tabs.get_mut(bw.active) {
        let _ = tab.wv.load_html(&html);
        tab.url = String::new();
        tab.title = "Settings".into();
        eval(&tab.wv, &format!(
            "if (window.JarBrowser) JarBrowser.setIdentity({});",
            app.identity_json()
        ));
    }
    bw.sync_tabs(app);
}

fn render_sitedata(bw: &mut BrowserWindow, app: &Profile) {
    // gather live cookies from the active tab's webview (shared profile)
    let cookies: Vec<(String, String, bool)> = match bw.tabs.get(bw.active) {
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
    };
    let html = ui::sitedata_page_html(app, &cookies);
    if let Some(tab) = bw.tabs.get_mut(bw.active) {
        let _ = tab.wv.load_html(&html);
        tab.url = String::new();
        tab.title = "Site Data".into();
        eval(&tab.wv, &format!(
            "if (window.JarBrowser) JarBrowser.setIdentity({});",
            app.identity_json()
        ));
    }
    bw.sync_tabs(app);
}

fn render_manager_in_tab(bw: &mut BrowserWindow, app: &Profile) {
    let instances = selfrep::list_instances(app);
    let html = ui::manager_page_html(app, &instances);
    if let Some(tab) = bw.tabs.get_mut(bw.active) {
        let _ = tab.wv.load_html(&html);
        tab.url = String::new();
        tab.title = "Control Panel".into();
    }
    bw.sync_tabs(app);
}

fn toast(wv: &WebView, msg: &str, ok: bool) {
    eval(
        wv,
        &format!(
            "if (window.JarBrowser) JarBrowser.toast({}, {});",
            jstr(msg),
            if ok { "true" } else { "false" }
        ),
    );
}

/// Messages from a tab's injected script (password capture, paste, etc.).
fn handle_tab_msg(
    browsers: &mut HashMap<WindowId, BrowserWindow>,
    app: &Profile,
    _proxy: &EventLoopProxy<UserEvent>,
    hwnd: u64,
    payload: &str,
    tab_url: &str,
) {
    let v: serde_json::Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");

    // find the sending window + tab (messages from a tab's own script)
    let (win_id, tab_idx) = match browsers
        .iter()
        .find_map(|(wid, bw)| bw.tab_index_by_hwnd(hwnd).map(|i| (*wid, i)))
    {
        Some(x) => x,
        None => return,
    };
    let bw = browsers.get_mut(&win_id).unwrap();

    // ---- commands that belong to the chrome (start page, internal pages) ----
    match cmd {
        "navigate" => {
            let raw = v.get("v").and_then(|c| c.as_str()).unwrap_or("");
            if !raw.trim().is_empty() {
                let url = match profile::classify_input(raw) {
                    profile::Target::Url(u) => u,
                    profile::Target::Search(s) => profile::search_url(&app.engine(), &s),
                };
                let tab = &mut bw.tabs[tab_idx];
                let _ = tab.wv.load_url(&url);
                tab.url = url;
                bw.sync_tabs(app);
            }
            return;
        }
        "engine" => {
            let engine = v.get("engine").and_then(|c| c.as_str()).unwrap_or("google");
            app.set_engine(engine);
            let _ = bw.tabs[tab_idx].wv.load_html(&ui::start_page_html(app));
            return;
        }
        "vault" | "settings" | "sitedata" | "panel" | "home" | "clearcookies" | "clearsite"
        | "delsite" | "delneversave" | "opendata" | "pwdcopy" | "pwdreveal" | "pwddel" => {
            // re-dispatch through the chrome handler (it renders internal
            // pages into the ACTIVE tab — same tab in practice)
            let payload = payload.to_string();
            handle_chrome_msg(bw, app, _proxy, &payload);
            return;
        }
        _ => {}
    }

    match cmd {
        "pwdcap" => {
            // the injected script caught a (likely) login form submit
            let user = v.get("user").and_then(|c| c.as_str()).unwrap_or("");
            let pass = v.get("pass").and_then(|c| c.as_str()).unwrap_or("");
            let title = v.get("title").and_then(|c| c.as_str()).unwrap_or("");
            let url = if tab_url.is_empty() {
                v.get("url").and_then(|c| c.as_str()).unwrap_or("")
            } else {
                tab_url
            };
            let host = profile::host_of(url);
            if host.is_empty() || pass.is_empty() || app.is_never_save(url) {
                return;
            }
            // check if this is a NEW password or an UPDATE
            let existing = app.vault_match(url);
            let is_update = existing
                .map(|e| vault::decrypt(&e.enc).map(|p| p == pass).unwrap_or(false))
                .unwrap_or(false);
            let js = format!(
                "if (window.JarBrowser) JarBrowser.savePrompt({{ url: {}, host: {}, user: {}, pass: {}, title: {}, update: {} }});",
                jstr(url),
                jstr(&host),
                jstr(user),
                jstr(pass),
                jstr(title),
                if is_update { "true" } else { "false" }
            );
            eval(&bw.tabs[tab_idx].wv, &js);
        }
        "pwdsave" => {
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            let user = v.get("user").and_then(|c| c.as_str()).unwrap_or("");
            let pass = v.get("pass").and_then(|c| c.as_str()).unwrap_or("");
            let title = v.get("title").and_then(|c| c.as_str()).unwrap_or("");
            let host = profile::host_of(url);
            if host.is_empty() || pass.is_empty() {
                return;
            }
            let enc = match vault::encrypt(pass) {
                Ok(e) => e,
                Err(e) => {
                    toast(&bw.chrome, &format!("Could not save: {}", e), false);
                    return;
                }
            };
            let entry = profile::VaultEntry {
                host,
                url: url.to_string(),
                user: user.to_string(),
                enc,
                title: title.to_string(),
                created: now_secs(),
                used: now_secs(),
            };
            app.vault_add(entry);
            app.log(&format!("password saved for {}", url));
            toast(&bw.chrome, "Password saved", true);
        }
        "pwdnever" => {
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            let host = profile::host_of(url);
            app.never_save_add(&host);
            toast(&bw.chrome, "Never save passwords for this site", true);
        }
        "pwdused" => {
            // autofill was used — bump the "last used" timestamp
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            let mut vs = app.vault();
            if let Some(e) = vs.iter_mut().find(|e| e.host == profile::host_of(url)) {
                e.used = now_secs();
            }
            if let Ok(j) = serde_json::to_string_pretty(&vs) {
                let _ = profile::atomic_write(&app.data_dir.join("passwords.json"), j);
            }
        }
        _ => {}
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fatal_dialog(msg: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_OK, MESSAGEBOX_STYLE,
    };
    let wide: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = "JarBrowser".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let style: MESSAGEBOX_STYLE = MB_OK | MB_ICONERROR;
        let _ = MessageBoxW(
            None,
            PCWSTR(wide.as_ptr()),
            PCWSTR(caption.as_ptr()),
            style,
        );
    }
}
