use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Window, WindowEvent,
};
use windows::Win32::{
    System::Diagnostics::Debug::MessageBeep,
    UI::WindowsAndMessaging::MB_ICONASTERISK,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Todo {
    id: String,
    text: String,
    completed: bool,
    created_at: u64,
    due_at: Option<u64>,
    notified: Option<bool>,
    completed_at: Option<u64>,
    archived_at: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppState {
    theme: String,
    font_size: u8,
    todos: Vec<Todo>,
    #[serde(default)]
    archived_todos: Vec<Todo>,
}

#[derive(Debug, Deserialize, Serialize)]
struct WindowBounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法找到应用数据目录：{error}"))?;
    Ok(data_dir.join("state.json"))
}

fn window_bounds_path(app: &AppHandle) -> Result<PathBuf, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法找到应用数据目录：{error}"))?;
    Ok(data_dir.join("window-bounds.json"))
}

fn backup_current_state(path: &PathBuf) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }

    let backup_dir = path.parent().ok_or("无法确定备份目录")?.join("backups");
    fs::create_dir_all(&backup_dir).map_err(|error| format!("无法创建备份目录：{error}"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("无法生成备份时间：{error}"))?
        .as_millis();
    let backup_path = backup_dir.join(format!("state-{timestamp}.json"));
    fs::copy(path, backup_path).map_err(|error| format!("无法创建数据备份：{error}"))?;

    let mut backups = fs::read_dir(&backup_dir)
        .map_err(|error| format!("无法读取备份目录：{error}"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|file_type| file_type.is_file()))
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("state-"))
        .collect::<Vec<_>>();
    backups.sort_by_key(|entry| entry.file_name());
    let excess = backups.len().saturating_sub(10);
    for backup in backups.into_iter().take(excess) {
        fs::remove_file(backup.path()).map_err(|error| format!("无法清理旧备份：{error}"))?;
    }
    Ok(())
}

fn restore_window_bounds(app: &AppHandle) {
    let Ok(path) = window_bounds_path(app) else {
        return;
    };
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let Ok(bounds) = serde_json::from_str::<WindowBounds>(&content) else {
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
    let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
}

fn save_window_bounds(app: &AppHandle, window: &Window) {
    let (Ok(position), Ok(size), Ok(path)) = (
        window.outer_position(),
        window.outer_size(),
        window_bounds_path(app),
    ) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let bounds = WindowBounds {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    let Ok(content) = serde_json::to_string_pretty(&bounds) else {
        return;
    };
    let _ = fs::write(path, content);
}

fn show_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn load_app_state(app: AppHandle) -> Result<Option<AppState>, String> {
    let path = state_path(&app)?;
    if !path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&path).map_err(|error| format!("无法读取数据文件：{error}"))?;
    serde_json::from_str(&content)
        .map(Some)
        .map_err(|error| format!("数据文件格式无效：{error}"))
}

#[tauri::command]
fn save_app_state(app: AppHandle, state: AppState) -> Result<(), String> {
    let path = state_path(&app)?;
    let parent = path.parent().ok_or("无法确定应用数据目录")?;
    fs::create_dir_all(parent).map_err(|error| format!("无法创建应用数据目录：{error}"))?;
    let content = serde_json::to_string_pretty(&state).map_err(|error| format!("无法序列化数据：{error}"))?;
    // A backup is valuable but must never prevent the latest state from being saved.
    let _ = backup_current_state(&path);
    fs::write(path, content).map_err(|error| format!("无法保存数据：{error}"))
}

#[tauri::command]
fn play_notification_sound() {
    // Uses the user's active Windows sound scheme and respects system volume/mute settings.
    unsafe {
        let _ = MessageBeep(MB_ICONASTERISK);
    }
}

#[tauri::command]
fn hide_main_window(window: Window) {
    let _ = window.hide();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            restore_window_bounds(app.handle());
            let show_item = MenuItem::with_id(app, "show", "显示 DesktopTodo", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 DesktopTodo", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or("无法读取应用图标")?;
            TrayIconBuilder::with_id("main-tray")
                .icon(icon)
                .tooltip("DesktopTodo")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(event, TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }) {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
                save_window_bounds(&window.app_handle(), window);
            }
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_app_state,
            save_app_state,
            play_notification_sound,
            hide_main_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
