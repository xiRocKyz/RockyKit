use crate::{
    Item, Paint, Workbench,
    exports::{ExportTool, FileKind},
    settings::{Accent, Motion, Settings, Theme},
    tools::{self, TOOLS, Tool},
};
use slint::winit_030::{WinitWindowAccessor, winit::window::Theme as SystemTheme};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone)]
pub struct Draft {
    pub text: String,
    pub second: String,
    pub mode: usize,
    generated: Option<Result<String, String>>,
}
pub struct State {
    #[cfg(windows)]
    desktop: crate::utility::desktop::Desktop,
    #[cfg(windows)]
    timers: crate::utility::timing::Timers,
    #[cfg(windows)]
    utility: crate::utility::Session,
    #[cfg(windows)]
    file_drafts: HashMap<&'static str, crate::utility::FileDraft>,
    #[cfg(windows)]
    cleanup: crate::cleanup::Session,
    pub prefs: Settings,
    path: Option<PathBuf>,
    history: Vec<String>,
    at: usize,
    tabs: Vec<&'static str>,
    drafts: HashMap<&'static str, Draft>,
    export_inputs: HashMap<&'static str, Vec<PathBuf>>,
    search_labels: Vec<String>,
    local_file_job: Option<(&'static str, usize)>,
    pub system_dark: bool,
    quit_after_job: bool,
    pub cancel: Option<Arc<AtomicBool>>,
}
fn tool(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(v)).into()
}
impl State {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            #[cfg(windows)]
            cleanup: Default::default(),
            #[cfg(windows)]
            utility: Default::default(),
            #[cfg(windows)]
            file_drafts: Default::default(),
            #[cfg(windows)]
            desktop: Default::default(),
            #[cfg(windows)]
            timers: Default::default(),
            prefs: path.as_deref().map(Settings::load).unwrap_or_default(),
            path,
            history: vec!["home".into()],
            at: 0,
            tabs: Vec::new(),
            drafts: HashMap::new(),
            export_inputs: HashMap::new(),
            search_labels: TOOLS
                .iter()
                .map(|t| format!("{} {} {}", t.name, t.group, t.keywords).to_lowercase())
                .collect(),
            local_file_job: None,
            system_dark: false,
            quit_after_job: false,
            cancel: None,
        }
    }
    fn page(&self) -> &str {
        &self.history[self.at]
    }
    fn save(&self, ui: &Workbench) {
        if self
            .path
            .as_ref()
            .is_none_or(|p| self.prefs.save(p).is_err())
        {
            ui.set_notice("Preferences available for this session only.".into())
        }
    }
    pub fn appearance(&self, ui: &Workbench) {
        ui.invoke_sync_theme(match self.prefs.theme {
            Theme::System => self.system_dark,
            Theme::Dark => true,
            Theme::Light => false,
        });
        ui.set_appearance(format!("{:?}", self.prefs.theme).into());
        ui.set_movement(format!("{:?}", self.prefs.motion).into());
        let motion = match self.prefs.motion {
            Motion::Disabled => 2,
            Motion::Reduced => 1,
            Motion::Full => {
                if crate::platform::system_motion() {
                    0
                } else {
                    2
                }
            }
        };
        ui.global::<Paint>().set_motion(motion);
        ui.set_collapsed(self.prefs.collapsed);
        ui.global::<Paint>().set_compact(self.prefs.compact);
        ui.global::<Paint>()
            .set_accent_name(format!("{:?}", self.prefs.accent).into());
    }
    fn row(&self, t: &Tool) -> Item {
        Item {
            id: t.id.into(),
            name: t.name.into(),
            detail: t.group.into(),
            pinned: self.prefs.pins.iter().any(|id| id == t.id),
        }
    }
    pub fn catalog(&self, ui: &Workbench) {
        let query = bounded(&ui.get_filter_text(), 128);
        if ui.get_filter_text() != query {
            ui.set_filter_text(query.as_str().into());
        }
        let query = query.to_lowercase();
        let cat = ui.get_category();
        let mut rows: Vec<_> = TOOLS
            .iter()
            .zip(&self.search_labels)
            .filter(|(t, label)| {
                (cat == "All" || t.group == cat.as_str())
                    && (query.is_empty() || tools::matches_folded(&query, label))
                    && match self.page() {
                        "pinned" => self.prefs.pins.iter().any(|id| id == t.id),
                        "recent" => self.prefs.recent.iter().any(|id| id == t.id),
                        _ => true,
                    }
            })
            .map(|(t, _)| self.row(t))
            .collect();
        if self.page() == "recent" {
            rows.sort_by_key(|t| self.prefs.recent.iter().position(|id| id == t.id.as_str()))
        }
        ui.set_catalog(model(rows));
    }

    fn shortcuts(&self, ui: &Workbench) {
        let mut quick = Vec::with_capacity(3);
        let (label, ids) = if !self.prefs.pins.is_empty() {
            ("Pinned", &self.prefs.pins)
        } else {
            ("Recent", &self.prefs.recent)
        };
        quick.extend(
            ids.iter()
                .take(3)
                .filter_map(|id| tool(id))
                .map(|t| self.row(t)),
        );
        if quick.is_empty() {
            ui.set_quick_title("Quick access".into());
            quick.extend(
                ["json", "pdf-pages", "video-trim"]
                    .into_iter()
                    .filter_map(tool)
                    .map(|t| self.row(t)),
            );
        } else {
            ui.set_quick_title(label.into());
        }
        ui.set_quick(model(quick));
    }

    fn select_tab(&self, ui: &Workbench) {
        if let Some(position) = self.tabs.iter().position(|id| *id == self.page()) {
            ui.set_active_tab(position as i32);
        }
    }

    fn update_tabs(&self, ui: &Workbench) {
        ui.set_tabs(model(
            self.tabs
                .iter()
                .filter_map(|id| tool(id))
                .map(|t| self.row(t))
                .collect(),
        ));
    }
    pub fn commands(&self, ui: &Workbench) {
        let q = bounded(&ui.get_query(), 128);
        if ui.get_query() != q {
            ui.set_query(q.as_str().into());
        }
        let q = q.to_lowercase();
        let mut rows: Vec<_> = TOOLS
            .iter()
            .zip(&self.search_labels)
            .filter(|(_, label)| q.is_empty() || tools::matches_folded(&q, label))
            .map(|(t, _)| self.row(t))
            .collect();
        rows.sort_by_key(|t| {
            self.prefs
                .recent
                .iter()
                .position(|id| id == t.id.as_str())
                .unwrap_or(TOOLS.len())
        });
        for &(id, name, keywords) in tools::system_actions() {
            if tools::matches(&q, name) || tools::matches(&q, keywords) {
                rows.push(Item {
                    id: id.into(),
                    name: name.into(),
                    detail: "System".into(),
                    ..Default::default()
                });
            }
        }
        for (id, name) in [
            ("home", "Workbench"),
            ("pinned", "Pinned tools"),
            ("recent", "Recently used"),
            ("settings", "Settings"),
            ("theme:Light", "Use light theme"),
            ("theme:Dark", "Use dark theme"),
            ("theme:System", "Use system theme"),
        ] {
            if tools::matches(&q, name) {
                rows.push(Item {
                    id: id.into(),
                    name: name.into(),
                    detail: "Action".into(),
                    ..Default::default()
                })
            }
        }
        ui.set_commands(model(rows));
    }
    pub fn go(&mut self, ui: &Workbench, id: &str) {
        if tool(id).is_none()
            && !matches!(id, "home" | "recent" | "pinned" | "settings")
            && !tools::system_actions().any(|entry| entry.0 == id)
        {
            return;
        }
        if id == self.page() && id.starts_with("util-") {
            return;
        }
        if id != self.page() {
            self.history.truncate(self.at + 1);
            self.history.push(id.to_owned());
            if self.history.len() > 128 {
                self.history.remove(0);
            }
            self.at = self.history.len() - 1;
        }
        self.show(ui);
    }
    fn utility_menu(&self, ui: &Workbench) {
        let query = bounded(&ui.get_filter_text(), 128);
        if ui.get_filter_text() != query {
            ui.set_filter_text(query.as_str().into());
        }
        let query = query.to_lowercase();
        let mut groups = Vec::new();
        for &(name, entries) in tools::UTILITY_GROUPS {
            let items: Vec<_> = entries
                .iter()
                .filter(|(_, title, keywords)| {
                    if query.is_empty() {
                        return true;
                    }
                    let title = title.to_lowercase();
                    let name = name.to_lowercase();
                    query.split_whitespace().all(|term| {
                        title.contains(term) || name.contains(term) || keywords.contains(term)
                    })
                })
                .map(|&(id, title, _)| Item {
                    id: id.into(),
                    name: title.into(),
                    ..Default::default()
                })
                .collect();
            if !items.is_empty() {
                groups.push(crate::UtilityGroup {
                    name: name.into(),
                    items: model(items),
                });
            }
        }
        ui.set_utility_groups(model(groups));
    }

    fn show(&mut self, ui: &Workbench) {
        let (page, tab) = match self.page() {
            "sys-cleanup" => ("system", "cleanup"),
            "sys-game" => ("system", "game"),
            "sys-utilities" => ("system", "utilities"),
            key if key.starts_with("util-") && tool(key).is_none() => ("system", "utilities"),
            other => (other, "hdr"),
        };
        let page = page.to_owned();
        if ui.get_page() == "system"
            && (page != "system"
                || ui.get_system_tab() != tab
                || ui.get_system_tab() == "utilities")
        {
            crate::hdr::ui::leave(ui);
            #[cfg(windows)]
            self.cleanup.leave(ui);
        }
        #[cfg(windows)]
        if !ui.get_util_id().is_empty() {
            if let Some(t) = tool(&ui.get_util_id()).filter(|t| self.tabs.contains(&t.id)) {
                self.file_drafts.insert(t.id, self.utility.take_draft(ui));
            }
            self.utility.leave(ui);
        }
        ui.set_utility_groups(ModelRc::default());
        ui.set_system_tab(tab.into());
        ui.set_page(page.as_str().into());
        ui.invoke_reset_view();
        ui.set_filter_text("".into());
        ui.set_category("All".into());
        ui.set_notice("".into());
        ui.set_output("".into());
        ui.set_invalid(false);
        ui.set_can_back(self.at > 0);
        ui.set_can_forward(self.at + 1 < self.history.len());
        if self.page() == "sys-utilities" {
            self.utility_menu(ui);
        } else if self.page().starts_with("util-") {
            #[cfg(windows)]
            {
                let id = self.page().to_string();
                self.utility.open(ui, &id);
                self.desktop.show(ui);
                if let Some(draft) = self.file_drafts.remove(id.as_str()) {
                    self.utility.restore_draft(ui, draft);
                }
            }
        } else if page == "system" && tab == "cleanup" {
            #[cfg(windows)]
            self.cleanup.open(ui);
            #[cfg(not(windows))]
            ui.set_cleanup_status("Cleanup is available on Windows.".into());
        } else if page == "system" {
            crate::hdr::ui::refresh(ui);
        }
        if let Some(t) = tool(&page) {
            if !self.tabs.contains(&t.id) {
                self.tabs.push(t.id);
                self.update_tabs(ui);
            }
            self.select_tab(ui);
            self.prefs.recent.retain(|id| id != t.id);
            self.prefs.recent.insert(0, page);
            self.save(ui);
            ui.set_tool_name(t.name.into());
            ui.set_tool_group(t.group.into());
            ui.set_tool_copy(t.description.into());
            if !t.id.starts_with("util-") {
                let d = self.drafts.entry(t.id).or_insert_with(|| Draft {
                    text: t.initial.into(),
                    second: t.second.into(),
                    mode: 0,
                    generated: match t.id {
                        "uuid" => Some(crate::text_tools::uuid()),
                        "password" => Some(crate::text_more::password(t.initial, false)),
                        _ => None,
                    },
                });
                ui.set_source(d.text.as_str().into());
                ui.set_secondary(d.second.as_str().into());
                ui.set_mode(d.mode as i32);
                ui.set_modes(model(
                    t.modes.iter().map(|s| SharedString::from(*s)).collect(),
                ));
                self.result(ui);
            }
        } else {
            ui.set_source("".into());
            ui.set_secondary("".into());
        }
        let export_tool = ExportTool::from_id(self.page());
        ui.set_export_page(export_tool.is_some());
        ui.set_export_fileless(
            export_tool
                .as_ref()
                .is_some_and(|tool| !tool.requires_files()),
        );
        let (primary, secondary) =
            export_tool
                .as_ref()
                .map(ExportTool::fields)
                .unwrap_or_else(|| {
                    (
                        "",
                        match self.page() {
                            "type" => "Root size (px)",
                            "typography" => "Element and root font sizes (px)",
                            "cipher" => "Caesar shift",
                            "contrast" => "Background hex",
                            "regex" => "Regular expression",
                            "text-diff" => "Revised text",
                            "line-height" => "Line-height multiplier",
                            "timecode" => "Frame rate (fps)",
                            "time-convert" => "Target UTC offset (±HH:MM)",
                            "meta-tags" => "Description",
                            "gradient" => "Linear angle (degrees)",
                            _ => "",
                        },
                    )
                });
        ui.set_primary_label(primary.into());
        ui.set_secondary_label(secondary.into());
        ui.set_drop_prompt(
            export_tool
                .as_ref()
                .map(ExportTool::drop_prompt)
                .unwrap_or_default()
                .into(),
        );
        ui.set_export_multiple(export_tool.is_some_and(|tool| tool.multiple()));
        self.show_export_inputs(ui);
        if matches!(self.page(), "home" | "recent" | "pinned") {
            self.catalog(ui);
            if self.page() == "home" {
                self.shortcuts(ui);
            }
        }
    }

    pub fn export_inputs(&self, id: &str) -> &[PathBuf] {
        self.export_inputs.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    fn show_export_inputs(&self, ui: &Workbench) {
        let paths = self.export_inputs(self.page());
        ui.set_export_ready(
            ExportTool::from_id(self.page())
                .is_some_and(|tool| tool.validate_inputs(paths).is_ok()),
        );
        ui.set_export_files(model(
            paths
                .iter()
                .enumerate()
                .filter_map(|(index, path)| {
                    let name = path.file_name()?.to_string_lossy();
                    if self.page() == "image-watermark" {
                        let role = if index == 0 { "Base" } else { "Watermark" };
                        Some(format!("{role} · {name}").into())
                    } else {
                        Some(SharedString::from(name.as_ref()))
                    }
                })
                .collect(),
        ));
    }

    pub fn stage_export(&mut self, ui: &Workbench, tool: ExportTool, mut paths: Vec<PathBuf>) {
        if tool.id != "image-watermark" {
            paths.sort();
        }
        paths.dedup();
        if let Err(message) = tool.validate_selection(&paths) {
            ui.set_notice(message.into());
            return;
        }
        if tool.id == "subtitle-burn" && paths.len() == 1 {
            let kind = FileKind::of(&paths[0]);
            paths.extend(
                self.export_inputs(tool.id)
                    .iter()
                    .filter(|path| FileKind::of(path) != kind)
                    .cloned(),
            );
            paths.sort();
        }
        self.export_inputs.insert(tool.id, paths);
        if self.page() == tool.id {
            ui.set_notice("".into());
            self.show_export_inputs(ui);
        } else {
            self.go(ui, tool.id);
        }
    }

    pub fn drop_files(&mut self, ui: &Workbench, paths: Vec<PathBuf>) {
        ui.set_dragging(false);
        #[cfg(windows)]
        if self.page().starts_with("util-") && tool(self.page()).is_some() {
            return self.utility.drop_files(ui, paths);
        }
        match crate::file_drop::destination(self.page(), &paths) {
            Ok("image") => self.image(ui, paths.into_iter().next().unwrap()),
            Ok(id @ ("file-inspect" | "table-data" | "zip-list")) => {
                self.open_local_file(ui, id, paths.into_iter().next().unwrap());
            }
            Ok("image-watermark") => {
                let mut paths = paths;
                paths.sort();
                self.stage_export(ui, ExportTool::from_id("image-watermark").unwrap(), paths);
            }
            Ok(id) => self.stage_export(ui, ExportTool::from_id(id).unwrap(), paths),
            Err(message) => ui.set_notice(message.into()),
        }
    }
    fn result(&self, ui: &Workbench) {
        let Some(t) = tool(self.page()) else { return };
        if t.id == "image" || ExportTool::from_id(t.id).is_some() {
            return;
        }
        let Some(d) = self.drafts.get(t.id) else {
            return;
        };
        if t.id == "contrast" {
            for (v, fore) in [(&d.text, true), (&d.second, false)] {
                if let Ok([r, g, b]) = tools::rgb(v) {
                    let col = slint::Color::from_rgb_u8(r, g, b);
                    if fore {
                        ui.set_foreground(col)
                    } else {
                        ui.set_backdrop(col)
                    }
                }
            }
        }
        let rendered;
        let result = if let Some(result) = &d.generated {
            result
        } else {
            rendered = tools::render(t.id, &d.text, &d.second, d.mode);
            &rendered
        };
        ui.set_invalid(result.is_err());
        ui.set_output(result.as_ref().unwrap_or_else(|e| e).as_str().into());
    }
    pub fn init(&mut self, ui: &Workbench) {
        self.system_dark = ui
            .window()
            .with_winit_window(|w| w.theme() == Some(SystemTheme::Dark))
            .unwrap_or(false);
        self.appearance(ui);
        let mut cats = vec!["All"];
        for t in TOOLS {
            if !cats.contains(&t.group) {
                cats.push(t.group)
            }
        }
        ui.set_categories(model(
            cats.into_iter()
                .map(|group| Item {
                    name: group.into(),
                    detail: TOOLS
                        .iter()
                        .filter(|t| group == "All" || t.group == group)
                        .count()
                        .to_string()
                        .into(),
                    ..Default::default()
                })
                .collect(),
        ));
        self.show(ui);
    }
    pub fn action(&mut self, ui: &Workbench, action: &str, value: &str) {
        match action {
            #[cfg(windows)]
            "util-awake" | "util-schedule" | "util-awake-stop" | "util-schedule-stop" => {
                self.timers.edit(ui, action, value)
            }
            #[cfg(windows)]
            a if a.starts_with("clip-")
                || matches!(
                    a,
                    "pin-toggle" | "pin-now" | "preview-toggle" | "preview-selected"
                ) =>
            {
                if a == "preview-selected" && ui.get_util_busy() {
                    ui.set_notice(
                        "Finish the current utility task before opening Quick Preview.".into(),
                    );
                    return;
                }
                if let Some(p) = self.desktop.action(ui, a, value) {
                    self.go(ui, "util-preview");
                    ui.window().set_minimized(false);
                    self.utility.quick(ui, p);
                }
            }
            #[cfg(windows)]
            a if a.starts_with("util-") && self.page().starts_with("util-") => {
                self.utility.action(ui, a, value)
            }
            #[cfg(windows)]
            a if a.starts_with("cleanup-") && self.page() == "sys-cleanup" => {
                self.cleanup.action(ui, a, value)
            }
            "go" => self.go(ui, value),
            "command" => {
                if let Some(theme) = value.strip_prefix("theme:") {
                    self.action(ui, "theme", theme)
                } else {
                    self.go(ui, value)
                }
            }
            "query" => self.commands(ui),
            "release-commands" => ui.set_commands(ModelRc::default()),
            "filter" if self.page() == "sys-utilities" => self.utility_menu(ui),
            "filter" => self.catalog(ui),
            "category" => {
                ui.set_category(value.into());
                self.catalog(ui)
            }
            "compact" => {
                self.prefs.compact = !self.prefs.compact;
                self.appearance(ui);
                self.save(ui);
            }
            "accent" => {
                self.prefs.accent = match value {
                    "Lime" => Accent::Lime,
                    "Ice" => Accent::Ice,
                    "Ember" => Accent::Ember,
                    "Iris" => Accent::Iris,
                    _ => return,
                };
                self.appearance(ui);
                self.save(ui);
            }
            "pin" => {
                if let Some(t) = tool(value) {
                    if self.prefs.pins.iter().any(|id| id == value) {
                        self.prefs.pins.retain(|id| id != value)
                    } else {
                        self.prefs.pins.push(t.id.into())
                    }
                    self.save(ui);
                    self.catalog(ui);
                    self.shortcuts(ui);
                }
            }
            "rail" => {
                self.prefs.collapsed = !self.prefs.collapsed;
                self.appearance(ui);
                self.save(ui);
            }
            "theme" => {
                self.prefs.theme = match value {
                    "Light" => Theme::Light,
                    "Dark" => Theme::Dark,
                    _ => Theme::System,
                };
                self.appearance(ui);
                self.save(ui);
            }
            "motion" => {
                self.prefs.motion = match value {
                    "Disabled" => Motion::Disabled,
                    "Reduced" => Motion::Reduced,
                    _ => Motion::Full,
                };
                self.appearance(ui);
                self.save(ui);
            }
            "clear" => {
                self.prefs.recent.clear();
                self.save(ui);
                ui.set_notice("Recent tools cleared.".into());
            }
            "back" if self.at > 0 => {
                self.at -= 1;
                self.show(ui);
            }
            "forward" if self.at + 1 < self.history.len() => {
                self.at += 1;
                self.show(ui);
            }
            "close" => {
                self.tabs.retain(|id| *id != value);
                self.update_tabs(ui);
                self.select_tab(ui);
                self.drafts.remove(value);
                #[cfg(windows)]
                self.file_drafts.remove(value);
                self.export_inputs.remove(value);
                if self.local_file_job.is_some_and(|(id, _)| id == value) {
                    self.cancel_job();
                }
                if value == "image" && !ui.get_export_running() {
                    self.cancel_job();
                    ui.set_preview(Default::default());
                    ui.set_has_preview(false);
                    ui.set_image_info("".into());
                    ui.set_image_name("".into());
                }
                if value == self.page() {
                    let next = self.tabs.last().copied().unwrap_or("home");
                    self.go(ui, next)
                }
            }
            "swap-watermark" if self.page() == "image-watermark" => {
                if let Some(paths) = self.export_inputs.get_mut("image-watermark")
                    && paths.len() == 2
                {
                    paths.swap(0, 1);
                    ui.set_notice("".into());
                    self.show_export_inputs(ui);
                }
            }
            "clear-export-inputs" => {
                self.export_inputs.remove(ui.get_page().as_str());
                ui.set_notice("".into());
                self.show_export_inputs(ui);
            }
            "new-uuid" if self.page() == "uuid" => {
                if let Some(draft) = self.drafts.get_mut("uuid") {
                    draft.generated = Some(crate::text_tools::uuid());
                    self.result(ui);
                }
            }
            "new-password" if self.page() == "password" => {
                if let Some(draft) = self.drafts.get_mut("password") {
                    draft.generated =
                        Some(crate::text_more::password(&draft.text, draft.mode == 1));
                    self.result(ui);
                }
            }
            "mode" | "edit" => {
                if let Some(t) = tool(self.page()) {
                    if self.local_file_job.is_some_and(|(id, _)| id == t.id) {
                        self.cancel_job();
                    }
                    if let Some(d) = self.drafts.get_mut(t.id) {
                        if action == "edit" {
                            let text = ui.get_source();
                            let second = ui.get_secondary();
                            d.text = bounded(&text, 65536);
                            d.second = bounded(
                                &second,
                                match t.id {
                                    "text-diff" => 65536,
                                    "regex" => 4096,
                                    "meta-tags" => 2048,
                                    _ => 64,
                                },
                            );
                            if d.text.as_str() != text.as_str() {
                                ui.set_source(d.text.as_str().into());
                                ui.set_notice("Input limited to 65,536 UTF-16 units.".into())
                            }
                            if d.second.as_str() != second.as_str() {
                                ui.set_secondary(d.second.as_str().into());
                            }
                        } else if t.id == "contrast" && value == "Swap colours" {
                            std::mem::swap(&mut d.text, &mut d.second);
                            ui.set_source(d.text.as_str().into());
                            ui.set_secondary(d.second.as_str().into());
                        } else if let Some(i) = t.modes.iter().position(|name| *name == value) {
                            d.mode = i;
                            ui.set_mode(i as i32)
                        }
                        if t.id == "password" {
                            d.generated = Some(Ok(String::new()));
                        }
                        self.result(ui);
                    }
                }
            }
            "drag" => {
                ui.window().with_winit_window(|w| w.drag_window().ok());
            }
            "quit" => {
                #[cfg(windows)]
                self.utility.leave(ui);
                self.cancel_job();
                if self.cancel.is_some() {
                    self.quit_after_job = true;
                } else {
                    let _ = slint::quit_event_loop();
                }
            }
            "cancel" => {
                self.cancel_job();
                ui.set_task_state("Cancelling task…".into());
            }
            "finished" => {
                self.cancel = None;
                if self.quit_after_job {
                    let _ = slint::quit_event_loop();
                }
            }
            _ => {}
        }
    }
    fn cancel_job(&self) {
        if let Some(c) = &self.cancel {
            c.store(true, Ordering::Relaxed)
        }
    }

    fn open_local_file(&mut self, ui: &Workbench, id: &'static str, path: PathBuf) {
        if self.cancel.is_some() {
            ui.set_notice("A task is already running.".into());
            return;
        }
        self.go(ui, id);
        let draft = self.drafts.get_mut(id).unwrap();
        let mode = if id == "table-data" {
            match crate::file_drop::table_mode(&path) {
                Some(1) if draft.mode == 3 => 3,
                mode => mode.unwrap_or(0),
            }
        } else {
            draft.generated = None;
            ui.set_invalid(false);
            ui.set_output("".into());
            0
        };
        self.local_file_job = Some((id, mode));
        let token = Arc::new(AtomicBool::new(false));
        self.cancel = Some(token.clone());
        ui.set_busy(true);
        ui.set_progress(0);
        ui.set_task_state("Reading file…".into());
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let result = if token.load(Ordering::Relaxed) {
                Err("File reading cancelled.")
            } else {
                match id {
                    "table-data" => crate::local_file::read_table(&path),
                    "zip-list" => crate::archive::inspect(&path),
                    _ => crate::local_file::inspect(&path),
                }
            };
            let _ = weak.upgrade_in_event_loop(move |ui| match result {
                Ok(report) => ui.invoke_local_file_loaded(report.into(), true),
                Err(message) => ui.invoke_local_file_loaded(message.into(), false),
            });
        });
    }

    pub fn local_file_loaded(&mut self, ui: &Workbench, text: &str, success: bool) {
        let Some((id, mode)) = self.local_file_job.take() else {
            return;
        };
        let cancelled = self
            .cancel
            .as_ref()
            .is_some_and(|token| token.load(Ordering::Relaxed));
        let message = if cancelled {
            "File reading cancelled."
        } else if success {
            "File loaded."
        } else {
            text
        };
        if !cancelled && let Some(draft) = self.drafts.get_mut(id) {
            if id == "table-data" {
                if success {
                    draft.text = text.into();
                    draft.mode = mode;
                    if self.page() == id {
                        ui.set_notice("".into());
                        ui.set_source(text.into());
                        ui.set_mode(mode as i32);
                    }
                } else if self.page() == id {
                    ui.set_notice(text.into());
                }
            } else {
                draft.generated = Some(if success {
                    Ok(text.into())
                } else {
                    Err(text.into())
                });
            }
            if self.page() == id {
                self.result(ui);
            }
        }
        ui.set_busy(false);
        ui.set_progress(if success && !cancelled { 100 } else { 0 });
        ui.set_task_state(message.into());
        self.action(ui, "finished", "");
    }

    pub fn image(&mut self, ui: &Workbench, path: PathBuf) {
        if self.cancel.is_some() {
            ui.set_notice("An image is already processing.".into());
            return;
        }
        self.go(ui, "image");
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Image")
            .to_string();
        ui.set_image_name(name.into());
        ui.set_has_preview(false);
        ui.set_preview(Default::default());
        ui.set_image_info("".into());
        ui.set_busy(true);
        ui.set_progress(0);
        ui.set_task_state("Reading image…".into());
        let token = Arc::new(AtomicBool::new(false));
        self.cancel = Some(token.clone());
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let result = crate::images::inspect(&path, &token, |progress| {
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_progress(progress);
                    ui.set_task_state(format!("Inspecting image · {progress}%").into());
                });
            });
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_busy(false);
                if token.load(Ordering::Relaxed) {
                    ui.set_task_state("Inspection cancelled.".into());
                } else {
                    match result {
                        Ok(p) => {
                            let (w, h) = p.pixels.dimensions();
                            let buffer =
                                slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                                    p.pixels.as_raw(),
                                    w,
                                    h,
                                );
                            ui.set_preview(slint::Image::from_rgba8(buffer));
                            ui.set_has_preview(true);
                            ui.set_image_info(p.summary.into());
                            ui.set_progress(100);
                            ui.set_task_state("Image inspection complete.".into());
                        }
                        Err(e) => {
                            ui.set_image_info(e.as_str().into());
                            ui.set_task_state(e.into());
                        }
                    }
                }
                ui.invoke_action("finished".into(), "".into());
            });
        });
    }
}
fn bounded(s: &str, max: usize) -> String {
    let mut n = 0;
    let end = s
        .char_indices()
        .find_map(|(i, c)| {
            n += c.len_utf16();
            (n > max).then_some(i)
        })
        .unwrap_or(s.len());
    s[..end].into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_unicode() {
        assert_eq!(bounded("a🌋b", 2), "a");
        assert_eq!(bounded("a🌋b", 3), "a🌋");
    }
}

#[cfg(test)]
mod native_workbench {
    use super::*;
    use slint::Model;
    #[test]
    fn navigation_drafts_search_pins_and_settings() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = Workbench::new().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let mut s = State::new(Some(tmp.path().join("settings.json")));
        s.go(&ui, "words");
        ui.set_source("a b".into());
        s.action(&ui, "edit", "");
        assert!(ui.get_output().contains("Words     2"));
        s.go(&ui, "json");
        s.action(&ui, "back", "");
        assert_eq!(ui.get_source(), "a b");
        s.action(&ui, "pin", "json");
        s.go(&ui, "pinned");
        assert_eq!(ui.get_catalog().row_count(), 1);
        ui.set_query("jsn".into());
        s.commands(&ui);
        assert_eq!(ui.get_commands().row_data(0).unwrap().id, "json");
        s.action(&ui, "theme", "Dark");
        assert!(ui.global::<Paint>().get_dark());
        s.action(&ui, "close", "words");
        s.go(&ui, "words");
        assert_eq!(ui.get_source(), "");

        s.go(&ui, "home");
        s.drop_files(&ui, vec!["02.PDF".into(), "01.pdf".into()]);
        assert_eq!(ui.get_page(), "pdf-merge");
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "01.pdf");
        assert_eq!(ui.get_export_files().row_data(1).unwrap(), "02.PDF");
        s.drop_files(&ui, vec!["wrong.mp4".into()]);
        assert_eq!(ui.get_export_files().row_count(), 2);
        assert!(!ui.get_notice().is_empty());
        s.go(&ui, "video-trim");
        s.drop_files(&ui, vec!["clip.MOV".into()]);
        assert_eq!(ui.get_page(), "video-trim");
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "clip.MOV");
        s.go(&ui, "pdf-merge");
        assert_eq!(ui.get_export_files().row_count(), 2);
        s.action(&ui, "close", "video-trim");
        s.go(&ui, "video-trim");
        assert_eq!(ui.get_export_files().row_count(), 0);
        s.go(&ui, "home");
        s.drop_files(&ui, vec!["default.webm".into()]);
        assert_eq!(ui.get_page(), "video-gif");
        assert_eq!(ui.get_export_files().row_count(), 1);

        s.go(&ui, "home");
        let state = Rc::new(std::cell::RefCell::new(s));
        let batch = Rc::new(std::cell::RefCell::new(
            crate::file_drop::FileDrop::default(),
        ));
        batch.borrow().hover(&ui, std::path::Path::new("b.pdf"));
        assert!(ui.get_dragging());
        crate::file_drop::FileDrop::push(&batch, ui.as_weak(), state.clone(), "b.pdf".into());
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(40));
        crate::file_drop::FileDrop::push(&batch, ui.as_weak(), state.clone(), "a.pdf".into());
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(70));
        assert_eq!(ui.get_page(), "home");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(40));
        assert!(!ui.get_dragging());
        assert_eq!(ui.get_page(), "pdf-merge");
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "a.pdf");
        assert_eq!(ui.get_export_files().row_count(), 2);
        state.borrow_mut().go(&ui, "home");
        state
            .borrow_mut()
            .drop_files(&ui, vec!["02.JPG".into(), "01.png".into()]);
        assert_eq!(ui.get_page(), "pdf-images");
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "01.png");
        assert_eq!(ui.get_export_files().row_count(), 2);
        let mut state = state.borrow_mut();
        state.go(&ui, "home");
        state.drop_files(&ui, vec!["recording.flac".into()]);
        assert_eq!(ui.get_page(), "audio-trim");
        assert!(ui.get_export_page());
        assert_eq!(ui.get_primary_label(), "Start (seconds)");
        state.go(&ui, "image-convert");
        assert_eq!(ui.get_modes().row_count(), 6);
        state.drop_files(&ui, vec!["photo.webp".into()]);
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "photo.webp");
        state.action(&ui, "mode", "WebP");
        assert_eq!(ui.get_mode(), 2);
        state.go(&ui, "image-stitch");
        state.drop_files(&ui, vec!["b.TIFF".into(), "a.gif".into()]);
        assert_eq!(ui.get_export_files().row_count(), 2);
        assert_eq!(ui.get_export_files().row_data(0).unwrap(), "a.gif");
        state.action(&ui, "mode", "Vertical");
        assert_eq!(ui.get_mode(), 1);
        state.go(&ui, "image-watermark");
        state.drop_files(&ui, vec!["z-photo.jpg".into(), "a-logo.png".into()]);
        assert!(ui.get_export_ready());
        assert_eq!(
            ui.get_export_files().row_data(0).unwrap(),
            "Base · a-logo.png"
        );
        state.action(&ui, "swap-watermark", "");
        assert_eq!(
            ui.get_export_files().row_data(0).unwrap(),
            "Base · z-photo.jpg"
        );
        assert_eq!(
            ui.get_export_files().row_data(1).unwrap(),
            "Watermark · a-logo.png"
        );
        state.go(&ui, "meta-tags");
        assert_eq!(ui.get_secondary_label(), "Description");
        assert!(ui.get_output().contains("<title>RockyKit</title>"));
        state.go(&ui, "large-type");
        ui.set_source("Large sample".into());
        state.action(&ui, "edit", "");
        state.action(&ui, "mode", "88 px");
        assert_eq!(ui.get_mode(), 2);
        assert_eq!(ui.get_output(), "Large sample");
        state.action(&ui, "close", "large-type");
        state.go(&ui, "large-type");
        assert_eq!(ui.get_source(), "RockyKit");
        state.go(&ui, "home");
        state.drop_files(&ui, vec!["Typeface.TTC".into()]);
        assert_eq!(ui.get_page(), "font-info");
        assert!(ui.get_export_ready());
        state.go(&ui, "subtitle-convert");
        assert_eq!(ui.get_secondary(), "1");
        state.go(&ui, "system");
        assert_eq!(ui.get_page(), "system");
        assert_eq!(ui.get_hdr_available(), cfg!(windows));
        assert!(!ui.get_export_page());
        state.go(&ui, "home");
        state.drop_files(&ui, vec!["Captions.VTT".into(), "Clip.mp4".into()]);
        assert_eq!(ui.get_page(), "subtitle-burn");
        assert!(ui.get_export_ready());
        state.action(&ui, "clear-export-inputs", "");
        assert!(!ui.get_export_ready());
        state.drop_files(&ui, vec!["Captions.VTT".into()]);
        assert!(!ui.get_export_ready());
        state.drop_files(&ui, vec!["Original.mp4".into()]);
        assert!(ui.get_export_ready());
        state.drop_files(&ui, vec!["Replacement.mov".into()]);
        assert_eq!(ui.get_export_files().row_count(), 2);
        assert_eq!(
            ui.get_export_files().row_data(1).unwrap(),
            "Replacement.mov"
        );
        state.drop_files(&ui, vec!["wrong.pdf".into()]);
        assert!(ui.get_export_ready());
        assert!(!ui.get_notice().is_empty());
        state.action(&ui, "close", "subtitle-burn");
        state.go(&ui, "subtitle-burn");
        assert_eq!(ui.get_export_files().row_count(), 0);
        assert!(!ui.get_export_ready());
        state.go(&ui, "uuid");
        assert!(!ui.get_export_page());
        let uuid = ui.get_output();
        state.go(&ui, "words");
        state.go(&ui, "uuid");
        assert_eq!(ui.get_output(), uuid);
        state.action(&ui, "new-uuid", "");
        assert_ne!(ui.get_output(), uuid);

        state.go(&ui, "table-data");
        state.local_file_job = Some(("table-data", 2));
        state.local_file_loaded(&ui, "Label\tID\nprivate draft\t0005", true);
        assert_eq!(ui.get_mode(), 2);
        assert!(ui.get_output().contains(r#""ID": "0005""#));
        state.go(&ui, "file-inspect");
        state.local_file_job = Some(("file-inspect", 0));
        state.local_file_loaded(&ui, "Private report", true);
        assert_eq!(ui.get_output(), "Private report");
        state.go(&ui, "home");
        assert!(ui.get_output().is_empty());
        state.action(&ui, "close", "file-inspect");
        state.go(&ui, "file-inspect");
        assert!(ui.get_output().is_empty());
        state.action(&ui, "close", "table-data");
        state.go(&ui, "table-data");
        assert!(ui.get_source().is_empty());
        state.go(&ui, "home");
        state.drop_files(&ui, vec!["source.csv".into(), "reference.pdf".into()]);
        assert_eq!(ui.get_page(), "zip-create");
        assert!(ui.get_export_ready());
    }
}
