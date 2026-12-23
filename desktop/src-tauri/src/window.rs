use tauri::{AppHandle, Manager, WebviewWindowBuilder, WebviewUrl};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn setup_window<R: tauri::Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = app.get_webview_window("main").unwrap();
    
    window.set_decorations(false).ok();
    window.set_shadow(true).ok();
    window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0))).ok();
    
    #[cfg(target_os = "macos")]
    {
        window.set_title_bar_style(tauri::TitleBarStyle::Transparent).ok();
    }

    Ok(())
}

pub fn setup_global_shortcuts<R: tauri::Runtime>(app: &AppHandle<R>) -> Result<(), tauri_plugin_global_shortcut::Error> {
    let app_handle = app.clone();
    app.global_shortcut().on_shortcut("CommandOrControl+Alt+Space", move |_app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        if let Some(window) = app_handle.get_webview_window("command-palette") {
            window.show().unwrap();
            window.set_focus().unwrap();
        } else {
            WebviewWindowBuilder::new(&app_handle, "command-palette", WebviewUrl::App("/command-palette".into()))
                .title("Command Palette")
                .inner_size(600.0, 400.0)
                .decorations(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .build()
                .ok();
        }
    })?;

    Ok(())
}

pub fn create_main_window<R: tauri::Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::WebviewWindow<R>> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("/".into()))
        .title("syno")
        .inner_size(400.0, 820.0)
        .min_inner_size(360.0, 600.0)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .visible(true)
        .build()
}