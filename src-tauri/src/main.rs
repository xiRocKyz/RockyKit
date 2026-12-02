#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start desktop application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn main_window_loads_local_content() {
        let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
        let windows = &context.config().app.windows;
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].label, "main");
        assert!(matches!(&windows[0].url, tauri::WebviewUrl::App(_)));
        assert!(!windows[0].decorations);
        assert!(context.config().app.security.csp.is_some());
    }
}
