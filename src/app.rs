use crate::{
    storage::{self, Result, Store},
    vault,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Window, WindowBuilder},
};
use uuid::Uuid;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings4;
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW},
        UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    },
};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

#[derive(Clone)]
enum UiEvent {
    Ipc(String),
    Ready,
    Address(String, bool),
    Popup(String),
}

#[derive(Deserialize)]
struct Request {
    action: String,
    id: Option<Uuid>,
    entry_id: Option<Uuid>,
    url: Option<String>,
    site: Option<String>,
    username: Option<String>,
    password: Option<String>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn fatal(error: &str) {
    let text = wide(error);
    let title = wide("JarBrowser");
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn recolor_executable(path: &Path, color: &str) -> Result<()> {
    let rgb = color_rgb(color);
    let ico = include_bytes!("../assets/jar.ico");
    let mut image = ico[22..].to_vec();
    for pixel in image[40..40 + 32 * 32 * 4].chunks_exact_mut(4) {
        if pixel[..3] == [230, 120, 51] {
            pixel[0] = rgb[2];
            pixel[1] = rgb[1];
            pixel[2] = rgb[0];
        }
    }
    let filename = wide(&path.to_string_lossy());
    unsafe {
        let handle = BeginUpdateResourceW(PCWSTR(filename.as_ptr()), false)?;
        let result = UpdateResourceW(
            handle,
            PCWSTR(3usize as *const u16),
            PCWSTR(1usize as *const u16),
            0x0409,
            Some(image.as_ptr() as *const _),
            image.len() as u32,
        );
        if let Err(e) = result {
            let _ = EndUpdateResourceW(handle, true);
            return Err(e.into());
        }
        EndUpdateResourceW(handle, false)?;
    }
    Ok(())
}

fn color_rgb(color: &str) -> [u8; 3] {
    if color.len() == 7 && color.starts_with('#') {
        if let Ok(n) = u32::from_str_radix(&color[1..], 16) {
            return [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        }
    }
    [51, 120, 230]
}

fn icon(color: &str) -> Option<Icon> {
    let mut rgba = include_bytes!("../assets/jar.rgba").to_vec();
    let rgb = color_rgb(color);
    for pixel in rgba.chunks_exact_mut(4) {
        if pixel[..3] == [51, 120, 230] {
            pixel[..3].copy_from_slice(&rgb);
        }
    }
    Icon::from_rgba(rgba, 32, 32).ok()
}

fn secure_root(root: &Path) -> Result<()> {
    let output = Command::new("whoami.exe")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()?;
    if !output.status.success() {
        return Err("Cannot identify the Windows account".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let sid = text
        .split('"')
        .find(|s| s.starts_with("S-1-"))
        .ok_or("Cannot read Windows account SID")?;
    let grant = format!("*{sid}:(OI)(CI)F");
    let output = Command::new("icacls.exe")
        .arg(root)
        .args(["/inheritance:r", "/grant:r", &grant, "*S-1-5-18:(OI)(CI)F"])
        .output()?;
    if !output.status.success() {
        return Err("Cannot secure C:\\JarBrowser. Ensure your Windows account owns the folder. JarBrowser never needs to browse as Administrator.".into());
    }
    Ok(())
}

pub(crate) fn internal_html(html: &str) -> String {
    html.replacen("<head>","<head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; frame-src 'none'\">",1)
}

pub(crate) fn is_internal_url(text: &str) -> bool {
    text == "http://jarui.localhost/"
}

pub(crate) fn internal_builder<'a>(context: &'a mut WebContext, html: &str) -> WebViewBuilder<'a> {
    let content = internal_html(html).into_bytes();
    WebViewBuilder::with_web_context(context)
        .with_custom_protocol("jarui".into(), move |_, request| {
            let is_root = request.uri().path() == "/";
            wry::http::Response::builder()
                .status(if is_root { 200 } else { 404 })
                .header("Content-Type", "text/html; charset=utf-8")
                .header("Cache-Control", "no-store")
                .body(std::borrow::Cow::Owned(if is_root {
                    content.clone()
                } else {
                    Vec::new()
                }))
                .expect("valid internal HTML response")
        })
        .with_url("jarui://localhost/")
        .with_devtools(false)
        .with_navigation_handler(|url| is_internal_url(&url) || url == "about:blank")
        .with_new_window_req_handler(|_| false)
}

fn internal_view(
    window: &Window,
    context: &mut WebContext,
    html: &str,
    proxy: EventLoopProxy<UiEvent>,
    toolbar: bool,
) -> Result<WebView> {
    let load_proxy = proxy.clone();
    let mut builder = internal_builder(context, html)
        .with_ipc_handler(move |request| {
            if is_internal_url(&request.uri().to_string()) && request.body().len() <= 32768 {
                let _ = proxy.send_event(UiEvent::Ipc(request.body().clone()));
            }
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished) && is_internal_url(&url) {
                let _ = load_proxy.send_event(UiEvent::Ready);
            }
        });
    if toolbar {
        builder = builder.with_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(
                window
                    .inner_size()
                    .to_logical::<f64>(window.scale_factor())
                    .width,
                64.0,
            )
            .into(),
        });
    }
    Ok(builder.build_as_child(window)?)
}

fn refresh(view: &WebView, store: &Store, exe_dir: &Path) -> Result<()> {
    let state = json!({"profiles":store.registry()?.profiles,"root":store.root.to_string_lossy(),"exe_dir":exe_dir.to_string_lossy()});
    view.evaluate_script(&format!("window.renderState({state})"))?;
    Ok(())
}

fn status(view: &WebView, text: &str, error: bool) {
    let function = if error { "showError" } else { "showStatus" };
    let _ = view.evaluate_script(&format!("window.{function}({})", json!(text)));
}

fn render_vault(view: &WebView, store: &Store, id: Uuid) -> Result<()> {
    let entries: Vec<_> = vault::read(store, id)?
        .into_iter()
        .map(|e| json!({"id":e.id,"site":e.site,"username":e.username}))
        .collect();
    view.evaluate_script(&format!(
        "window.renderVault({})",
        json!({"profile_id":id,"entries":entries})
    ))?;
    Ok(())
}

fn spawn_browser(store: &Store, id: Uuid, exe: &Path, dir: &Path) -> Result<()> {
    let _lock = store.profile_lock(id)?;
    drop(_lock);
    let path = store.export(id, exe, dir)?;
    Command::new(path).spawn()?;
    Ok(())
}

fn manage(request: Request, view: &WebView, store: &Store, exe: &Path, dir: &Path) -> Result<()> {
    let id = || request.id.ok_or("Select a browser first");
    match request.action.as_str() {
        "create" => {
            let p = store.create(exe, dir)?;
            refresh(view, store, dir)?;
            status(view, &format!("Created {}.exe", p.name), false);
        }
        "open" => {
            spawn_browser(store, id()?, exe, dir)?;
            status(view, "Browser opened", false);
        }
        "export" => {
            let path = store.export(id()?, exe, dir)?;
            status(
                view,
                &format!("Executable ready: {}", path.display()),
                false,
            );
        }
        "delete" => {
            store.delete(id()?, dir)?;
            refresh(view, store, dir)?;
            status(
                view,
                "Browser and its data deleted. Copies elsewhere cannot reopen it.",
                false,
            );
        }
        "reset" => {
            store.reset(id()?)?;
            status(
                view,
                "Cookies, sessions, cache and site storage cleared. Manual password vault kept.",
                false,
            );
        }
        "backup" => {
            let path = store.backup(dir)?;
            status(
                view,
                &format!(
                    "Backup created: {}. Restore only on this Windows account/machine.",
                    path.display()
                ),
                false,
            );
        }
        "vault_list" => render_vault(view, store, id()?)?,
        "vault_save" => {
            let profile = id()?;
            vault::save(
                store,
                profile,
                request.site.unwrap_or_default(),
                request.username.unwrap_or_default(),
                request.password.unwrap_or_default(),
            )?;
            render_vault(view, store, profile)?;
            status(view, "Password encrypted and saved", false);
        }
        "vault_copy" => {
            vault::copy_password(store, id()?, request.entry_id.ok_or("Select a password")?)?;
            status(
                view,
                "Password copied. Clipboard clears after 30 seconds unless changed.",
                false,
            );
        }
        "vault_delete" => {
            let profile = id()?;
            vault::delete(store, profile, request.entry_id.ok_or("Select a password")?)?;
            render_vault(view, store, profile)?;
        }
        _ => return Err("Unknown control panel action".into()),
    }
    Ok(())
}

pub fn run() {
    if let Err(e) = setup() {
        fatal(&format!("{e}\n\nRequires Windows 10/11 x64 and Microsoft Edge WebView2 Runtime. If C:\\JarBrowser cannot be created, grant your normal Windows account access to that folder; do not run browsing as Administrator."));
    }
}

fn setup() -> Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or("Executable directory unavailable")?
        .to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let store = Store::new(PathBuf::from(storage::ROOT))?;
    secure_root(&store.root)?;
    let is_manager = args.iter().any(|a| a == "--manager");
    let id = if is_manager {
        None
    } else {
        storage::executable_id(&exe)?
    };
    let profile = id.map(|id| store.profile(id)).transpose()?;
    let profile_lock = if let Some(id) = id {
        let _reg_lock = store.registry_lock()?;
        store.profile(id)?;
        Some(store.profile_lock(id)?)
    } else {
        None
    };
    let initial_vault = args
        .windows(2)
        .find(|w| w[0] == "--vault")
        .and_then(|w| Uuid::parse_str(&w[1]).ok());
    let event_loop: EventLoop<UiEvent> = EventLoopBuilder::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let title = profile
        .as_ref()
        .map(|p| p.name.as_str())
        .unwrap_or("JarBrowser — Control panel");
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(1060.0, 740.0))
        .with_min_inner_size(LogicalSize::new(800.0, 500.0))
        .with_window_icon(icon(
            profile
                .as_ref()
                .map(|p| p.color.as_str())
                .unwrap_or("#3378e6"),
        ))
        .build(&event_loop)?;
    let ui_directory = store.root.join("ui");
    let mut ui_context = WebContext::new(Some(ui_directory.clone()));
    let ui = internal_view(
        &window,
        &mut ui_context,
        if profile.is_some() {
            include_str!("../ui/toolbar.html")
        } else {
            include_str!("../ui/manager.html")
        },
        proxy.clone(),
        profile.is_some(),
    )?;
    let mut browser_context = profile
        .as_ref()
        .map(|p| WebContext::new(Some(store.profile_dir(p.id).join("webview"))));
    let browser = if let (Some(context), Some(p)) = (&mut browser_context, &profile) {
        let load_proxy = proxy.clone();
        let popup_proxy = proxy.clone();
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        let view = WebViewBuilder::with_web_context(context)
            .with_url("about:blank")
            .with_devtools(false)
            .with_bounds(Rect {
                position: LogicalPosition::new(0.0, 64.0).into(),
                size: LogicalSize::new(size.width, (size.height - 64.0).max(1.0)).into(),
            })
            .with_navigation_handler(|url| {
                url == "about:blank"
                    || url::Url::parse(&url)
                        .map(|u| matches!(u.scheme(), "https" | "http"))
                        .unwrap_or(false)
            })
            .with_new_window_req_handler(move |url| {
                let _ = popup_proxy.send_event(UiEvent::Popup(url));
                false
            })
            .with_download_started_handler(|_, _| false)
            .with_on_page_load_handler(move |event, url| {
                let _ = load_proxy.send_event(UiEvent::Address(
                    url,
                    matches!(event, PageLoadEvent::Finished),
                ));
            })
            .build_as_child(&window)?;
        unsafe {
            let settings = view.controller().CoreWebView2()?.Settings()?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            let settings4: ICoreWebView2Settings4 = settings.cast()?;
            settings4.SetIsPasswordAutosaveEnabled(true)?;
            settings4.SetIsGeneralAutofillEnabled(true)?;
        }
        vault::restore_sessions(&view, &store.profile_dir(p.id).join("sessions.bin"))?;
        let last = fs::read_to_string(store.profile_dir(p.id).join("last-url.txt"))
            .unwrap_or_else(|_| "https://www.google.com/".into());
        view.load_url(&storage::navigation_url(&last)?)?;
        Some(view)
    } else {
        None
    };
    let mut last_snapshot = Instant::now();
    let mut last_refresh = Instant::now();
    let mut vault_shown = false;
    let mut ready = false;
    event_loop.run(move |event, _, control| {
        *control = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(15));
        let _keep_alive = (&ui_context, &browser_context, &profile_lock);
        match event {
            Event::UserEvent(UiEvent::Ready) => {
                ready = true;
                if let Some(p) = &profile {
                    let _ = ui.evaluate_script(&format!("window.setProfile({})", json!(p)));
                    if let Some(b) = &browser {
                        if let Ok(url) = b.url() {
                            let _ =
                                ui.evaluate_script(&format!("window.setAddress({})", json!(url)));
                        }
                    }
                } else {
                    if let Err(e) = refresh(&ui, &store, &dir) {
                        status(&ui, &e.to_string(), true);
                    }
                    if !vault_shown {
                        if let Some(id) = initial_vault {
                            if let Err(e) = render_vault(&ui, &store, id) {
                                status(&ui, &e.to_string(), true);
                            }
                            vault_shown = true;
                        }
                    }
                }
            }
            Event::UserEvent(UiEvent::Ipc(text)) => {
                let result = (|| -> Result<()> {
                    let request: Request = serde_json::from_str(&text)?;
                    if let (Some(b), Some(p)) = (&browser, &profile) {
                        match request.action.as_str() {
                            "navigate" => {
                                b.load_url(&storage::navigation_url(
                                    request.url.as_deref().unwrap_or_default(),
                                )?)?;
                                b.focus()?;
                            }
                            "home" => {
                                b.load_url("https://www.google.com/")?;
                            }
                            "back" => unsafe {
                                b.controller().CoreWebView2()?.GoBack()?;
                            },
                            "forward" => unsafe {
                                b.controller().CoreWebView2()?.GoForward()?;
                            },
                            "reload" => unsafe {
                                b.controller().CoreWebView2()?.Reload()?;
                            },
                            "manager" => {
                                Command::new(&exe).arg("--manager").spawn()?;
                            }
                            "vault" => {
                                Command::new(&exe)
                                    .args(["--manager", "--vault", &p.id.to_string()])
                                    .spawn()?;
                            }
                            _ => return Err("Unknown browser command".into()),
                        }
                    } else {
                        manage(request, &ui, &store, &exe, &dir)?;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    if browser.is_some() {
                        let _ = ui.evaluate_script(&format!(
                            "window.setStatus({})",
                            json!(e.to_string())
                        ));
                    } else {
                        status(&ui, &e.to_string(), true);
                    }
                }
            }
            Event::UserEvent(UiEvent::Popup(url)) => {
                if let Some(b) = &browser {
                    if let Ok(url) = storage::navigation_url(&url) {
                        let _ = b.load_url(&url);
                    }
                }
            }
            Event::UserEvent(UiEvent::Address(url, finished)) => {
                if ready {
                    let _ = ui.evaluate_script(&format!(
                        "window.setAddress({});window.setStatus({})",
                        json!(url),
                        json!(if finished { "" } else { "Loading…" })
                    ));
                }
                if finished && url.starts_with("http") {
                    if let (Some(p), Some(b)) = (&profile, &browser) {
                        let _ = storage::atomic_write(
                            &store.profile_dir(p.id).join("last-url.txt"),
                            url.as_bytes(),
                        );
                        if let Err(e) =
                            vault::save_sessions(b, &store.profile_dir(p.id).join("sessions.bin"))
                        {
                            let _ = ui.evaluate_script(&format!(
                                "window.setStatus({})",
                                json!(format!("Session snapshot failed: {e}"))
                            ));
                        }
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            }
            | Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                let size = window.inner_size().to_logical::<f64>(window.scale_factor());
                let _ = ui.set_bounds(Rect {
                    position: LogicalPosition::new(0.0, 0.0).into(),
                    size: LogicalSize::new(
                        size.width,
                        if browser.is_some() { 64.0 } else { size.height },
                    )
                    .into(),
                });
                if let Some(b) = &browser {
                    let _ = b.set_bounds(Rect {
                        position: LogicalPosition::new(0.0, 64.0).into(),
                        size: LogicalSize::new(size.width, (size.height - 64.0).max(1.0)).into(),
                    });
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if let (Some(p), Some(b)) = (&profile, &browser) {
                    if let Err(e) =
                        vault::save_sessions(b, &store.profile_dir(p.id).join("sessions.bin"))
                    {
                        fatal(&format!("Could not save session cookies: {e}"));
                    }
                }
                *control = ControlFlow::Exit;
            }
            Event::MainEventsCleared => {
                if last_snapshot.elapsed() > Duration::from_secs(60) {
                    if let (Some(p), Some(b)) = (&profile, &browser) {
                        if let Err(e) =
                            vault::save_sessions(b, &store.profile_dir(p.id).join("sessions.bin"))
                        {
                            let _ = ui.evaluate_script(&format!(
                                "window.setStatus({})",
                                json!(format!("Session snapshot failed: {e}"))
                            ));
                        }
                    }
                    last_snapshot = Instant::now();
                }
                if browser.is_none() && ready && last_refresh.elapsed() > Duration::from_secs(15) {
                    if let Err(e) = refresh(&ui, &store, &dir) {
                        status(&ui, &e.to_string(), true);
                    }
                    last_refresh = Instant::now();
                }
            }
            _ => {}
        }
    });
}
