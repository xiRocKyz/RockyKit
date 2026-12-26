use super::*;
use std::{env, ffi::OsStr, process::Stdio};

#[test]
fn stock_window_tracks_each_episode_and_ignores_hidden_signals() {
    let module = unsafe { GetModuleHandleW(null()) };
    for class in [w!("NuvioPlayerBridgeContainerWindow"), w!("mpv")] {
        let registered = unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: module,
                lpszClassName: class,
                ..Default::default()
            })
        };
        assert_ne!(registered, 0);
    }
    let make_window = |class, parent, flags| {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                null(),
                flags,
                0,
                0,
                8,
                8,
                parent,
                null_mut(),
                module,
                null(),
            )
        };
        assert!(!hwnd.is_null());
        hwnd
    };
    struct TestRoot(HWND);
    impl Drop for TestRoot {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.0) };
        }
    }
    let root = TestRoot(make_window(w!("STATIC"), null_mut(), WS_POPUP | WS_VISIBLE));
    let container = make_window(
        w!("NuvioPlayerBridgeContainerWindow"),
        root.0,
        WS_CHILD | WS_VISIBLE,
    );
    let wrapper = make_window(w!("STATIC"), container, WS_CHILD | WS_VISIBLE);
    let player = make_window(w!("mpv"), wrapper, WS_CHILD | WS_VISIBLE);
    let hidden = make_window(w!("mpv"), container, WS_CHILD);
    assert_ne!(unsafe { SetPropW(hidden, SIGNAL, 1usize as HANDLE) }, 0);

    let evidence = |labels| format_signal(root.0, Player::Nuvio, labels).evidence(None);
    for (label, expected) in [
        (w!("Example S01E01 / HDR10+ / HEVC"), Some(true)),
        (w!("Example S01E02 2160p HEVC"), None),
        (w!("Example S01E03.2160p.DVHDR10"), Some(true)),
        (w!("Example S01E04 / SDR / HEVC"), Some(false)),
    ] {
        assert_ne!(unsafe { SetWindowTextW(player, label) }, 0);
        assert!(format_signal(root.0, Player::Nuvio, true).nuvio_video);
        assert_eq!(evidence(true), expected);
        assert_eq!(evidence(false), None);
    }
    assert_ne!(
        unsafe { SetWindowTextW(player, w!("D:\\Clips\\example.mkv")) },
        0
    );
    assert_eq!(
        format_signal(root.0, Player::Nuvio, true).source,
        Some(PathBuf::from(r"D:\Clips\example.mkv"))
    );
    assert!(format_signal(root.0, Player::Nuvio, false).source.is_none());
    assert_ne!(
        unsafe { SetWindowTextW(player, w!("Example BT.2100 PQ")) },
        0
    );
    assert_eq!(
        format_signal(root.0, Player::Embedded, true).evidence(None),
        Some(true)
    );
    assert_ne!(
        unsafe { SetWindowTextW(player, w!("Example S01E05 HDR10")) },
        0
    );
    assert_ne!(unsafe { SetPropW(container, SIGNAL, 2usize as HANDLE) }, 0);
    assert_eq!(evidence(true), Some(false));
    assert_eq!(evidence(false), Some(false));
    // A decoded marker on another live child must still be seen after SDR.
    assert_ne!(
        unsafe { SetWindowTextW(player, w!("[RockyKit HDR] episode")) },
        0
    );
    assert_eq!(evidence(false), Some(true));
}

// The installed launcher delegates to a second process that owns this test window.
fn smoke_window() -> HWND {
    unsafe { FindWindowW(null(), w!("Nuvio Player Smoke")) }
}

fn until(timeout: Duration, mut ready: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while !ready() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(75));
    }
    true
}

fn displays() -> Vec<(String, bool)> {
    let mut modes: Vec<_> = display::list()
        .unwrap()
        .into_iter()
        .map(|d| (d.gdi, d.enabled))
        .collect();
    modes.sort();
    modes
}

fn verify_clip(hdr: bool, original: &[(String, bool)]) -> bool {
    let signal = || {
        let hwnd = smoke_window();
        (!hwnd.is_null())
            .then(|| format_signal(hwnd, Player::Nuvio, false).transfer)
            .flatten()
    };
    if !until(Duration::from_secs(25), || signal() == Some(hdr)) {
        return false;
    }
    if !hdr {
        // Observe the whole seven-second SDR fixture, including its end.
        return !until(Duration::from_secs(8), || {
            signal() != Some(false) || status() != Some(Status::Watching)
        }) && displays() == original;
    }
    let Some(monitor) = display::for_window(smoke_window()).map(|d| d.name()) else {
        return false;
    };
    let mut expected = original.to_vec();
    let Some((_, mode)) = expected.iter_mut().find(|(name, _)| *name == monitor) else {
        return false;
    };
    *mode = true;
    until(Duration::from_secs(5), || status() == Some(Status::Active))
        && displays() == expected
        && until(Duration::from_secs(15), || {
            signal() == Some(false) && status() == Some(Status::Watching)
        })
        && displays() == original
}

fn verify_stock(hdr: bool, original: &[(String, bool)]) -> bool {
    if !until(Duration::from_secs(15), || !smoke_window().is_null()) {
        return false;
    }
    if !hdr {
        return !until(Duration::from_secs(8), || {
            format_signal(smoke_window(), Player::Nuvio, true).evidence(None) == Some(true)
                || !matches!(
                    status(),
                    Some(Status::Watching | Status::NuvioFormatUnavailable)
                )
        }) && status() == Some(Status::NuvioFormatUnavailable)
            && displays() == original;
    }
    let active = until(Duration::from_secs(20), || {
        format_signal(smoke_window(), Player::Nuvio, true).evidence(None) == Some(true)
            && status() == Some(Status::Active)
    });
    if !active {
        eprintln!(
            "Stock Nuvio sample at timeout: signal {:?}, watcher {:?}",
            format_signal(smoke_window(), Player::Nuvio, true).evidence(None),
            status()
        );
    }
    active
        && display::for_window(smoke_window())
            .is_some_and(|screen| displays().contains(&(screen.name(), true)))
}

#[test]
#[ignore = "requires an HDR display, installed Nuvio and test clips"]
fn installed_nuvio_switches_and_restores_hdr() {
    let Some(executable) = env::var_os("ROCKYKIT_TEST_NUVIO_EXE") else {
        return;
    };
    assert_eq!(
        env::var_os("ROCKYKIT_TEST_DISPLAY_SWITCH").as_deref(),
        Some(OsStr::new("1"))
    );
    let bridge = env::var_os("ROCKYKIT_TEST_NUVIO_DIR").expect("Nuvio bridge working directory");
    let stock = env::var_os("ROCKYKIT_TEST_STOCK_NUVIO").as_deref() == Some(OsStr::new("1"));
    let folder = tempfile::tempdir().unwrap();
    let profile = folder.path();
    let backend = env::var_os("ROCKYKIT_TEST_NUVIO_BACKEND").map(|path| {
        if path == "bundled" {
            crate::hdr::player_setup::nuvio::test_backend(profile)
        } else {
            PathBuf::from(path)
        }
    });
    let stream = backend.as_ref().map(|path| {
        assert!(!stock && path.is_absolute() && path.is_file());
        super::players::StreamFixture::new()
    });
    let clips =
        PathBuf::from(env::var_os("ROCKYKIT_TEST_HDR_CLIPS").expect("HDR fixtures directory"));
    for clip in ["sdr.mkv", "pq.mkv", "hlg.mkv"] {
        assert!(clips.join(clip).is_file(), "missing fixture {clip}");
    }
    assert!(
        smoke_window().is_null() && window().is_null(),
        "another desktop test is running"
    );
    let original = displays();
    assert!(!original.is_empty());
    println!("Original Windows display modes (HDR enabled): {original:?}");
    let path = profile.join("hdr-v1.json");
    Preferences {
        enabled: true,
        video_labels_disabled: stream.is_some(),
        ..Default::default()
    }
    .save(&path)
    .unwrap();
    let host = thread::spawn(move || run(&path));
    let outcome = std::panic::catch_unwind(|| {
        assert!(until(Duration::from_secs(5), || status()
            == Some(Status::Watching)));
        for clip in ["sdr", "pq", "hlg"]
            .into_iter()
            .chain(stream.as_ref().map(|_| "sdr"))
        {
            let mut source = clips.join(format!("{clip}.mkv"));
            if stock {
                let release = match clip {
                    "pq" => "Fixture.S01E02.2160p.DVHDR10.mkv",
                    "hlg" => "Fixture.HLG.mkv",
                    _ => "Fixture.2160p.HEVC.mkv",
                };
                let labelled = profile.join(release);
                std::fs::copy(&source, &labelled).unwrap();
                source = labelled;
            }
            let mut command = Command::new(&executable);
            if stock {
                command.env_remove("NUVIO_LIBMPV_PATH");
            } else if let Some(backend) = &backend {
                command.env("NUVIO_LIBMPV_PATH", backend);
            }
            let media = stream
                .as_ref()
                .map_or(source.as_os_str(), |s| OsStr::new(&s.url));
            let mut child = command
                .current_dir(&bridge)
                .env("APPDATA", profile.join("Roaming"))
                .env("LOCALAPPDATA", profile.join("Local"))
                .env("WEBVIEW2_USER_DATA_FOLDER", profile.join("WebView"))
                .env("NUVIO_DESKTOP_SMOKE_PLAYER_URL", media)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let result = std::panic::catch_unwind(|| {
                if let Some(stream) = &stream {
                    stream.serve(&source);
                }
                if stock {
                    verify_stock(clip != "sdr", &original)
                } else {
                    verify_clip(clip != "sdr", &original)
                }
            });
            let hwnd = smoke_window();
            if !hwnd.is_null() {
                unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
            }
            if !until(Duration::from_secs(6), || {
                child.try_wait().ok().flatten().is_some()
            }) {
                let _ = child.kill();
                let _ = child.wait();
            }
            assert!(
                smoke_window().is_null(),
                "Nuvio test window failed to close"
            );
            assert!(
                result.unwrap(),
                "{clip}: player signal, watcher or display state disagreed"
            );
            assert!(until(Duration::from_secs(6), || status()
                == Some(Status::Watching)
                && displays() == original));
            println!("{clip} playback and original display state verified");
        }
    });
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, STOP, 0, 0) };
    }
    assert!(until(Duration::from_secs(10), || host.is_finished()));
    host.join().unwrap().unwrap();
    assert_eq!(displays(), original);
    if let Err(error) = outcome {
        std::panic::resume_unwind(error);
    }
}
