//! Etat central App et actions generales.
//! Piege : active_modal et has_blocking_modal decident qui recoit
//! les touches et les clics, toute nouvelle modale doit y figurer.
mod archive;
pub mod archive_patch;
mod cargo_runner;
mod executor;
mod menu;
mod projects;
mod tree;
mod tasks;

use crate::clipboard;
use crate::splash_info::SplashInfo;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub const IGNORED_NAMES: &[&str] = &[".git", "target", ".DS_Store", "code_complet.txt", "node_modules", ".venv", "venv", "__pycache__", ".mypy_cache", ".pytest_cache", ".next", ".turbo", ".gradle"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePane { Tree, Preview }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal { Help, Log, Todo, Clip, Git, Config, Crates, Export, Archive, DirPicker, Startup, Cargo }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipTab { Clipboard, Primary }
#[derive(Debug, Clone)]
pub enum CargoMsg { Line(String), Unit, FinalPhase, Done(bool) }
#[derive(Debug, Clone)]
pub struct CmdLog { pub id: usize, pub ok: bool, pub sanitized: bool, pub restored: bool, pub reverted: bool, pub duplicate: bool, pub preview: String, pub error_output: String }
#[derive(Debug, Clone)]
pub struct TreeNode { pub path: PathBuf, pub name: String, pub stem: String, pub ext: String, pub prefix: String, pub is_dir: bool }

pub type DirPickerState = (PathBuf, Vec<(String, PathBuf)>, usize);
pub type PatchRx = Option<Receiver<Result<(archive_patch::PatchPlan, Vec<String>), String>>>;
pub type GitOpenRx = Option<Receiver<(
    Option<Vec<(bool, String, String, String)>>,
    Option<(String, Vec<crate::git::StatusRow>, usize, bool)>,
    Option<String>,
)>>;
pub struct App {
    pub root_dir: PathBuf, pub nodes: Vec<TreeNode>, pub selected_index: usize, pub active_pane: ActivePane,
    pub modal: Option<Modal>,
    pub confirm_quit: bool,
    pub confirm_cancel_cargo: bool,
    pub confirm_delete: Option<PathBuf>,
    pub destroy_project_modal: Option<(String, usize)>,
    pub new_project_modal: Option<(String, usize)>,
    pub makepkg_modal: Option<usize>,
    pub makepkg_last: usize,
    pub build_variants: Vec<(String, String, String, String, String)>,
    pub workflow_entry: Option<(String, bool)>,
    pub cargo_cursor: usize, pub cargo_output: Option<(String, bool, String)>,
    pub cargo_scroll: usize, pub cargo_running: Option<String>, pub cargo_rx: Option<Receiver<CargoMsg>>, pub cargo_abort: Option<Arc<AtomicBool>>, pub cargo_started: Option<std::time::Instant>,
        pub cargo_verbose: [u8; 4], pub cargo_units: usize, pub cargo_link_started: Option<std::time::Instant>, pub cargo_est_cache: (usize, Option<f64>, usize, f64),
    pub tick: usize, pub self_exec_after_build: bool, pub self_exec_now: bool, pub open_tui_editor: bool,
    pub todo_scroll: usize, pub todo_items: Vec<String>, pub todo_cursor: usize, pub todo_edit: Option<(bool, String, usize)>, pub cmd_logs: Vec<CmdLog>, pub unseen_logs: HashSet<usize>, pub log_cursor: usize, pub log_expanded: Option<usize>, pub log_scroll: usize,
    pub preview_title: String, pub preview_lines: Vec<String>, pub preview_scroll: usize, pub preview_sel: Option<(usize, usize)>, pub preview_drag_dir: i8,
    pub status_message: String, pub should_quit: bool, pub handled_hashes: HashSet<u64>, pub pending_cmd: Option<(u64, String)>,
    pub clip_viewer: Option<ClipTab>, pub clip_contents: (String, String), pub clip_scroll: usize,
    pub hovered_top: Option<usize>, pub tree_hover: Option<usize>, pub menu_open: Option<usize>, pub menu_item: usize, pub menu_search: String,
    pub ctrl_held: (bool, bool), pub splash_info: SplashInfo, pub export_cursor: usize, pub checked_files: HashSet<PathBuf>, pub include_directives: bool,
    pub archive_modal: Option<(String, String, String, usize, String)>,
    pub archive_fmt: String, pub archive_lvl: u8, pub archive_dir: PathBuf, pub auto_send: bool, pub auto_send_pending: bool, pub auto_send_delay_ms: u64, pub auto_send_click: bool, pub window_focused: bool, pub active_app_id: Option<String>, pub input_focused: Option<bool>, pub auto_focus_tried: bool, pub copy_btn_count: i64, pub auto_send_ref_app: Option<String>, pub auto_send_armed_at: Option<std::time::Instant>, pub auto_send_since: Option<std::time::Instant>,
    pub last_archive_info: String,
        pub archive_list: Vec<(String,
        PathBuf,
        u64,
    String)>,
    pub archive_cursor: usize,
    pub archive_btn: usize,
    pub dir_picker: Option<DirPickerState>,
    pub startup_picker: Option<usize>,
        pub config_modal: Option<(usize,
    usize)>,
    pub projects_dir: PathBuf,
        pub projects_cache: Vec<(String,
    PathBuf)>,
    pub export_dir: PathBuf,
    pub dir_picker_target: u8,
        pub preview_archive_rx: Option<Receiver<(PathBuf, Vec<String>)>>,
        pub patch_rx: PatchRx,
        pub patch_pending: Option<PathBuf>,
        pub git_open_rx: GitOpenRx,
        pub archive_rx: Option<Receiver<(bool,
        String,
    u64)>>,
        pub restore_rx: Option<Receiver<(bool,
    String)>>,
    pub restore_hold: Option<std::time::Instant>, pub patch_plan: Option<archive_patch::PatchPlan>, pub patch_hold: Option<std::time::Instant>, pub patch_auto_suppress: bool, pub cancel_hold: Option<std::time::Instant>, pub cargo_cleanup: Option<std::path::PathBuf>,
        pub git_hold: Option<(crate::git::GitTab,
    std::time::Instant)>,
        pub crates_modal: Option<(Vec<crate::crates_upd::CrateRow>,
        usize,
    usize)>,
    pub crates_rx: Option<Receiver<Vec<crate::crates_upd::CrateRow>>>,
        pub crates_backup: Option<(String,
    String)>,
    pub crates_check_pending: bool,
        pub crates_info: Option<(String,
        String,
    usize)>,
        pub crates_info_rx: Option<Receiver<(String,
    String)>>,
    pub cargo_return_pending: bool,
        pub git_dialog: Option<(crate::git::GitTab,
        bool,
        String,
    usize)>,
    pub git_remote_cache: String,
    pub github_user: String,
        pub config_gh_edit: Option<(String,
    usize)>,
    pub git_is_repo_cache: bool,
    pub wf_configured_cache: Vec<String>,
    pub saved_commits: Vec<String>,
    pub commit_cursor: usize,
    pub commit_scroll: usize,
    pub commit_expanded: Option<usize>,
    pub git_right_focus: bool,
        pub git_rx: Option<Receiver<(bool,
        String,
    String)>>,
        pub git_status_data: Option<(String,
        Vec<crate::git::StatusRow>,
        usize,
    bool)>,
    pub git_status_scroll: usize,
        pub git_log_cache: Vec<(bool,
        String,
        String,
    String)>,
    pub git_log_scroll: usize,
    pub git_staged_set: HashSet<String>,
    pub git_stage_cursor: usize, pub wf_cursor: usize, pub wf_col: u8, pub wf_checked: std::collections::HashSet<String>, pub wf_formats: std::collections::HashSet<String>,
    pub file_mtimes: HashMap<PathBuf, std::time::SystemTime>, pub modified_files: HashMap<PathBuf,
    u8>,
    pub file_diffs: HashMap<PathBuf,
    Vec<String>>,
    pub last_replayed_norm: Option<u64>,
    pub force_next: bool,
}

impl App {
    pub fn new(root_dir: PathBuf) -> Self {
        let mut app = Self {
            root_dir, nodes: Vec::new(), selected_index: 0, active_pane: ActivePane::Tree,
            modal: None, confirm_quit: false, confirm_cancel_cargo: false, confirm_delete: None, destroy_project_modal: None, new_project_modal: None, makepkg_modal: None, makepkg_last: 0, build_variants: Vec::new(), workflow_entry: None,
            cargo_cursor: 0, cargo_output: None, cargo_scroll: 0, cargo_running: None, cargo_rx: None, cargo_abort: None, cargo_started: None, cargo_verbose: [1, 1, 1, 1], cargo_units: 0, cargo_link_started: None, cargo_est_cache: (0, None, 0, 0.0),
            tick: 0, self_exec_after_build: false, self_exec_now: false, open_tui_editor: false,
            todo_scroll: 0, todo_items: Vec::new(), todo_cursor: 0, todo_edit: None, cmd_logs: Vec::new(), unseen_logs: HashSet::new(), log_cursor: 0, log_expanded: None, log_scroll: 0,
            preview_title: "Aucun fichier".into(), preview_lines: Vec::new(), preview_scroll: 0, preview_sel: None, preview_drag_dir: 0,
            status_message: "Prêt".into(), should_quit: false, handled_hashes: HashSet::new(), pending_cmd: None,
            clip_viewer: None, clip_contents: (String::new(), String::new()), clip_scroll: 0,
            hovered_top: None, tree_hover: None, menu_open: None, menu_item: 0, menu_search: String::new(),
            ctrl_held: (false, false), splash_info: SplashInfo::default(), export_cursor: 0, checked_files: HashSet::new(), include_directives: true,
            archive_modal: None, auto_send: false, auto_send_pending: false, auto_send_delay_ms: 2000, auto_send_click: false, window_focused: true, active_app_id: None, input_focused: None, auto_focus_tried: false, copy_btn_count: -1, auto_send_ref_app: None, auto_send_armed_at: None, auto_send_since: None, archive_fmt: "7z".into(), archive_lvl: 1, archive_dir: clipboard::default_archive_dir(),
            last_archive_info: String::new(),
            archive_list: Vec::new(),
            archive_cursor: 0,
            archive_btn: 0,
            dir_picker: None,
            startup_picker: None,
            config_modal: None,
            projects_dir: clipboard::default_projects_dir(),
            projects_cache: Vec::new(),
            export_dir: clipboard::default_archive_dir(),
            dir_picker_target: 0,
            archive_rx: None,
            preview_archive_rx: None,
            patch_rx: None,
            patch_pending: None,
            git_open_rx: None,
            restore_rx: None,
            restore_hold: None, patch_plan: None, patch_hold: None, patch_auto_suppress: false, cancel_hold: None, cargo_cleanup: None,
            git_hold: None,
            crates_modal: None,
            crates_rx: None,
            crates_backup: None,
            crates_check_pending: false,
            crates_info: None,
            crates_info_rx: None,
            cargo_return_pending: false,
            git_dialog: None,
            git_remote_cache: String::new(),
            github_user: String::new(),
            config_gh_edit: None,
            git_is_repo_cache: false,
            wf_configured_cache: Vec::new(),
            saved_commits: Vec::new(),
            commit_cursor: 0,
            commit_scroll: 0,
            commit_expanded: None,
            git_right_focus: false,
            git_rx: None,
            git_status_data: None,
            git_status_scroll: 0,
            git_log_cache: Vec::new(),
            git_log_scroll: 0,
            git_staged_set: HashSet::new(),
            git_stage_cursor: 0, wf_cursor: 0, wf_col: 0, wf_checked: std::collections::HashSet::new(), wf_formats: std::collections::HashSet::new(),
            file_mtimes: HashMap::new(), modified_files: HashMap::new(),
            file_diffs: HashMap::new(),
            last_replayed_norm: None,
            force_next: false,
        };
        let (af, al, ad, pd, ed, vb, ghu, last_p, mkp, aus) = clipboard::load_config(); app.makepkg_last = mkp; app.auto_send = aus; app.github_user = ghu;
        app.archive_fmt = af; app.archive_lvl = al; app.archive_dir = ad; app.projects_dir = pd; app.export_dir = ed; app.cargo_verbose = vb;
        app.refresh_projects_cache();
        if let Some(lp) = clipboard::load_last_project().or(last_p).filter(|d| d.join("Cargo.toml").is_file()) {
            app.root_dir = lp;
        } else if !app.root_dir.join("Cargo.toml").is_file() {
            if let Some((_, d)) = app.projects_cache.first() { app.root_dir = d.clone(); }
        }
        if !app.projects_cache.is_empty() {
            app.startup_picker = Some(app.projects_cache.iter().position(|(_, d)| *d == app.root_dir).unwrap_or(0));
        } let proj = app.project_bin_name();
        app.cmd_logs = Self::load_persisted_logs(&proj);
        app.todo_items = clipboard::load_lines("todo", &proj); app.ensure_update_todo();
        app.saved_commits = clipboard::load_lines("commits", &proj);
        app.refresh_view();
        app.refresh_last_archive();
        app.nodes.clear();
        app.selected_index = 0;
        app.preview_lines.clear();
        app.preview_title = String::new();
        app.preview_scroll = 0;
        app.status_message = "Choisissez un projet".into();
        app
    }

    pub fn cargo_commands() -> &'static [&'static str] { &["cargo check", "cargo clippy", "cargo build", "cargo test"] }
    pub fn notify_ok(&mut self, msg: impl Into<String>) { let m = msg.into(); self.status_message = format!("✓ {}", m); self.splash_info.positive(m); }
    pub fn notify_color(&mut self, msg: impl Into<String>, color: ratatui::style::Color, sticky: bool) { let m = msg.into(); self.status_message = m.clone(); self.splash_info.colored(m, color, sticky); }
    pub fn copy(&mut self, dest: crate::clipboard::Dest, text: &str, msg: Option<String>) {
        let (suffix, color) = match dest { crate::clipboard::Dest::Primary => (" → 1er (clic milieu)", crate::theme::Theme::INFO), crate::clipboard::Dest::Both => (" → 1er + 2e", ratatui::style::Color::Cyan) };
        crate::clipboard::write(dest, text);
        if let Some(m) = msg { self.notify_color(format!("{}{}", m, suffix), color, false); }
    }
    pub fn copy_file(&mut self, path: &std::path::Path, msg: impl Into<String>) { crate::clipboard::write_file_uri(path); self.notify_color(format!("{} → 2e (Ctrl+V)", msg.into()), crate::theme::Theme::OK, false); }
    pub fn git_init_action(&mut self) { self.git_dialog = None; match crate::git::init_repo(&self.root_dir) { Ok(m) => { self.git_is_repo_cache = true; self.rebuild_tree(); self.status_message = m; } Err(e) => self.status_message = format!("✗ {}", e) } }
    pub fn git_hold_start(&mut self, tab: crate::git::GitTab) { self.git_hold.get_or_insert_with(|| (tab, std::time::Instant::now())); }
    pub fn git_select_tab(&mut self, tab: crate::git::GitTab) { if tab != crate::git::GitTab::Workflows && matches!(&self.git_dialog, Some((crate::git::GitTab::Workflows, _, _, _))) { self.save_workflow_if_changed(); }
        if tab.enabled(self.git_is_repo_cache) { self.git_dialog = Some((tab, false, String::new(), 0)); } }
    pub fn refresh_view(&mut self) { self.rebuild_tree(); self.load_selected_preview(); }
    pub fn run_git_preset(&mut self, tab: crate::git::GitTab) {
        self.git_dialog = None;
        let (lbl, args) = match tab {
            crate::git::GitTab::Status => ("git status", vec![vec!["status".into(), "-sb".into()]]),
            crate::git::GitTab::Push => ("git push", vec![vec!["push".into(), "-u".into(), "origin".into(), "HEAD".into()]]),
            crate::git::GitTab::Pull => ("git pull", vec![vec!["pull".into()]]),
            _ => return,
        };
        if self.git_rx.is_some() { return; } self.status_message = format!("⏳ {lbl} en cours..."); self.git_rx = Some(crate::git::spawn_git(self.root_dir.clone(), lbl.into(), args));
    }
    pub fn active_modal(&self) -> Option<Modal> {
        if self.modal.is_some() { self.modal }
        else if self.clip_viewer.is_some() { Some(Modal::Clip) }
        else if self.git_dialog.is_some() { Some(Modal::Git) } else if self.config_modal.is_some() { Some(Modal::Config) }
        else if self.crates_modal.is_some() { Some(Modal::Crates) }
        else if self.archive_modal.is_some() { Some(Modal::Archive) } else if self.dir_picker.is_some() { Some(Modal::DirPicker) }
        else if self.startup_picker.is_some() { Some(Modal::Startup) }
        else { None }
    }
    pub fn has_blocking_modal(&self) -> bool {
        self.active_modal().is_some() || self.confirm_quit || self.confirm_cancel_cargo || self.confirm_delete.is_some()
            || self.destroy_project_modal.is_some() || self.new_project_modal.is_some() || self.makepkg_modal.is_some() || self.pending_cmd.is_some()
    }
    pub fn close_all_modals(&mut self) {
        self.menu_open = None; self.confirm_quit = false; self.confirm_delete = None; self.destroy_project_modal = None; self.new_project_modal = None; self.makepkg_modal = None;
        self.clip_viewer = None; self.log_expanded = None; self.todo_edit = None;
        self.archive_modal = None; self.dir_picker = None; self.startup_picker = None;
        self.config_modal = None; self.config_gh_edit = None; self.crates_modal = None; self.git_dialog = None;
        if self.cargo_running.is_none() { self.modal = None; self.cargo_output = None; self.git_status_data = None; }
        else if self.modal != Some(Modal::Cargo) { self.modal = None; }
    }
    pub fn sort_git_status(&mut self, col: usize) {
        if let Some((_, ref mut rows, ref mut cur_c, ref mut desc)) = self.git_status_data {
            if *cur_c == col { *desc = !*desc; } else { *cur_c = col; *desc = false; }
            self.git_status_scroll = 0; self.git_stage_cursor = 0; crate::git::sort_status_rows(rows, *cur_c, *desc, &self.git_staged_set);
        }
    }
    pub fn toggle_git_stage_at(&mut self, idx: usize) {
        if let Some((_, ref rows, _, _)) = self.git_status_data {
            if let Some((_, _, _, _, raw_p, false)) = rows.get(idx) {
                self.git_stage_cursor = idx;
                if !self.git_staged_set.remove(raw_p) { self.git_staged_set.insert(raw_p.clone()); }
            }
        }
    }
    pub fn toggle_all_git_stage(&mut self) {
        if let Some((_, ref rows, _, _)) = self.git_status_data {
            let active: Vec<String> = rows.iter().filter(|r| !r.5).map(|r| r.4.clone()).collect();
            if self.git_staged_set.len() == active.len() { self.git_staged_set.clear(); }
            else { self.git_staged_set = active.into_iter().collect(); }
        }
    }
    pub fn refresh_git_caches(&mut self, with_log: bool) {
        let (tx, rx) = std::sync::mpsc::channel(); self.git_open_rx = Some(rx); let root = self.root_dir.clone();
        std::thread::spawn(move || { let _ = tx.send((if with_log { Some(crate::git::recent_commits(&root)) } else { None }, crate::git::quick_status(&root), if with_log { Some(crate::git::remote_url(&root)) } else { None })); });
    }
    pub fn refresh_wf_configured(&mut self) {
        let dir = self.root_dir.join(".github/workflows");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".yml")
                    || n.ends_with(".yaml"))
                .collect())
            .unwrap_or_default();
        names.sort();
        self.wf_configured_cache = names.into_iter().filter(|n| {
            let c = std::fs::read_to_string(dir.join(n))
                .unwrap_or_default();
            c.contains("workflow_dispatch")
                || c.contains("tags:")
        }).collect();
    }
    pub fn open_git_dialog(&mut self) {
        self.close_all_modals();
        self.git_status_scroll = 0;
        self.git_log_scroll = 0;
        self.parse_build_md();
        self.refresh_wf_configured();
        self.wf_cursor = 0;
        self.wf_col = 0;
        let wf_content = std::fs::read_to_string(
            self.root_dir.join(".github/workflows/release.yml"))
            .unwrap_or_default();
        let marker = wf_content.lines()
            .find_map(|l| l.trim()
                .strip_prefix("# sourcerer-variants:"))
            .map(|v| v.trim().to_string());
        self.wf_checked = match &marker {
            Some(v) => v.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty()).collect(),
            None => self.workflow_builds().iter()
                .map(|(n, _, _, _, _)| n.clone())
                .filter(|n| wf_content.contains(n.as_str()))
                .collect(),
        };
        self.wf_formats = wf_content.lines()
            .find_map(|l| l.trim()
                .strip_prefix("# sourcerer-formats:"))
            .map(|v| v.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        self.git_stage_cursor = 0;
        self.git_log_cache.clear(); self.git_status_data = None; self.git_staged_set.clear(); self.git_stage_cursor = 0; self.git_remote_cache = "⏳".into();
        self.refresh_git_caches(true);
        self.git_is_repo_cache = crate::git::is_repo(&self.root_dir);
        let r0 = if self.git_is_repo_cache {
            crate::git::GitTab::Status
        } else {
            crate::git::GitTab::Init
        };
        self.git_right_focus = false;
        self.git_dialog = Some((r0, false, String::new(), 0));
        self.menu_open = None;
    }
    pub fn save_cfg(&self) {
        clipboard::save_config(clipboard::ConfigSave {
            fmt: &self.archive_fmt,
            lvl: self.archive_lvl, archive: &self.archive_dir,
            projects: &self.projects_dir, export: &self.export_dir,
            verbose: self.cargo_verbose, gh_user: &self.github_user,
            last_proj: &self.root_dir, makepkg: self.makepkg_last, auto_send: self.auto_send,
        });
    }
    pub fn open_crates_modal(&mut self) { self.close_all_modals(); self.crates_modal = Some((Vec::new(), 0, 0)); self.crates_rx = Some(crate::crates_upd::spawn_fetch(self.root_dir.clone())); }
    pub fn apply_crate_plan(&mut self) {
        let Some((rows, _, _)) = self.crates_modal.clone() else { return; };
        let plan: Vec<(String,String)> = rows.iter().filter(|r| r.checked).filter_map(|r| r.target().map(|v| (r.name.clone(), v.to_string()))).collect();
        if plan.is_empty() { self.status_message = "Aucune crate sélectionnée".into(); return; }
        self.archive_with_suffix("CRATES");
        let toml_bak = std::fs::read_to_string(self.root_dir.join("Cargo.toml")).unwrap_or_default();
        let lock_bak = std::fs::read_to_string(self.root_dir.join("Cargo.lock")).unwrap_or_default();
        self.crates_backup = Some((toml_bak, lock_bak));
        for (name, ver) in &plan {
            if !crate::crates_upd::set_cargo_toml_ver(&self.root_dir, name, ver) {
                self.rollback_crates(); self.status_message = format!("✗ {name} : échec, Cargo.toml restauré"); return;
            }
        }
        self.crates_modal = None; self.refresh_view();
        self.launch_custom_cargo("cargo update --color never".into());
        self.status_message = format!("⏳ {} crate(s) en cours...", plan.len());
    }

    pub fn rollback_crates(&mut self) {
        if let Some((tb, lb)) = self.crates_backup.clone() {
            let ok_t = !tb.is_empty() && std::fs::write(self.root_dir.join("Cargo.toml"), tb).is_ok();
            let ok_l = if lb.is_empty() { std::fs::remove_file(self.root_dir.join("Cargo.lock")).is_ok() || !self.root_dir.join("Cargo.lock").exists() } else { std::fs::write(self.root_dir.join("Cargo.lock"), lb).is_ok() };
            if ok_t && ok_l { self.crates_backup = None; }
            self.refresh_view();
            self.status_message = if ok_t && ok_l { "↩ Rollback crates : Cargo.toml + Cargo.lock restaurés".into() } else { "✗ Rollback crates incomplet, backup conservé".into() };
        }
    }
}
