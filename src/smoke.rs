#![cfg(windows)]

use crate::storage::Result;
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{self, Command},
    thread,
    time::{Duration, Instant},
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
use windows::core::Interface;
use wry::{PageLoadEvent, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

pub fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    let report = args
        .get(2)
        .map(PathBuf::from)
        .ok_or("--self-test requires an absolute report path")?;
    if !report.is_absolute() {
        return Err("--self-test report path must be absolute".into());
    }
    if let Some(parent) = report.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&report, "RUNNING: real Windows WebView2 smoke test\n")?;
    for name in [
        "WEBVIEW2_USER_DATA_FOLDER",
        "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    ] {
        if std::env::var_os(name).is_some_and(|value| !value.is_empty()) {
            finish(
                &report,
                false,
                &format!("Remove {name}: WebView2 overrides invalidate this test"),
            );
        }
    }
    let result = if args.get(3).and_then(|s| s.to_str()) == Some("--smoke-worker") {
        (|| -> Result<()> {
            let phase = args
                .get(4)
                .and_then(|s| s.to_str())
                .ok_or("Missing worker phase")?;
            if !matches!(phase, "seed" | "restart") {
                return Err("Invalid worker phase".into());
            }
            let root = args
                .get(5)
                .map(PathBuf::from)
                .ok_or("Missing worker directory")?;
            let origin = args
                .get(6)
                .and_then(|s| s.to_str())
                .ok_or("Missing worker origin")?;
            worker(&report, &root, origin, phase == "restart")
        })()
    } else {
        coordinator(&report)
    };
    match result {
        Ok(()) => finish(&report, true, "All real-runtime checks passed"),
        Err(error) => finish(&report, false, &error.to_string()),
    }
}

fn finish(report: &Path, success: bool, message: &str) -> ! {
    let previous = fs::read_to_string(report).unwrap_or_default();
    let text = format!(
        "{previous}{}: {message}\n",
        if success { "PASS" } else { "FAIL" }
    );
    let written = fs::write(report, &text).is_ok();
    eprintln!("{text}");
    process::exit(if success && written { 0 } else { 1 });
}

fn note(report: &Path, message: &str) -> Result<()> {
    let mut file = fs::OpenOptions::new().append(true).open(report)?;
    writeln!(file, "{message}")?;
    Ok(())
}

fn coordinator(report: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(60);
    let root = std::env::temp_dir().join(format!("jarbrowser-smoke-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&root)?;
    note(
        report,
        &format!("Temporary profiles only: {}", root.display()),
    )?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let origin = format!("http://{}", listener.local_addr()?);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = serve(stream);
            });
        }
    });
    let result = (|| -> Result<()> {
        let store = crate::storage::Store::new(root.join("data"))?;
        let profile = store.create(&std::env::current_exe()?, &root)?;
        let clone = root.join(format!("{}.exe", profile.name));
        if crate::storage::executable_id(&clone)? != Some(profile.id) {
            return Err("Generated real EXE clone has an invalid UUID trailer".into());
        }
        let bytes = fs::read(&clone)?;
        if !bytes.starts_with(b"MZ")
            || bytes.len() < 32
            || &bytes[bytes.len() - 32..bytes.len() - 16] != profile.id.as_bytes()
            || &bytes[bytes.len() - 16..] != b"JARBROWSER-ID-v1"
        {
            return Err(
                "Generated clone is not a PE executable with the expected 32-byte identity trailer"
                    .into(),
            );
        }
        let renamed = root.join("renamed-smoke-clone.exe");
        fs::rename(&clone, &renamed)?;
        if crate::storage::executable_id(&renamed)? != Some(profile.id) {
            return Err("Real EXE clone identity changed after rename".into());
        }
        note(report, &format!("Real EXE clone: Store::create completed PE icon update; 32-byte UUID trailer and rename identity verified ({}) ; clone never launched", profile.id))?;
        for phase in ["seed", "restart"] {
            let child_report = root.join(format!("{phase}.txt"));
            let mut child = Command::new(std::env::current_exe()?)
                .arg("--self-test")
                .arg(&child_report)
                .arg("--smoke-worker")
                .arg(phase)
                .arg(&root)
                .arg(&origin)
                .spawn()?;
            let status = loop {
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                if Instant::now() >= deadline {
                    let details = fs::read_to_string(&child_report)
                        .unwrap_or_else(|error| format!("Cannot read worker report: {error}"));
                    note(
                        report,
                        &format!("--- timed out {phase} worker ---\n{details}"),
                    )?;
                    let _ = Command::new("taskkill.exe")
                        .args(["/PID", &child.id().to_string(), "/T", "/F"])
                        .status();
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("60-second timeout during {phase}").into());
                }
                thread::sleep(Duration::from_millis(100));
            };
            let details = fs::read_to_string(&child_report)
                .unwrap_or_else(|e| format!("Missing worker report: {e}\n"));
            note(report, &format!("--- {phase} process ---\n{details}"))?;
            if !status.success() || !details.lines().any(|line| line.starts_with("PASS:")) {
                return Err(format!("{phase} process failed ({status})").into());
            }
        }
        Ok(())
    })();
    let mut cleaned = false;
    for _ in 0..20 {
        if fs::remove_dir_all(&root).is_ok() {
            cleaned = true;
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if !cleaned {
        note(
            report,
            "WARNING: WebView2 still holds temporary files; temporary directory retained",
        )?;
    }
    result
}

fn serve(mut stream: TcpStream) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut request = Vec::new();
    let mut buffer = [0; 2048];
    while !request.windows(4).any(|s| s == b"\r\n\r\n") {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            return Err("Incomplete HTTP request".into());
        }
        request.extend_from_slice(&buffer[..count]);
        if request.len() > 32768 {
            return Err("Oversized HTTP request".into());
        }
    }
    let request = String::from_utf8(request)?;
    let route = request
        .lines()
        .next()
        .and_then(|s| s.split_whitespace().nth(1))
        .unwrap_or("");
    let cookies = request
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(":")?;
            name.eq_ignore_ascii_case("cookie")
                .then(|| value.trim().to_owned())
        })
        .unwrap_or_default();
    let (status, header, script) = match route {
        "/seed/A" => (
            "200 OK",
            "Set-Cookie: jar_session=A; Path=/; HttpOnly; SameSite=Lax\r\n",
            "localStorage.setItem(\"account\",\"A\");",
        ),
        "/seed/B" => (
            "200 OK",
            "Set-Cookie: jar_session=B; Path=/; HttpOnly; SameSite=Lax\r\n",
            "localStorage.setItem(\"account\",\"B\");",
        ),
        "/check" => ("200 OK", "", ""),
        _ => ("404 Not Found", "", ""),
    };
    let body = format!("<!doctype html><meta charset=utf-8><title>JarBrowser real-runtime smoke</title><h1>WebView2 profile self-test</h1><script>{script}window.serverCookie={};</script>", serde_json::to_string(&cookies)?);
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n{header}Content-Length: {}\r\n\r\n{body}", body.len())?;
    Ok(())
}

#[derive(Debug)]
enum Signal {
    Loaded(usize),
    Script(usize, String),
    UiLoaded,
    UiMessage(String, String),
    UiEvaluation(String),
    UiNavigation(String),
}

fn cookie_check(view: &WebView, origin: &str, account: &str) -> Result<()> {
    let cookies = view.cookies_for_url(&format!("{origin}/check"))?;
    if cookies.len() != 1 {
        return Err(format!(
            "Profile {account}: expected exactly one cookie, got {}",
            cookies.len()
        )
        .into());
    }
    let cookie = &cookies[0];
    if cookie.name() != "jar_session"
        || cookie.value() != account
        || cookie.http_only() != Some(true)
        || cookie.expires_datetime().is_some()
        || cookie.path() != Some("/")
    {
        return Err(format!(
            "Profile {account}: cookie value, HttpOnly, path or session lifetime is incorrect"
        )
        .into());
    }
    Ok(())
}

fn worker(report: &Path, root: &Path, origin: &str, restart: bool) -> Result<()> {
    let timeout_report = report.to_path_buf();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(60));
        finish(
            &timeout_report,
            false,
            "60-second native event-loop timeout",
        );
    });
    let event_loop = EventLoopBuilder::<Signal>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let mut contexts = Vec::new();
    let mut windows = Vec::new();
    let mut views = Vec::new();
    for (index, account) in ["A", "B"].iter().enumerate() {
        let path = root.join(account).join("webview");
        fs::create_dir_all(&path)?;
        let mut context = WebContext::new(Some(path));
        let window = WindowBuilder::new()
            .with_title(format!(
                "JarBrowser smoke {account} / {}",
                if restart { "restart" } else { "seed" }
            ))
            .with_inner_size(tao::dpi::LogicalSize::new(640.0, 400.0))
            .build(&event_loop)?;
        let expected = if restart {
            format!("{origin}/check")
        } else {
            format!("{origin}/seed/{account}")
        };
        let loaded_proxy = proxy.clone();
        let view = WebViewBuilder::with_web_context(&mut context)
            .with_on_page_load_handler(move |event, url| {
                if matches!(event, PageLoadEvent::Finished) && url == expected {
                    let _ = loaded_proxy.send_event(Signal::Loaded(index));
                }
            })
            .build_as_child(&window)?;
        if restart {
            if !view.cookies_for_url(&format!("{origin}/check"))?.is_empty() {
                return Err(format!("Profile {account}: cleared cookie reappeared before restore; test cannot prove snapshot restore").into());
            }
            let snapshot = root.join(account).join("sessions.dpapi");
            if !snapshot.is_file() {
                return Err(format!("Profile {account}: session snapshot missing").into());
            }
            crate::vault::restore_sessions(&view, &snapshot)?;
            cookie_check(&view, origin, account)?;
            note(report, &format!("Profile {account}: cookie absent before restore, restored from DPAPI before navigation"))?;
        }
        contexts.push(context);
        windows.push(window);
        views.push(view);
    }
    for (index, account) in ["A", "B"].iter().enumerate() {
        views[index].load_url(&if restart {
            format!("{origin}/check")
        } else {
            format!("{origin}/seed/{account}")
        })?;
    }
    let mut ui_context = WebContext::new(Some(root.join("ui-check")));
    note(report, "Creating real control-panel WebView")?;
    let ui_window = WindowBuilder::new()
        .with_title("JarBrowser native control-panel IPC test")
        .build(&event_loop)?;
    let ui_load_proxy = proxy.clone();
    let ui_ipc_proxy = proxy.clone();
    let ui_nav_proxy = proxy.clone();
    let ui = crate::app::internal_builder(&mut ui_context, include_str!("../ui/manager.html"))
        .with_navigation_handler(move |url| {
            let allowed = crate::app::is_internal_url(&url) || url == "about:blank";
            let _ = ui_nav_proxy.send_event(Signal::UiNavigation(url));
            allowed
        })
        .with_new_window_req_handler(|_| false)
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished) && crate::app::is_internal_url(&url) {
                let _ = ui_load_proxy.send_event(Signal::UiLoaded);
            }
        })
        .with_ipc_handler(move |request| {
            let _ = ui_ipc_proxy.send_event(Signal::UiMessage(
                request.uri().to_string(),
                request.body().clone(),
            ));
        })
        .build_as_child(&ui_window)?;
    note(
        report,
        "Control-panel WebView created; starting native event loop",
    )?;
    let report = report.to_path_buf();
    let root = root.to_path_buf();
    let origin = origin.to_owned();
    let mut requested = [false; 2];
    let mut verified = [false; 2];
    let mut ui_verified = false;
    let mut finish_at = None;
    event_loop.run(move |event, _, control_flow| {
        let _keep_ui_alive = (&ui_window, &ui_context);
        *control_flow = finish_at.map(ControlFlow::WaitUntil).unwrap_or(ControlFlow::Wait);
        let result = (|| -> Result<()> {
            match event {
                Event::UserEvent(Signal::UiNavigation(url)) => {
                    note(&report, &format!("Control-panel NavigationStarting URI: {url:?}"))?;
                }
                Event::UserEvent(Signal::UiLoaded) => {
                    note(&report, "Control-panel NavigationCompleted received")?;
                    let callback_proxy = proxy.clone();
                    ui.evaluate_script_with_callback("(()=>{try{window.renderState({profiles:[],root:'C:\\\\JarBrowser',exe_dir:'native-smoke'});document.getElementById('createButton').click();document.getElementById('createForm').requestSubmit();return {ok:true,ipc:typeof window.ipc};}catch(error){return {error:String(error),stack:error.stack};}})()", move |result| {let _=callback_proxy.send_event(Signal::UiEvaluation(result));})?;
                }
                Event::UserEvent(Signal::UiEvaluation(result)) => {
                    note(&report, &format!("Control-panel JavaScript result: {result}"))?;
                    let value: serde_json::Value = serde_json::from_str(&result)?;
                    if value["ok"] != true || value["ipc"] != "object" {
                        return Err(format!("Control-panel JavaScript failed: {result}").into());
                    }
                }
                Event::UserEvent(Signal::UiMessage(origin, message)) => {
                    let action: serde_json::Value = serde_json::from_str(&message)?;
                    if !crate::app::is_internal_url(&origin) || action["action"] != "create" || action.as_object().map(|o|o.len()) != Some(1) {
                        return Err(format!("Native control-panel IPC failed: {origin}, {message}").into());
                    }
                    ui_verified = true;
                    note(&report, "Native control panel: actual manager HTML rendered under CSP; create form sent {action:create} from isolated internal origin")?;
                    if verified.iter().all(|v|*v) {
                        finish_at = Some(Instant::now() + Duration::from_secs(2));
                        *control_flow = ControlFlow::WaitUntil(finish_at.unwrap());
                    }
                }
                Event::UserEvent(Signal::Loaded(index)) if !requested[index] => {
                    requested[index] = true;
                    let script_proxy = proxy.clone();
                    views[index].evaluate_script_with_callback(
                        "(()=>{try{return {account:localStorage.getItem(\"account\"),visible:document.cookie,server:window.serverCookie};}catch(e){return {error:String(e)};}})()",
                        move |value| { let _ = script_proxy.send_event(Signal::Script(index, value)); },
                    )?;
                }
                Event::UserEvent(Signal::Script(index, value)) if !verified[index] => {
                    let account = ["A", "B"][index];
                    let data: serde_json::Value = serde_json::from_str(&value)?;
                    if data["account"].as_str() != Some(account) || data["visible"].as_str() != Some("") {
                        return Err(format!("Profile {account}: localStorage isolation/persistence or HttpOnly visibility failed: {data}").into());
                    }
                    if restart && data["server"].as_str() != Some(&format!("jar_session={account}")) {
                        return Err(format!("Profile {account}: /check did not receive the restored session cookie: {data}").into());
                    }
                    cookie_check(&views[index], &origin, account)?;
                    verified[index] = true;
                    note(&report, &format!("Profile {account}: actual JavaScript localStorage={account}; HttpOnly hidden; cookies_for_url={account}{}", if restart { "; /check received restored cookie" } else { "" }))?;
                    if verified.iter().all(|v| *v) {
                        for (i, account) in ["A", "B"].iter().enumerate() {
                            cookie_check(&views[i], &origin, account)?;
                            if !restart {
                                let snapshot = root.join(account).join("sessions.dpapi");
                                crate::vault::save_sessions(&views[i], &snapshot)?;
                                let encrypted = fs::read(&snapshot)?;
                                let plaintext = crate::vault::unprotect(&encrypted)?;
                                let saved: serde_json::Value = serde_json::from_slice(&plaintext)?;
                                if encrypted == plaintext || saved.as_array().map(Vec::len) != Some(1)
                                    || saved[0]["name"].as_str() != Some("jar_session")
                                    || saved[0]["value"].as_str() != Some(*account)
                                { return Err(format!("Profile {account}: invalid DPAPI snapshot").into()); }
                                unsafe {
                                    let manager = views[i].controller().CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
                                    manager.DeleteAllCookies()?;
                                }
                                note(&report, &format!("Profile {account}: DPAPI snapshot verified; asynchronous live-cookie deletion requested"))?;
                            }
                        }
                        note(&report, "Both independent contexts verified at the same origin")?;
                        if ui_verified {
                            finish_at = Some(Instant::now() + Duration::from_secs(2));
                            *control_flow = ControlFlow::WaitUntil(finish_at.unwrap());
                        }
                    }
                }
                Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                    return Err("Smoke-test window was closed before completion".into());
                }
                Event::MainEventsCleared if finish_at.is_some_and(|deadline| Instant::now() >= deadline) => {
                    if !restart {
                        for (index, account) in ["A", "B"].iter().enumerate() {
                            if !views[index].cookies_for_url(&format!("{origin}/check"))?.is_empty() {
                                return Err(format!("Profile {account}: live cookie deletion failed after event-loop drain").into());
                            }
                        }
                        note(&report, "Both live cookie stores are empty before fresh-process restoration")?;
                    }
                    views.clear();
                    contexts.clear();
                    windows.clear();
                    finish(&report, true, if restart { "Fresh-process restart verified for A and B" } else { "Seed process saved and cleared sessions; views and contexts dropped" });
                }
                _ => {}
            }
            Ok(())
        })();
        if let Err(error) = result { finish(&report, false, &error.to_string()); }
    })
}
