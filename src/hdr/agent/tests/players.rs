use super::*;
use std::{
    env,
    process::{Child, Stdio},
};

struct Fixture(Child);

impl Fixture {
    fn start(command: &mut Command) -> Self {
        Self(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(hwnd) = player_window(self.0.id()) {
            unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
            let deadline = Instant::now() + Duration::from_secs(3);
            while self.0.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(25));
            }
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn reached(wanted: Status, seconds: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        if status() == Some(wanted) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn with_watcher(check: impl FnOnce(&Path, &Path)) {
    assert_eq!(env::var("ROCKYKIT_TEST_DISPLAY_SWITCH").as_deref(), Ok("1"));
    let root = tempfile::tempdir().unwrap();
    let prefs = root.path().join("hdr-v1.json");
    Preferences {
        enabled: true,
        video_labels_disabled: true,
        ..Default::default()
    }
    .save(&prefs)
    .unwrap();
    let agent_prefs = prefs.clone();
    let host = thread::spawn(move || run(&agent_prefs));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert!(reached(Status::Watching, 5));
        check(&prefs, root.path());
    }));
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, STOP, 0, 0) };
    }
    host.join().unwrap().unwrap();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "uses real mpv and switches a physical HDR display"]
fn normally_started_mpv_reads_the_automatic_script() {
    let Some(mpv) = env::var_os("ROCKYKIT_TEST_MPV_EXE") else {
        return;
    };
    let clips = PathBuf::from(env::var_os("ROCKYKIT_TEST_HDR_CLIPS").unwrap());
    with_watcher(|prefs, root| {
        let roaming = root.join("Roaming");
        super::super::super::player_setup::sync_profiles(prefs, &roaming, true);
        for clip in ["sdr", "pq", "hlg"] {
            let player = Fixture::start(
                Command::new(&mpv)
                    .env("MPV_HOME", roaming.join("mpv"))
                    .args(["--no-terminal", "--keep-open=yes", "--profile=fast"])
                    .arg(clips.join(format!("{clip}.mkv"))),
            );
            if clip == "sdr" {
                assert!(!reached(Status::Active, 8), "SDR requested HDR");
            } else {
                assert!(reached(Status::Active, 6), "mpv did not report {clip}");
                assert!(
                    reached(Status::Watching, 12),
                    "mpv did not release {clip} at end-of-file"
                );
            }
            drop(player);
            assert!(reached(Status::Watching, 4));
        }
    });
}

pub(super) struct StreamFixture {
    listener: std::net::TcpListener,
    pub url: String,
}

impl StreamFixture {
    pub fn new() -> Self {
        use std::net::TcpListener;
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/episode.mkv", listener.local_addr().unwrap());
        Self { listener, url }
    }

    pub fn serve(&self, path: &Path) {
        use std::io::{Read, Write};
        assert!(path.metadata().unwrap().len() <= 1 << 20);
        let body = std::fs::read(path).unwrap();
        let deadline = Instant::now() + Duration::from_secs(18);
        let mut stream = loop {
            match self.listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "mpv did not request the stream");
                    thread::sleep(Duration::from_millis(25));
                }
                Err(e) => panic!("{e}"),
            }
        };
        let timeout = Some(Duration::from_secs(3));
        stream.set_read_timeout(timeout).unwrap();
        stream.set_write_timeout(timeout).unwrap();
        let mut request = [0; 8192];
        let mut used = 0;
        while !request[..used].windows(4).any(|w| w == b"\r\n\r\n") {
            assert!(Instant::now() < deadline, "incomplete HTTP request");
            let n = stream.read(&mut request[used..]).unwrap();
            assert_ne!(n, 0, "missing or oversized request");
            used += n;
        }
        assert!(request.starts_with(b"GET /episode.mkv HTTP/"));
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: video/x-matroska\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(&body).unwrap();
    }
}

#[test]
#[ignore = "uses a loopback video stream, mpv and a physical HDR display"]
fn unlabelled_streams_follow_the_decoder_across_episodes() {
    let Some(mpv) = env::var_os("ROCKYKIT_TEST_MPV_EXE") else {
        return;
    };
    let clips = PathBuf::from(env::var_os("ROCKYKIT_TEST_HDR_CLIPS").unwrap());
    let stream = StreamFixture::new();
    with_watcher(|prefs, root| {
        let roaming = root.join("Roaming");
        super::super::super::player_setup::sync_profiles(prefs, &roaming, true);
        // Like Nuvio's external player handoff, supply a display title independent
        // of the stream. Only the response bytes change between these playbacks.
        for clip in ["sdr", "pq", "hlg", "sdr"] {
            let path = clips.join(format!("{clip}.mkv"));
            let mut player = Fixture::start(
                Command::new(&mpv)
                    .env("MPV_HOME", roaming.join("mpv"))
                    .args(["--no-terminal", "--force-media-title=Episode", "--"])
                    .arg(&stream.url),
            );
            stream.serve(&path);

            let deadline = Instant::now() + Duration::from_secs(18);
            let mut active = false;
            loop {
                active |= status() == Some(Status::Active);
                if let Some(exit) = player.0.try_wait().unwrap() {
                    assert!(exit.success());
                    break;
                }
                assert!(Instant::now() < deadline, "mpv timed out");
                thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(
                active,
                clip != "sdr",
                "incorrect stream decision for {clip}"
            );
            assert!(reached(Status::Watching, 6));
        }
    });
}

#[test]
#[ignore = "uses a signed Stremio shell, a local fixture server, and an HDR display"]
fn normally_started_stremio_reads_the_managed_profile() {
    let Some(stremio) = env::var_os("ROCKYKIT_TEST_STREMIO_EXE").map(PathBuf::from) else {
        return;
    };
    let server = env::var_os("ROCKYKIT_TEST_STREMIO_SERVER").unwrap();
    let node = env::var_os("ROCKYKIT_TEST_NODE_EXE").unwrap();
    let dirs = directories::BaseDirs::new().unwrap();
    let roaming = dirs.config_dir();
    let pointer = roaming.join("Stremio/mpv-config.txt");
    // A normal Auto HDR installation already has a profile. Use its signal
    // endpoint without changing the live settings or replacing any files.
    let existing = pointer.try_exists().unwrap().then(|| {
        let live = Preferences::path().unwrap();
        let config = live.with_file_name("hdr-playback-v1").join("stremio.conf");
        let path = std::fs::read_to_string(&pointer).unwrap();
        assert!(
            Path::new(&path) == config,
            "Stremio has a custom profile. Leave it in place."
        );
        (live, path)
    });
    with_watcher(|prefs, root| {
        struct Profile<'a>(&'a Path, &'a Path);
        impl Drop for Profile<'_> {
            fn drop(&mut self) {
                super::super::super::player_setup::stremio_profile(self.0, self.1, false);
            }
        }
        let (_profile, _listener) = if let Some((live, _)) = &existing {
            let listener = Listener::start(live, window(), PLAYBACK_SIGNAL).unwrap();
            (None, Some(listener))
        } else {
            super::super::super::player_setup::stremio_profile(prefs, roaming, true);
            let profile = Profile(prefs, roaming);
            assert_eq!(
                std::fs::read_to_string(&pointer).unwrap(),
                prefs
                    .with_file_name("hdr-playback-v1")
                    .join("stremio.conf")
                    .to_str()
                    .unwrap()
            );
            (Some(profile), None)
        };
        let _server = Fixture::start(Command::new(node).arg(server));
        thread::sleep(Duration::from_millis(400));
        let _shell = Fixture::start(
            Command::new(&stremio)
                .current_dir(stremio.parent().unwrap())
                .env("WEBVIEW2_USER_DATA_FOLDER", root.join("WebView"))
                .env("APPDATA", root.join("Account"))
                .args([
                    "--development",
                    "--no-splash",
                    "--webui-url=http://127.0.0.1:37987/",
                    "--autoupdater-endpoint=http://127.0.0.1:37987/no-update",
                ]),
        );
        assert!(
            reached(Status::Active, 16),
            "Stremio did not report HDR from its managed profile"
        );
        assert!(
            reached(Status::Watching, 14),
            "Stremio did not release HDR after playback"
        );
    });
    if let Some((_, original)) = existing {
        assert!(std::fs::read_to_string(&pointer).unwrap() == original);
    } else {
        assert!(!pointer.exists(), "Stremio fixture pointer was left behind");
    }
}
