//! 全局快捷键。默认值沿用原型：Ctrl+Alt+B 显示或隐藏悬浮窗，Ctrl+Alt+L 锁定或解锁。

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::app::AppState;
use crate::overlay;

/// 快捷键设置。前端的对应定义在 `src/shared/settings.ts`。
pub const SETTINGS_KEY: &str = "ui.hotkeys";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Hotkeys {
    toggle_overlay: String,
    toggle_lock: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            toggle_overlay: "Ctrl+Alt+B".to_owned(),
            toggle_lock: "Ctrl+Alt+L".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HotkeyError {
    action: Action,
    shortcut: String,
    reason: HotkeyIssue,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
enum HotkeyIssue {
    Invalid(String),
    Reserved,
    Duplicate,
    Unavailable(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
enum Action {
    ToggleOverlay,
    ToggleLock,
}

/// 当前注册成功的快捷键。
#[derive(Debug, Default)]
pub struct HotkeyState {
    bound: Mutex<Vec<(Shortcut, Action)>>,
}

/// RegisterHotKey 成功后，前台程序就收不到这个组合。保留正常输入、选词和常用输入法切换键。
fn conflicts_with_typing(shortcut: Shortcut) -> bool {
    use Code::*;
    let mods = shortcut.mods;
    if mods == Modifiers::CONTROL && matches!(shortcut.key, Period | Space)
        || mods == Modifiers::SUPER && shortcut.key == Space
    {
        return true;
    }
    if mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER | Modifiers::META) {
        return false;
    }
    // 不带修饰键（或仅 Shift）时只接受独立功能键，避免把字母、数字、空格和方向键全局截走。
    !matches!(
        shortcut.key,
        F1 | F2
            | F3
            | F4
            | F5
            | F6
            | F7
            | F8
            | F9
            | F10
            | F11
            | F12
            | F13
            | F14
            | F15
            | F16
            | F17
            | F18
            | F19
            | F20
            | F21
            | F22
            | F23
            | F24
            | Pause
            | ScrollLock
            | PrintScreen
            | AudioVolumeDown
            | AudioVolumeUp
            | AudioVolumeMute
            | MediaPlay
            | MediaPause
            | MediaPlayPause
            | MediaStop
            | MediaTrackNext
            | MediaTrackPrevious
    )
}

/// 按设置重新注册全部快捷键，把失败的原因写进外壳状态。
pub fn apply(app: &AppHandle, ui: &BTreeMap<String, serde_json::Value>) {
    let hotkeys: Hotkeys = ui
        .get(SETTINGS_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    // 插件的 unregister_all 在等待 UI 线程执行期间持有注册表锁；WM_HOTKEY 也需要该锁。
    // 将整个重绑定放到窗口线程，设置变动与快捷键同时到达时不会互相等待。
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || register(&handle, hotkeys)) {
        tracing::warn!(error = %err, "无法调度快捷键注册");
    }
}

fn register(app: &AppHandle, hotkeys: Hotkeys) {
    let shortcuts = app.global_shortcut();
    if let Err(err) = shortcuts.unregister_all() {
        tracing::warn!(error = %err, "注销快捷键失败");
    }

    let mut bound = Vec::new();
    let mut errors = Vec::new();
    for (action, text, name) in [
        (
            Action::ToggleOverlay,
            &hotkeys.toggle_overlay,
            "显示/隐藏悬浮窗",
        ),
        (Action::ToggleLock, &hotkeys.toggle_lock, "锁定/解锁悬浮窗"),
    ] {
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let mut report = |reason| {
            tracing::warn!(action = %name, shortcut = %text, ?reason, "快捷键不可用");
            errors.push(HotkeyError {
                action,
                shortcut: text.to_owned(),
                reason,
            });
        };
        let shortcut = match text.parse::<Shortcut>() {
            Ok(shortcut) => shortcut,
            Err(err) => {
                report(HotkeyIssue::Invalid(err.to_string()));
                continue;
            }
        };
        if conflicts_with_typing(shortcut) {
            report(HotkeyIssue::Reserved);
            continue;
        }
        if bound.iter().any(|(s, _)| *s == shortcut) {
            report(HotkeyIssue::Duplicate);
            continue;
        }
        match shortcuts.register(shortcut) {
            Ok(()) => {
                tracing::info!(action = %name, shortcut = %text, "快捷键已注册");
                bound.push((shortcut, action));
            }
            // 最常见的原因是被别的程序占用了
            Err(err) => report(HotkeyIssue::Unavailable(err.to_string())),
        }
    }

    if let Ok(mut state) = app.state::<HotkeyState>().bound.lock() {
        *state = bound;
    }
    app.state::<AppState>()
        .update_status(app, |s| s.hotkey_errors = errors);
}

/// 全局快捷键插件的回调。
pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let action = app
        .state::<HotkeyState>()
        .bound
        .lock()
        .ok()
        .and_then(|bound| {
            bound
                .iter()
                .find(|(s, _)| s == shortcut)
                .map(|(_, action)| *action)
        });
    match action {
        Some(Action::ToggleOverlay) => overlay::toggle_visible(app, "快捷键"),
        Some(Action::ToggleLock) => overlay::toggle_locked(app, "快捷键"),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaves_composition_keys_available_and_keeps_default_shortcuts() {
        for key in [
            "B",
            "Shift+B",
            "3",
            "NumEnter",
            "Space",
            "Shift+Space",
            "ArrowDown",
            "Escape",
            "Ctrl+Space",
            "Ctrl+Period",
            "Super+Space",
        ] {
            assert!(conflicts_with_typing(key.parse().expect(key)), "{key}");
        }
        for key in [
            "Ctrl+Alt+B",
            "Ctrl+Alt+L",
            "F8",
            "Shift+F9",
            "Ctrl+Alt+Space",
            "MediaPlayPause",
        ] {
            assert!(!conflicts_with_typing(key.parse().expect(key)), "{key}");
        }
    }
}
