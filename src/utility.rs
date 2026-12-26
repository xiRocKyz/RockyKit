mod storage;
use crate::{UtilityRow, Workbench, tools::SYSTEM_ACTIONS};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
struct Row {
    title: String,
    detail: String,
    value: String,
    button: String,
    bar: f32,
}
impl Row {
    fn file(title: String, path: &Path, n: u64) -> Self {
        Self {
            title,
            detail: path.to_string_lossy().into_owned(),
            value: storage::bytes(n),
            button: "Show".into(),
            bar: 0.,
        }
    }
}
struct Report {
    summary: String,
    rows: Vec<Row>,
}
impl Report {
    fn message(text: &str) -> Self {
        Self {
            summary: text.into(),
            rows: vec![],
        }
    }
    fn show(self, ui: &Workbench) {
        ui.set_util_status(self.summary.into());
        ui.set_util_rows(ModelRc::new(VecModel::from(
            self.rows
                .into_iter()
                .map(|r| UtilityRow {
                    title: r.title.into(),
                    detail: r.detail.into(),
                    value: r.value.into(),
                    bar: r.bar,
                    button: r.button.into(),
                })
                .collect::<Vec<_>>(),
        )));
    }
}

#[derive(Default)]
pub struct Session {
    stop: Option<Arc<AtomicBool>>,
    folder: Option<PathBuf>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Session {
    fn cancel(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Release)
        }
    }
    pub fn leave(&mut self, ui: &Workbench) {
        *self = Self::default();
        ui.set_util_busy(false);
        ui.set_util_rows(ModelRc::default());
        ui.set_util_choices(ModelRc::default());
        ui.set_util_path("".into());
        ui.set_util_status("".into());
    }
    pub fn open(&mut self, ui: &Workbench, id: &str) {
        let choices = SYSTEM_ACTIONS
            .iter()
            .filter(|a| a.0.starts_with("util-"))
            .map(|a| SharedString::from(a.1))
            .collect::<Vec<_>>();
        let Some(index) = SYSTEM_ACTIONS
            .iter()
            .filter(|a| a.0.starts_with("util-"))
            .position(|a| a.0 == id)
        else {
            return;
        };
        ui.set_util_choices(ModelRc::new(VecModel::from(choices)));
        ui.set_util_index(index as i32);
        ui.set_util_id(id.into());
        ui.set_util_hint(match id {
            "util-storage"=>"See space by category, largest top-level folders and individual files. Sizes include every file name.",
            _=>"Only nonempty files with matching sizes are hashed. Review SHA-256 matches in Explorer before removing any copies.",
        }.into());
    }
    fn worker(
        &mut self,
        ui: &Workbench,
        work: impl FnOnce(&AtomicBool) -> Report + Send + 'static,
    ) {
        self.cancel();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        ui.set_util_busy(true);
        ui.set_util_rows(ModelRc::default());
        ui.set_util_status("Working…".into());
        let weak = ui.as_weak();
        if std::thread::Builder::new()
            .name("utility".into())
            .spawn(move || {
                let result = work(&stop);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if !stop.load(Ordering::Acquire) {
                        ui.set_util_busy(false);
                        result.show(&ui);
                    }
                });
            })
            .is_err()
        {
            ui.set_util_busy(false);
            ui.set_util_status("Could not start worker.".into());
        }
    }
    pub fn action(&mut self, ui: &Workbench, action: &str, value: &str) {
        if action == "util-cancel" {
            self.cancel();
            ui.set_util_busy(false);
            ui.set_util_status("Cancelled.".into());
            return;
        }
        if ui.get_util_busy() {
            return;
        }
        let id = ui.get_util_id();
        match action {
            "util-folder" => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    ui.set_util_path(path.to_string_lossy().as_ref().into());
                    self.folder = Some(path);
                    Report::message("").show(ui)
                }
            }
            "util-scan" => {
                let Some(path) = self.folder.clone() else {
                    return;
                };
                self.worker(ui, move |stop| {
                    storage::scan(&path, id == "util-duplicates", stop)
                })
            }
            "util-row" => {
                let Some(row) = value
                    .parse()
                    .ok()
                    .and_then(|i| ui.get_util_rows().row_data(i))
                else {
                    return;
                };
                if row.button == "Show" && Path::new(row.detail.as_str()).exists() {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(format!("/select,{}", row.detail))
                        .spawn();
                }
            }
            _ => {}
        }
    }
}
