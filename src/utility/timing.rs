use crate::Workbench;
use slint::ComponentHandle;
use std::{os::windows::process::CommandExt, process::Command, time::Duration};
use windows_sys::Win32::System::{Power::*, Shutdown::LockWorkStation};

#[derive(Default)]
pub(crate) struct Timers {
    awake: slint::Timer,
    scheduled: slint::Timer,
}

fn duration(s: &str) -> Option<Duration> {
    let m = s.trim().parse::<u64>().ok()?;
    (1..=1440).contains(&m).then(|| Duration::from_secs(m * 60))
}
fn release(ui: &Workbench) {
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS);
    }
    ui.set_awake_label("".into());
}
impl Timers {
    pub fn edit(&self, ui: &Workbench, action: &str, kind: &str) {
        ui.set_util_status("".into());
        if action == "util-awake-stop" {
            self.awake.stop();
            release(ui);
            return;
        }
        if action == "util-schedule-stop" {
            self.scheduled.stop();
            ui.set_schedule_label("".into());
            return;
        }
        let raw = ui.get_util_text();
        let delay = duration(&raw);
        let weak = ui.as_weak();
        if action == "util-awake" {
            if delay.is_none() && !raw.trim().is_empty() {
                ui.set_util_status("Enter 1 to 1440 minutes or leave blank.".into());
                return;
            }
            let display = kind == "Display";
            let flags =
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | if display { ES_DISPLAY_REQUIRED } else { 0 };
            if unsafe { SetThreadExecutionState(flags) } == 0 {
                ui.set_util_status("Windows rejected this request.".into());
                return;
            }
            self.awake.stop();
            let label = if let Some(d) = delay {
                self.awake.start(slint::TimerMode::SingleShot, d, move || {
                    if let Some(ui) = weak.upgrade() {
                        release(&ui)
                    }
                });
                format!("for {} min", d.as_secs() / 60)
            } else {
                "until stopped".into()
            };
            ui.set_awake_label(format!("{kind} awake {label}").into());
            return;
        }
        let Some(delay) = delay else {
            ui.set_util_status("Enter a delay from 1 to 1440 minutes.".into());
            return;
        };
        let program = if kind == "Launch" {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Application", &["exe"])
                .pick_file()
            else {
                return;
            };
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                return;
            }
            Some(path)
        } else {
            None
        };
        let summary = format!("{kind} in {} min", delay.as_secs() / 60);
        let desc = if let Some(p) = &program {
            format!("{summary}?\n{}", p.display())
        } else {
            format!("{summary}? Save any open work first.")
        };
        if !super::confirm("Schedule action", &desc) {
            return;
        }
        let kind = kind.to_string();
        self.scheduled
            .start(slint::TimerMode::SingleShot, delay, move || {
                let Some(ui) = weak.upgrade() else { return };
                ui.set_schedule_label("".into());
                let ok = match kind.as_str() {
                    "Lock" => unsafe { LockWorkStation() != 0 },
                    "Sleep" => unsafe { SetSuspendState(false, false, false) },
                    "Restart" | "Shut down" => {
                        let Some(sys) = std::env::var_os("SystemRoot") else {
                            return;
                        };
                        Command::new(
                            std::path::PathBuf::from(sys)
                                .join("System32")
                                .join("shutdown.exe"),
                        )
                        .args([if kind == "Restart" { "/r" } else { "/s" }, "/t", "0"])
                        .creation_flags(0x08000000)
                        .spawn()
                        .is_ok()
                    }
                    "Launch" => program
                        .as_ref()
                        .is_some_and(|p| Command::new(p).spawn().is_ok()),
                    _ => false,
                };
                ui.set_notice(
                    if ok {
                        "Scheduled action requested."
                    } else {
                        "Scheduled action failed."
                    }
                    .into(),
                );
            });
        ui.set_schedule_label(summary.into());
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn delays_are_bounded() {
        assert_eq!(super::duration("1440").unwrap().as_secs(), 86400);
        for s in ["0", "-1", "x", "1441", ""] {
            assert!(super::duration(s).is_none())
        }
    }
}
