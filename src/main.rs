//! JarBrowser — a tiny multi-profile search & session browser for Windows.
//!
//! One exe = one browser. Data lives in `C:\JarBrowser\profiles\<exe name>`
//! (cookies, sessions, passwords, config). "Create new browser" copies the exe
//! to a new random name; the copy is a fully isolated browser. The exe never
//! expires and works from any folder.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod loader;
mod profile;
mod selfrep;
mod ui;

use std::arch::global_asm;

// Trampolines for the five WebView2Loader.dll imports. The real addresses are
// filled at runtime by `loader::init` (DLL extracted from this very exe into
// C:\JarBrowser\bin and LoadLibrary'd from there). This is what makes the exe
// fully standalone: no external WebView2Loader.dll needed next to it.
global_asm!(
    r#"
.intel_syntax noprefix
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

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use wry::{WebContext, WebView, WebViewBuilder, http::Request};

#[derive(Debug)]
enum UserEvent {
    /// ipc message from a webview
    Msg(WindowId, String),
    /// open a new window (optionally with a URL)
    NewWindow(Option<String>),
    /// document title changed
    SetTitle(WindowId, String),
}

fn main() {
    let app = profile::Profile::init();

    // Boot the embedded WebView2 loader BEFORE creating any webview.
    if let Err(e) = loader::init(&app.base_dir.join("bin")) {
        let msg = format!(
            "JarBrowser: خطا در آماده‌سازی WebView2\n{}\n\nاگر WebView2 Runtime نصب نیست از این آدرس نصب کن:\nhttps://developer.microsoft.com/microsoft-edge/webview2/",
            e
        );
        fatal_dialog(&msg);
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut web_context = WebContext::new(Some(app.wv2_dir.clone()));
    let mut views: HashMap<WindowId, (Window, WebView)> = HashMap::new();

    {
        let (w, v) = make_window(&event_loop, &mut web_context, &proxy, &app, None);
        views.insert(w.id(), (w, v));
    }

    event_loop.run(move |event, event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Msg(id, payload)) => {
                if let Some((_, wv)) = views.get(&id) {
                    handle_msg(wv, &app, &proxy, &payload);
                }
            }
            Event::UserEvent(UserEvent::NewWindow(url)) => {
                let (w, v) = make_window(event_loop, &mut web_context, &proxy, &app, url);
                views.insert(w.id(), (w, v));
            }
            Event::UserEvent(UserEvent::SetTitle(id, title)) => {
                if let Some((w, _)) = views.get(&id) {
                    w.set_title(&format!("{} — {}", title, app.name));
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                views.remove(&window_id);
                if views.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => (),
        }
    });
}

fn window_icon(p: &profile::Profile) -> Option<Icon> {
    let rgba = p.window_icon_rgba();
    Icon::from_rgba(rgba, 32, 32).ok()
}

fn make_window(
    event_loop: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    app: &profile::Profile,
    url: Option<String>,
) -> (Window, WebView) {
    let window = WindowBuilder::new()
        .with_title(format!("{} — JarBrowser", app.name))
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(480.0, 360.0))
        .with_window_icon(window_icon(app))
        .build(event_loop)
        .expect("failed to create window");

    let win_id = window.id();
    let proxy_ipc = proxy.clone();
    let proxy_title = proxy.clone();
    let proxy_popup = proxy.clone();

    let mut builder = WebViewBuilder::new_with_web_context(ctx)
        .with_initialization_script(ui::USER_JS)
        .with_ipc_handler(move |req: Request<String>| {
            let _ = proxy_ipc.send_event(UserEvent::Msg(win_id, req.body().to_string()));
        })
        .with_navigation_handler(|_uri| true)
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(UserEvent::SetTitle(win_id, title));
        })
        .with_new_window_req_handler(move |uri, _features| {
            // popups / target=_blank -> our own new window
            let _ = proxy_popup.send_event(UserEvent::NewWindow(Some(uri)));
            wry::NewWindowResponse::Deny
        })
        .with_clipboard(true)
        .with_devtools(false);

    builder = match url {
        Some(u) => builder.with_url(u),
        None => builder.with_html(ui::start_page_full(app)),
    };

    let webview = builder.build(&window).expect("failed to create webview");

    // tell the page who it is (name / color), then draw the pill
    let _ = webview.evaluate_script(&format!(
        "JarBrowser.setIdentity({});",
        app.identity_json()
    ));

    (window, webview)
}

fn jstr(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn eval(wv: &WebView, js: &str) {
    let _ = wv.evaluate_script(js);
}

fn render_start(wv: &WebView, app: &profile::Profile) {
    eval(
        wv,
        &format!(
            "JarBrowser.renderPage({}, {}, {});",
            jstr(&ui::start_body(app)),
            jstr(&ui::page_css(app)),
            jstr(&app.name)
        ),
    );
}

fn render_panel(wv: &WebView, app: &profile::Profile) {
    let instances = selfrep::list_instances(app);
    eval(
        wv,
        &format!(
            "JarBrowser.renderPage({}, {}, 'کنترل پنل JarBrowser');",
            jstr(&ui::panel_body(app, &instances)),
            jstr(&ui::page_css(app))
        ),
    );
}

fn render_vault(wv: &WebView, app: &profile::Profile) {
    eval(
        wv,
        &format!(
            "JarBrowser.renderPage({}, {}, 'گذرواژه‌ها');",
            jstr(&ui::vault_body(app)),
            jstr(&ui::page_css(app))
        ),
    );
}

fn toast(wv: &WebView, msg: &str, ok: bool) {
    eval(
        wv,
        &format!(
            "JarBrowser.toast({}, {});",
            jstr(msg),
            if ok { "true" } else { "false" }
        ),
    );
}

fn handle_msg(
    wv: &WebView,
    app: &profile::Profile,
    proxy: &EventLoopProxy<UserEvent>,
    payload: &str,
) {
    let v: serde_json::Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");

    match cmd {
        "search" => {
            let q = v.get("q").and_then(|c| c.as_str()).unwrap_or("");
            let engine = v.get("engine").and_then(|c| c.as_str()).unwrap_or("google");
            if q.trim().is_empty() {
                return;
            }
            let url = match profile::classify_input(q) {
                profile::Target::Url(u) => u,
                profile::Target::Search(s) => profile::search_url(engine, &s),
            };
            app.log(&format!("search: {}", url));
            let _ = wv.load_url(&url);
        }
        "addr" | "navigate" => {
            let raw = v
                .get(if cmd == "addr" { "v" } else { "url" })
                .and_then(|c| c.as_str())
                .unwrap_or("");
            if raw.trim().is_empty() {
                return;
            }
            let url = match profile::classify_input(raw) {
                profile::Target::Url(u) => u,
                profile::Target::Search(s) => profile::search_url(&app.engine(), &s),
            };
            let _ = wv.load_url(&url);
        }
        "home" => render_start(wv, app),
        "panel" => render_panel(wv, app),
        "vault" => render_vault(wv, app),
        "back" => eval(wv, "history.back();"),
        "forward" => eval(wv, "history.forward();"),
        "reload" => eval(wv, "location.reload();"),
        "newwindow" => {
            let _ = proxy.send_event(UserEvent::NewWindow(None));
        }
        "engine" => {
            let engine = v.get("engine").and_then(|c| c.as_str()).unwrap_or("google");
            app.set_engine(engine);
            render_start(wv, app);
        }
        "pageready" => {
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            if let Some(entry) = app.vault_match(url) {
                eval(
                    wv,
                    &format!(
                        "JarBrowser.autofill({}, {});",
                        jstr(&entry.user),
                        jstr(&entry.pass)
                    ),
                );
            }
        }
        "pwdcap" => {
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            let user = v.get("user").and_then(|c| c.as_str()).unwrap_or("");
            let pass = v.get("pass").and_then(|c| c.as_str()).unwrap_or("");
            let title = v.get("title").and_then(|c| c.as_str()).unwrap_or("");
            let host = profile::host_of(url);
            if host.is_empty() || pass.is_empty() {
                return;
            }
            eval(
                wv,
                &format!(
                    "JarBrowser.savePrompt({{ url: {}, host: {}, user: {}, pass: {}, title: {} }});",
                    jstr(url),
                    jstr(&host),
                    jstr(user),
                    jstr(pass),
                    jstr(title)
                ),
            );
        }
        "pwdsave" => {
            let url = v.get("url").and_then(|c| c.as_str()).unwrap_or("");
            let user = v.get("user").and_then(|c| c.as_str()).unwrap_or("");
            let pass = v.get("pass").and_then(|c| c.as_str()).unwrap_or("");
            let title = v.get("title").and_then(|c| c.as_str()).unwrap_or("");
            let host = profile::host_of(url);
            let entry = profile::VaultEntry {
                host,
                url: url.to_string(),
                user: user.to_string(),
                pass: pass.to_string(),
                title: title.to_string(),
                created: now_secs(),
            };
            app.vault_add(entry);
            app.log(&format!("password saved for {}", url));
            toast(wv, "گذرواژه ذخیره شد", true);
        }
        "pwddel" => {
            let idx = v.get("idx").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
            app.vault_del(idx);
            render_vault(wv, app);
            toast(wv, "گذرواژه حذف شد", true);
        }
        "create" => match selfrep::create_new(app) {
            Ok(inst) => {
                render_panel(wv, app);
                toast(
                    wv,
                    &format!("مرورگر {} ساخته شد — از کنترل پنل اجرایش کن", inst.name),
                    true,
                );
            }
            Err(e) => {
                toast(wv, &format!("خطا در ساخت مرورگر: {}", e), false);
            }
        },
        "launch" => {
            let name = v.get("name").and_then(|c| c.as_str()).unwrap_or("");
            let exe = app.exe_dir.join(format!("{}.exe", name));
            if exe.exists() {
                match Command::new(&exe).spawn() {
                    Ok(_) => toast(wv, &format!("{} اجرا شد", name), true),
                    Err(e) => toast(wv, &format!("اجرا ناموفق: {}", e), false),
                }
            } else {
                toast(wv, "فایل اجرایی پیدا نشد", false);
            }
        }
        "delete" => {
            let name = v.get("name").and_then(|c| c.as_str()).unwrap_or("");
            match selfrep::delete_instance(app, name) {
                Ok(()) => {
                    render_panel(wv, app);
                    toast(wv, &format!("مرورگر {} و داده‌هایش حذف شد", name), true);
                }
                Err(e) => toast(wv, &e, false),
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

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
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
