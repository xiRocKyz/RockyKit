//! User-initiated update check. Never download or execute a binary in the watcher.
use crate::Workbench;
use slint::ComponentHandle;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/xiRocKyz/RockyKit/releases/latest";

fn version(raw: &str) -> Option<[u32; 3]> {
    let mut parts = raw.strip_prefix('v').unwrap_or(raw).split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn latest(body: &[u8]) -> Option<[u32; 3]> {
    #[derive(serde::Deserialize)]
    struct Release<'a> {
        tag_name: &'a str,
        draft: bool,
        prerelease: bool,
    }
    let release: Release = serde_json::from_slice(body).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    version(release.tag_name)
}

fn fetch() -> Result<[u32; 3], &'static str> {
    let response = hdr_win::http::get(
        "api.github.com",
        "/repos/xiRocKyz/RockyKit/releases/latest",
        "RockyKit",
        128 * 1024,
    )
    .map_err(|_| "Could not reach GitHub. Check your connection and try again.")?;
    match response.status {
        200 => latest(&response.body).ok_or("Could not read the latest release."),
        403 | 429 => Err("GitHub is limiting requests. Try again later."),
        404 => Err("No public release found."),
        _ => Err("GitHub could not check for updates. Try again later."),
    }
}

pub fn check(ui: &Workbench) {
    if ui.get_checking_updates() {
        return;
    }
    ui.set_checking_updates(true);
    ui.set_update_status("Checking GitHub…".into());
    ui.set_update_available(false);
    let weak = ui.as_weak();
    if std::thread::Builder::new()
        .name("release-check".into())
        .spawn(move || {
            let result = fetch();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_checking_updates(false);
                let message = match result {
                    Ok(v) if Some(v) > version(VERSION) => {
                        ui.set_update_available(true);
                        format!("RockyKit {}.{}.{} is available.", v[0], v[1], v[2])
                    }
                    Ok(_) => "RockyKit is up to date.".into(),
                    Err(message) => message.to_owned(),
                };
                ui.set_update_status(message.into());
            });
        })
        .is_err()
    {
        ui.set_checking_updates(false);
        ui.set_update_status("Could not start the update check.".into());
    }
}

pub fn open(ui: &Workbench) {
    if ui.get_update_available() && !hdr_win::shell::open_web_page(RELEASES) {
        ui.set_update_status("Could not open GitHub in your browser.".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_stable_tags_only() {
        assert!(version("v0.10.0") > version("0.9.10"));
        assert!(version(VERSION).is_some());
        for raw in [
            "1.0",
            "v0.1.0-rc1",
            "1.0.0.0",
            "v0.2.+1",
            "v1.2.3/",
            "1.0.4294967296",
        ] {
            assert!(version(raw).is_none());
        }
        assert_eq!(
            latest(br#"{"tag_name":"v2.3.4","draft":false,"prerelease":false}"#),
            Some([2, 3, 4])
        );
        assert_eq!(
            latest(br#"{"tag_name":"v2.3.4","draft":false,"prerelease":true}"#),
            None
        );
        assert_eq!(latest(b"{}"), None);
    }

    #[test]
    #[ignore = "manual GitHub release smoke test"]
    fn published_release() {
        if std::env::var_os("ROCKYKIT_CHECK_RELEASE").is_some() {
            assert!(fetch().unwrap() >= version(VERSION).unwrap());
        }
    }
}
