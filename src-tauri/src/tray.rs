//! 托盘图标与菜单。BAX 常驻托盘，关掉主窗口不退出。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::app::{AppState, reveal_in_explorer, show_main_window};
use crate::overlay;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let main = MenuItem::with_id(app, "main", "打开主窗口", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "显示 / 隐藏悬浮窗", true, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", "锁定 / 解锁悬浮窗", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "refresh", "刷新玩家资料", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let diag = MenuItem::with_id(app, "diag", "打开诊断日志目录", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 BAX", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&main, &toggle, &lock, &refresh, &separator, &diag, &quit],
    )?;

    let mut builder = TrayIconBuilder::with_id("bax")
        .tooltip("BAX")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "main" => show_main_window(app),
            "toggle" => overlay::toggle_visible(app, "托盘"),
            "lock" => overlay::toggle_locked(app, "托盘"),
            "refresh" => {
                tracing::info!(via = %"托盘", "刷新玩家资料");
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = app.state::<AppState>().engine.refresh_players().await;
                });
            }
            "diag" => {
                if let Some(dir) = app.state::<AppState>().diag.dir()
                    && let Err(err) = reveal_in_explorer(dir, false)
                {
                    tracing::warn!(error = %err, "无法打开诊断日志目录");
                }
            }
            "quit" => {
                tracing::info!("从托盘退出");
                crate::updater::quit(app);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    app.manage(menu);
    builder.build(app)?;
    Ok(())
}

/// The WebView resolves the persisted preference and the OS language list.
#[tauri::command]
pub fn set_native_language(app: AppHandle, english: bool) -> Result<(), String> {
    let menu = app.state::<Menu<tauri::Wry>>();
    for (id, chinese, translation) in [
        ("main", "打开主窗口", "Open main window"),
        ("toggle", "显示 / 隐藏悬浮窗", "Show / hide overlay"),
        ("lock", "锁定 / 解锁悬浮窗", "Lock / unlock overlay"),
        ("refresh", "刷新玩家资料", "Refresh player profiles"),
        ("diag", "打开诊断日志目录", "Open diagnostic log folder"),
        ("quit", "退出 BAX", "Quit BAX"),
    ] {
        if let Some(item) = menu.get(id).and_then(|item| item.as_menuitem().cloned()) {
            item.set_text(if english { translation } else { chinese })
                .map_err(|e| e.to_string())?;
        }
    }
    if let Some(window) = app.get_webview_window("overlay") {
        window
            .set_title(if english {
                "BAX Overlay"
            } else {
                "BAX 悬浮窗"
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
