use tauri::{AppHandle, Emitter, Manager, Runtime, menu::{Menu, MenuItem}, tray::TrayIconBuilder};

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show syno", true, None::<&str>)?;
    let pair = MenuItem::with_id(app, "pair", "Pair new device", true, None::<&str>)?;
    let separator = MenuItem::with_id(app, "sep1", "", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show, &pair, &separator, &settings, &quit])?;

    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    window.show().unwrap();
                    window.set_focus().unwrap();
                }
            }
            "pair" => {
                if let Some(window) = app.get_webview_window("main") {
                    window.show().unwrap();
                    window.set_focus().unwrap();
                    let _ = window.emit("open-pairing", ());
                }
            }
            "settings" => {
                if let Some(window) = app.get_webview_window("main") {
                    window.show().unwrap();
                    window.set_focus().unwrap();
                    let _ = window.emit("open-settings", ());
                }
            }
            "quit" => {
                // Encerrar a sessão avisa o outro lado na hora.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let core = app.state::<crate::AppState>().core.clone();
                    let _ = core.stop().await;
                    app.exit(0);
                });
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}