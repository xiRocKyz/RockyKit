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
    action("go", "pdf-pages");
    ui.set_export_files(slint::ModelRc::new(slint::VecModel::from(vec![
        slint::SharedString::from("Example.pdf"),
    ])));
    ui.set_export_ready(true);
    render("staged");
    action("go", "pdf-merge");
    render("pdf");
}
