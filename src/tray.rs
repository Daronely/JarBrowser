//! System tray (Windows only): closing the launcher hides it instead of
//! quitting, and the icon brings it back.
//!
//! Linux/BSD keep the old behaviour (closing the last window quits) — a tray
//! there needs a StatusNotifierItem host, which is not something we want to
//! grow a dependency for.

use crate::UserEvent;
use tao::event_loop::EventLoopProxy;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

pub const ID_SHOW: &str = "jarb-tray-show";
pub const ID_QUIT: &str = "jarb-tray-quit";

/// Build the tray icon and route its events into the app's event loop.
///
/// The icon is deliberately leaked: it must live for the whole process, and
/// `TrayIcon` is not `Sync`, so a `static` would not do. Returns `false` when
/// the tray could not be created — the caller then keeps "close = quit".
pub fn install(proxy: EventLoopProxy<UserEvent>, rgba: Vec<u8>, size: u32) -> bool {
    let show = MenuItem::with_id(ID_SHOW, "Show JarBrowser", true, None);
    let quit = MenuItem::with_id(ID_QUIT, "Quit JarBrowser", true, None);
    let Ok(menu) = Menu::with_items(&[&show, &PredefinedMenuItem::separator(), &quit]) else {
        return false;
    };
    let Ok(icon) = Icon::from_rgba(rgba, size, size) else {
        return false;
    };
    let Ok(tray) = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("JarBrowser")
        .with_menu(Box::new(menu))
        // a left click should just show the window; the menu is for right click
        .with_menu_on_left_click(false)
        .build()
    else {
        return false;
    };

    let p1 = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |ev| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            let _ = p1.send_event(UserEvent::TrayShow);
        }
    }));

    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev| {
        let _ = proxy.send_event(if ev.id.0 == ID_SHOW {
            UserEvent::TrayShow
        } else {
            UserEvent::TrayQuit
        });
    })));

    // keep it alive for the process lifetime
    Box::leak(Box::new(tray));
    true
}
