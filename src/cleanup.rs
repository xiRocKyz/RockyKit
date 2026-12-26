mod files;
use crate::{CleanupRow, Workbench};
use files::{Operation, Plan};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
struct Job {
    stop: AtomicBool,
    retired: AtomicBool,
    preview: Mutex<Option<Plan>>,
}

#[derive(Default)]
pub struct Session {
    drives: Vec<u8>,
    index: usize,
    ops: Vec<Operation>,
    job: Option<Arc<Job>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.retire()
    }
}

fn size(bytes: u64) -> String {
    for (unit, scale) in [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)] {
        if bytes >= scale {
            return format!("{:.1} {unit}", bytes as f64 / scale as f64);
        }
    }
    format!("{bytes} B")
}

fn rows(ops: &[Operation], plan: Option<&Plan>) -> ModelRc<CleanupRow> {
    ModelRc::new(VecModel::from(
        ops.iter()
            .enumerate()
            .map(|(index, op)| {
                let summary = match plan {
                    Some(plan) if op.selected => {
                        plan.rows[index].map_or_else(|| "Unavailable".into(), |c| size(c.bytes))
                    }
                    _ => String::new(),
                };
                CleanupRow {
                    id: index.to_string().into(),
                    name: op.kind.title().into(),
                    detail: op.kind.detail().into(),
                    selected: op.selected,
                    size: summary.into(),
                }
            })
            .collect::<Vec<_>>(),
    ))
}

fn preset(ops: &mut [Operation], name: &str) {
    for op in ops {
        op.selected = match name {
            "Minimal" => op.kind.minimal(),
            "Full" => true,
            "Reset" => false,
            _ => return,
        };
    }
}

impl Session {
    pub fn open(&mut self, ui: &Workbench) {
        if !self.drives.is_empty() {
            return;
        }
        self.drives = files::drives();
        ui.set_cleanup_drives(ModelRc::new(VecModel::from(
            self.drives
                .iter()
                .map(|d| SharedString::from(format!("{}:", char::from(*d))))
                .collect::<Vec<_>>(),
        )));
        self.select(ui, 0);
    }

    fn retire(&mut self) {
        if let Some(job) = self.job.take() {
            job.retired.store(true, Ordering::Release);
            job.stop.store(true, Ordering::Release);
        }
    }

    pub fn leave(&mut self, ui: &Workbench) {
        *self = Self::default();
        ui.set_cleanup_busy(false);
        ui.set_cleanup_ready(false);
        ui.set_cleanup_rows(ModelRc::default());
        ui.set_cleanup_drives(ModelRc::default());
        ui.set_cleanup_status("".into());
    }

    fn select(&mut self, ui: &Workbench, index: usize) {
        self.index = index;
        self.ops = self
            .drives
            .get(index)
            .map(|d| files::operations(*d))
            .unwrap_or_default();
        ui.set_cleanup_drive(index as i32);
        self.reset_preview(ui);
    }

    fn reset_preview(&mut self, ui: &Workbench) {
        self.retire();
        ui.set_cleanup_ready(false);
        ui.set_cleanup_rows(rows(&self.ops, None));
        let count = self.ops.iter().filter(|op| op.selected).count();
        ui.set_cleanup_selected(count as i32);
        ui.set_cleanup_status(
            if self.drives.is_empty() {
                "No local drives available."
            } else if self.ops.len() == 1 && count == 0 {
                "Only the Recycle Bin applies to this drive."
            } else if count == 0 {
                "Choose at least one operation."
            } else {
                "Scan to estimate space on this drive."
            }
            .into(),
        );
    }

    pub fn action(&mut self, ui: &Workbench, action: &str, value: &str) {
        if ui.get_cleanup_busy() {
            if action == "cleanup-cancel"
                && let Some(job) = &self.job
            {
                job.stop.store(true, Ordering::Release);
                ui.set_cleanup_status("Stopping…".into());
            }
            return;
        }
        let Some(&letter) = self.drives.get(self.index) else {
            return;
        };
        match action {
            "cleanup-drive" => {
                if let Some(index) = self
                    .drives
                    .iter()
                    .position(|d| format!("{}:", char::from(*d)) == value)
                    && index != self.index
                {
                    self.select(ui, index)
                }
            }
            "cleanup-preset" => {
                preset(&mut self.ops, value);
                self.reset_preview(ui);
            }
            "cleanup-toggle" => {
                if let Some(op) = value
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| self.ops.get_mut(i))
                {
                    op.selected = !op.selected;
                    self.reset_preview(ui);
                }
            }
            "cleanup-scan" if self.ops.iter().any(|op| op.selected) => {
                self.reset_preview(ui);
                self.start(ui, letter, None);
            }
            "cleanup-delete" if ui.get_cleanup_ready() => {
                let Some(job) = &self.job else { return };
                let Some(plan) = job.preview.lock().ok().and_then(|mut p| p.take()) else {
                    return;
                };
                let categories = self
                    .ops
                    .iter()
                    .zip(&plan.rows)
                    .filter(|(_, count)| count.is_some_and(|c| c.items > 0))
                    .map(|(op, _)| op.kind.title())
                    .collect::<Vec<_>>()
                    .join("\n");
                let warning =
                    if self.ops.iter().zip(&plan.rows).any(|(op, c)| {
                        op.kind == files::Kind::Bin && c.is_some_and(|c| c.items > 0)
                    }) {
                        "\n\nThis includes everything currently in your Recycle Bin on this drive."
                    } else {
                        ""
                    };
                let message = format!(
                    "Permanently delete {} items on {}: ({} estimated)?\n\n{categories}{warning}\n\nThis cannot be undone.",
                    plan.total.items,
                    char::from(letter),
                    size(plan.total.bytes)
                );
                if rfd::MessageDialog::new()
                    .set_title("Confirm cleanup")
                    .set_description(message)
                    .set_level(rfd::MessageLevel::Warning)
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    != rfd::MessageDialogResult::Yes
                {
                    if let Ok(mut preview) = job.preview.lock() {
                        *preview = Some(plan)
                    }
                    return;
                }
                self.reset_preview(ui);
                self.start(ui, letter, Some(plan));
            }
            _ => {}
        }
    }

    fn start(&mut self, ui: &Workbench, letter: u8, plan: Option<Plan>) {
        let ops = self.ops.clone();
        ui.set_cleanup_busy(true);
        ui.set_cleanup_status(
            if plan.is_some() {
                "Removing reviewed items…"
            } else {
                "Scanning selected locations…"
            }
            .into(),
        );
        let job = Arc::new(Job::default());
        self.job = Some(job.clone());
        let weak = ui.as_weak();
        let worker = std::thread::Builder::new()
            .name("drive-cleanup".into())
            .spawn(move || {
                let (message, review) = run(letter, &ops, plan, &job.stop);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if job.retired.load(Ordering::Acquire) {
                        return;
                    }
                    ui.set_cleanup_busy(false);
                    ui.set_cleanup_status(message.into());
                    if let Some(plan) = review {
                        ui.set_cleanup_rows(rows(&ops, Some(&plan)));
                        if plan.total.items > 0
                            && let Ok(mut preview) = job.preview.lock()
                        {
                            *preview = Some(plan);
                            ui.set_cleanup_ready(true);
                        }
                    }
                });
            });
        if worker.is_err() {
            ui.set_cleanup_busy(false);
            ui.set_cleanup_status("The cleanup worker could not start.".into());
        }
    }
}

fn run(
    letter: u8,
    ops: &[Operation],
    reviewed: Option<Plan>,
    stop: &AtomicBool,
) -> (String, Option<Plan>) {
    if let Some(plan) = reviewed {
        let count = plan.total.items;
        let done = plan.execute(stop);
        let prefix = if stop.load(Ordering::Acquire) {
            "Stopped. "
        } else {
            ""
        };
        let message = format!(
            "{prefix}Removed {} items ({}). {} skipped.",
            done.items,
            size(done.bytes),
            count - done.items
        );
        return (message, None);
    }
    let review = Plan::scan(letter, ops, stop);
    if stop.load(Ordering::Acquire) {
        return ("Scan cancelled.".into(), None);
    }
    let Some(plan) = review else {
        return (
            "Drive unavailable. Reopen Cleanup to refresh drives.".into(),
            None,
        );
    };
    let mut message = format!(
        "{} items · {} estimated.",
        plan.total.items,
        size(plan.total.bytes)
    );
    if plan.incomplete {
        message
            .push_str(" Partial scan. Some items were inaccessible or exceeded the scan limits.");
    }
    (message, Some(plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_only_change_selection_and_reset_clears_everything() {
        let mut ops = files::operations(b'C');
        preset(&mut ops, "Full");
        assert!(ops.iter().all(|op| op.selected));
        preset(&mut ops, "Minimal");
        assert!(ops.iter().all(|op| op.selected == op.kind.minimal()));
        assert!(
            ops.iter()
                .any(|op| op.kind == files::Kind::Bin && !op.selected)
        );
        preset(&mut ops, "Reset");
        assert!(ops.iter().all(|op| !op.selected));
    }
}
