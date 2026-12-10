//! Hunch's icon in the notification area: search, open, pause indexing, settings, quit.
//! Closing the window keeps Hunch running here, so the shortcut and the folder
//! watcher keep working.

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

/// The Pause/Resume item, relabelled as indexing is paused and resumed.
struct PauseItem(Mutex<Option<MenuItem<Wry>>>);

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let search = MenuItem::with_id(app, "search", "Search", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Hunch", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause indexing", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Hunch", true, None::<&str>)?;
    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &search,
            &open,
            &separator()?,
            &pause,
            &settings,
            &separator()?,
            &quit,
        ],
    )?;
    app.manage(PauseItem(Mutex::new(Some(pause))));

    let mut tray = TrayIconBuilder::with_id("hunch")
        .tooltip("Hunch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "search" => crate::show_spotlight(app),
            "open" => show_main(app),
            "pause" => {
                let paused = !crate::indexer::PAUSED.load(std::sync::atomic::Ordering::SeqCst);
                crate::indexer::PAUSED.store(paused, std::sync::atomic::Ordering::SeqCst);
                crate::announce_index_state(app);
            }
            "settings" => {
                show_main(app);
                let _ = app.emit("open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    if let Some(item) = app.try_state::<PauseItem>() {
        if let Some(item) = item.0.lock().ok().and_then(|i| i.clone()) {
            let _ = item.set_text(if paused {
                "Resume indexing"
            } else {
                "Pause indexing"
            });
        }
    }
    if let Some(tray) = app.tray_by_id("hunch") {
        let _ = tray.set_tooltip(Some(if paused {
            "Hunch: indexing paused"
        } else {
            "Hunch"
        }));
    }
}
