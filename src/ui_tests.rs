use super::*;
use slint::{
    Model, PhysicalSize,
    platform::{
        self,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

struct Surface(Rc<MinimalSoftwareWindow>);

impl platform::Platform for Surface {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

#[test]
fn workbench_layouts_and_search() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Surface(window.clone()))).unwrap();
    let ui = Workbench::new().unwrap();
    icons::install(&ui);
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.set_can_update(true);
    window.set_size(PhysicalSize::new(1180, 820));
    ui.show().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let app = Rc::new(RefCell::new(state::State::new(Some(
        tmp.path().join("sample.json"),
    ))));
    app.borrow_mut().init(&ui);
    let state = app.clone();
    let weak = ui.as_weak();
    ui.on_action(move |a, b| {
        state.borrow_mut().action(&weak.unwrap(), &a, &b);
    });
    let action = |a: &str, b: &str| ui.invoke_action(a.into(), b.into());
    action("motion", "Disabled");
    action("theme", "Dark");
    let render = |name: &str| {
        platform::update_timers_and_animations();
        let pixels = window.take_snapshot().unwrap();
        assert_eq!(pixels.width(), window.size().width);
        if let Some(path) = std::env::var_os("ROCKYKIT_UI_SAMPLES") {
            image::save_buffer(
                std::path::PathBuf::from(path).join(format!("{name}.png")),
                pixels.as_bytes(),
                pixels.width(),
                pixels.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    };
    render("home");
    assert_eq!(ui.get_quick().row_count(), 3);
    use platform::{Key, PointerEventButton, WindowEvent::*};
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(PointerMoved { position });
        window.dispatch_event(PointerPressed { position, button });
        window.dispatch_event(PointerReleased { position, button });
    };
    let key = |text: slint::SharedString| {
        window.dispatch_event(KeyPressed { text: text.clone() });
        window.dispatch_event(KeyReleased { text });
    };
    window.dispatch_event(KeyPressed {
        text: Key::Control.into(),
    });
    key("f".into());
    window.dispatch_event(KeyReleased {
        text: Key::Control.into(),
    });
    platform::update_timers_and_animations();
    key("j".into());
    key("s".into());
    key("n".into());
    assert_eq!(ui.get_filter_text(), "jsn");
    assert_eq!(ui.get_catalog().row_data(0).unwrap().id, "json");
    key(Key::Return.into());
    assert_eq!(ui.get_page(), "json");
    action("close", "json");
    assert_eq!(ui.get_page(), "home");
    assert_eq!(ui.get_quick().row_count(), 1);
    assert_eq!(ui.get_quick_title(), "Recent");
    action("pin", "video-trim");
    assert_eq!(ui.get_quick().row_data(0).unwrap().id, "video-trim");
    action("category", "Developer");
    ui.set_filter_text("jsn".into());
    action("filter", "");
    assert_eq!(ui.get_catalog().row_data(0).unwrap().id, "json");
    render("filter");
    action("go", "json");
    render("json");
    action("go", "video-trim");
    render("video");
    action("go", "image");
    render("image");
    action("go", "settings");
    render("settings");
    // The Compact mode switch appears below the three appearance selectors.
    click(1123., 486.);
    assert!(ui.global::<Paint>().get_compact());
    action("accent", "Ice");
    action("theme", "Light");
    window.set_size(PhysicalSize::new(740, 560));
    action("go", "home");
    render("compact");
    assert!(ui.global::<Paint>().get_compact());
    assert_eq!(ui.global::<Paint>().get_accent_name(), "Ice");
    ui.set_query("x".repeat(500).into());
    action("query", "");
    assert_eq!(ui.get_query().len(), 128);
    window.dispatch_event(KeyPressed {
        text: Key::Control.into(),
    });
    key("k".into());
    window.dispatch_event(KeyReleased {
        text: Key::Control.into(),
    });
    assert!(ui.get_palette_open());
    for _ in 0..15 {
        key(Key::DownArrow.into());
    }
    assert_eq!(ui.get_choice(), 15);
    render("palette");
    key(Key::Escape.into());
    assert!(!ui.get_palette_open());
    for id in [
        "pdf-pages",
        "words",
        "units",
        "pdf-merge",
        "table-data",
        "image-convert",
    ] {
        action("go", id);
    }
    render("tabs");
    action("go", "home");
    render("compact-tabs");
    ui.set_page("system".into());
    ui.set_hdr_available(true);
    ui.set_hdr_enabled(true);
    ui.set_hdr_steam(true);
    ui.set_system_summary("Watching for HDR".into());
    ui.set_system_active(true);
    ui.set_hdr_mode("Automatic".into());
    ui.set_hdr_watcher_running(true);
    ui.set_hdr_video_enabled(true);
    ui.set_hdr_status("Watching for HDR games and video playback".into());
    render("small-system");
    action("theme", "Dark");
    action("compact", "");
    action("accent", "Lime");
    window.set_size(PhysicalSize::new(1180, 820));
    render("system");
    #[cfg(windows)]
    {
        action("go", "sys-game");
        assert_eq!(ui.get_system_tab(), "game");
        let mut mode = serde_json::from_value(serde_json::json!({
            "global": ["Win", "Alt+Tab"],
            "profiles": [{
                "exe": r"C:\Games\Example\game.exe",
                "inherit": true,
                "keys": ["Mouse4"]
            }]
        }))
        .unwrap();
        hdr::game_mode::refresh(&ui, &mode);
        assert_eq!(ui.get_game_quick().row_count(), 6);
        ui.set_game_input("Ctrl+Shift+F".into());
        render("game-mode");
        let profile = ui.get_game_profiles().row_data(0).unwrap();
        hdr::game_mode::edit(&ui, &mut mode, "hdr-guard-select", &profile.id).unwrap();
        assert!(ui.get_game_input().is_empty());
        assert!(ui.get_game_quick().row_data(0).unwrap().inherited);
        assert_eq!(ui.get_game_rules().row_count(), 3);
        render("game-profile");
        assert!(hdr::game_mode::edit(&ui, &mut mode, "hdr-guard-inherit", "").unwrap());
        hdr::game_mode::refresh(&ui, &mode);
        assert_eq!(ui.get_game_rules().row_count(), 1);
        assert_eq!(ui.get_game_rules().row_data(0).unwrap().name, "Mouse4");
        ui.set_game_input("Ctrl+Shift+F".into());
        action("go", "sys-cleanup");
        assert!(ui.get_game_input().is_empty());
        assert_eq!(ui.get_system_tab(), "cleanup");
        assert!(ui.get_cleanup_rows().row_count() > 0);
        let drives = ui.get_cleanup_drives();
        if drives.iter().any(|letter| letter == "C:") {
            assert_eq!(
                drives.row_data(ui.get_cleanup_drive() as usize).unwrap(),
                "C:"
            );
        }
        if let Some(letter) = drives.row_data(1) {
            action("cleanup-drive", &letter);
            assert_eq!(ui.get_cleanup_drive(), 1);
            action("cleanup-drive", &drives.row_data(0).unwrap());
            assert_eq!(ui.get_cleanup_drive(), 0);
        }
        action("cleanup-preset", "Full");
        assert_eq!(
            ui.get_cleanup_selected() as usize,
            ui.get_cleanup_rows().row_count()
        );
        assert!(!ui.get_cleanup_ready());
        render("cleanup");
        action("cleanup-preset", "Reset");
        assert_eq!(ui.get_cleanup_selected(), 0);
        action("cleanup-toggle", "0");
        assert_eq!(ui.get_cleanup_selected(), 1);
        action("cleanup-preset", "Minimal");
        window.set_size(PhysicalSize::new(740, 560));
        render("cleanup-narrow");
        action("back", "");
        assert_eq!(ui.get_system_tab(), "game");
        assert_eq!(ui.get_cleanup_rows().row_count(), 0);
        hdr::game_mode::refresh(&ui, &mode);
        render("game-narrow");
        window.dispatch_event(KeyPressed {
            text: Key::Control.into(),
        });
        key("u".into());
        window.dispatch_event(KeyReleased {
            text: Key::Control.into(),
        });
        assert_eq!(ui.get_utility_groups().row_count(), 3);
        assert!(ui.get_util_id().is_empty());
        render("utilities-narrow");
        window.set_size(PhysicalSize::new(1180, 820));
        render("utilities");
        window.dispatch_event(KeyPressed {
            text: Key::Control.into(),
        });
        key("f".into());
        window.dispatch_event(KeyReleased {
            text: Key::Control.into(),
        });
        platform::update_timers_and_animations();
        for ch in "uninstaller".chars() {
            key(ch.to_string().into());
        }
        assert_eq!(ui.get_filter_text(), "uninstaller");
        let groups = ui.get_utility_groups();
        assert_eq!(groups.row_count(), 1);
        assert_eq!(
            groups.row_data(0).unwrap().items.row_data(0).unwrap().id,
            "util-apps"
        );
        key(Key::Return.into());
        assert_eq!(ui.get_util_id(), "util-apps");
        action("go", "sys-utilities");
        assert!(ui.get_filter_text().is_empty());
        assert!(!ui.get_util_busy());
        window.set_size(PhysicalSize::new(740, 560));
        for (id, title) in [
            ("util-info", "System Information"),
            ("util-apps", "Uninstaller"),
            ("util-startup", "Startup Manager"),
            ("util-awake", "Keep Awake"),
            ("util-locks", "File Locksmith"),
            ("util-audio", "Audio Switcher"),
            ("util-display", "Display Profiles"),
            ("util-storage", "Storage Analyzer"),
            ("util-duplicates", "Duplicate Finder"),
            ("util-schedule", "Scheduled Actions"),
            ("util-rename", "Batch Rename"),
            ("util-color", "Screen Colour Picker"),
            ("util-ocr", "Text Extractor"),
            ("util-rules", "Automation"),
            ("util-layouts", "Window Layouts"),
            ("util-pin", "Always on Top"),
            ("util-clipboard", "Clipboard Manager"),
            ("util-preview", "Quick Preview"),
            ("util-compare", "Folder Comparison"),
            ("util-bulk", "Bulk Image Processing"),
            ("util-hash", "File Checksum"),
            ("util-compress", "Video Compressor"),
            ("util-convert", "Video Converter"),
            ("util-crop", "Video Cropper and Resizer"),
            ("util-sync", "Subtitle Synchronization"),
            ("util-record", "Screen Recorder"),
            ("util-similar", "Media Duplicate Detection"),
            ("util-tonemap", "HDR to SDR"),
            ("util-animate", "Animated WebP and GIF Optimizer"),
            ("util-denoise", "Audio Noise Reduction"),
        ] {
            action("go", id);
            assert_eq!(ui.get_util_id(), id);
            assert_eq!(ui.get_util_name(), title);
            assert_eq!(ui.get_utility_groups().row_count(), 0);
            if tools::TOOLS.iter().any(|t| t.id == id) {
                assert_eq!(ui.get_page(), id);
                assert!(ui.get_tabs().iter().any(|t| t.id == id));
                assert!(!tools::system_actions().any(|a| a.0 == id));
            } else {
                assert_eq!(ui.get_system_tab(), "utilities");
                assert_eq!(ui.get_page(), "system");
            }
            assert!(!ui.get_util_hint().is_empty());
            render(id);
            if id == "util-apps" {
                action("util-cancel", "");
                let example = |name: &str, location: &str, selected: bool| UtilityRow {
                    title: name.into(),
                    detail: location.into(),
                    key: "leftover".into(),
                    button: "Details".into(),
                    selected,
                    ..Default::default()
                };
                ui.set_review_name("Example Studio".into());
                ui.set_util_status(
                    "Example Studio · 4 possible leftovers. Check carefully for shared data."
                        .into(),
                );
                ui.set_util_rows(slint::ModelRc::new(slint::VecModel::from(vec![
                    example(
                        "Registry key · Example Studio",
                        r"HKCU\Software\Example Studio",
                        false,
                    ),
                    example(
                        "  Registry value · Theme",
                        r"HKCU\Software\Example Studio",
                        true,
                    ),
                    example(
                        "Folder · Example Studio",
                        r"C:\Users\Example\AppData\Local\Example Studio",
                        true,
                    ),
                    example(
                        "  File · cache.log",
                        r"C:\Users\Example\AppData\Local\Example Studio\cache.log",
                        true,
                    ),
                ])));
                ui.set_leftover_selected(3);
                render("leftovers-narrow");
                window.set_size(PhysicalSize::new(1180, 820));
                render("leftovers");
                window.set_size(PhysicalSize::new(740, 560));
            } else {
                assert_eq!(ui.get_leftover_selected(), 0);
                assert!(ui.get_review_name().is_empty());
            }
            if id == "util-duplicates" {
                let file = tmp.path().join("duplicate.txt");
                std::fs::write(&file, "sample preview").unwrap();
                let row = UtilityRow {
                    title: "Group 1 · 2 copies".into(),
                    detail: file.to_string_lossy().as_ref().into(),
                    button: "Show".into(),
                    key: "0".repeat(64).into(),
                    value: "14 B".into(),
                    ..Default::default()
                };
                ui.set_util_rows(slint::ModelRc::new(slint::VecModel::from(vec![row])));
                ui.set_util_path("Sample folder".into());
                ui.set_util_status("Sample results".into());
                render("duplicate-list");
                action("util-inspect", "0");
                assert!(ui.get_inspecting());
                action("util-back-results", "");
                assert!(!ui.get_inspecting());
                assert_eq!(ui.get_util_rows().row_count(), 1);
                assert_eq!(ui.get_util_path(), "Sample folder");
                assert_eq!(ui.get_util_status(), "Sample results");
            }
        }
        assert_eq!(
            tools::UTILITY_GROUPS
                .iter()
                .map(|(_, entries)| entries.len())
                .sum::<usize>(),
            18
        );
        assert_eq!(tools::TOOLS.len(), 101);
        let sample = tmp.path().join("private-clip.wav");
        std::fs::write(&sample, b"sample").unwrap();
        app.borrow_mut().drop_files(&ui, vec![sample]);
        assert_eq!(ui.get_util_path(), "private-clip.wav");
        ui.set_util_text("18".into());
        ui.set_util_format(1);
        action("go", "util-animate");
        assert_eq!(ui.get_util_text(), "480");
        assert_eq!(ui.get_util_format(), 0);
        let sample = tmp.path().join("private-frame.gif");
        std::fs::write(&sample, b"sample").unwrap();
        app.borrow_mut().drop_files(&ui, vec![sample]);
        assert_eq!(ui.get_util_path(), "private-frame.gif");
        action("back", "");
        assert_eq!(ui.get_util_path(), "private-clip.wav");
        assert_eq!(ui.get_util_text(), "18");
        assert_eq!(ui.get_util_format(), 1);
        action("pin", "util-denoise");
        action("go", "pinned");
        assert!(ui.get_catalog().iter().any(|t| t.id == "util-denoise"));
        assert!(ui.get_util_id().is_empty());
        assert!(ui.get_util_path().is_empty());
        ui.set_query("noise reduction".into());
        action("query", "");
        assert_eq!(
            ui.get_commands()
                .iter()
                .filter(|t| t.id == "util-denoise")
                .count(),
            1
        );
        action("close", "util-denoise");
        action("go", "util-denoise");
        assert_eq!(ui.get_util_text(), "12");
        assert!(ui.get_util_path().is_empty());
        let prefs = std::fs::read_to_string(tmp.path().join("sample.json")).unwrap();
        assert!(!prefs.contains("private-"));
        window.set_size(PhysicalSize::new(1180, 820));
    }
    action("go", "pdf-pages");
    ui.set_export_files(slint::ModelRc::new(slint::VecModel::from(vec![
        slint::SharedString::from("Example.pdf"),
    ])));
    ui.set_export_ready(true);
    render("staged");
    action("go", "pdf-merge");
    render("pdf");
}
