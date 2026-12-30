mod archive;
mod cargo_runner;
mod executor;
mod tasks;

use crate::clipboard;
use crate::splash_info::SplashInfo;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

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
pub struct App {
    pub root_dir: PathBuf, pub nodes: Vec<TreeNode>, pub selected_index: usize, pub active_pane: ActivePane,
    pub modal: Option<Modal>, pub confirm_quit: bool, pub confirm_cancel_cargo: bool, pub confirm_delete: Option<PathBuf>, pub destroy_project_modal: Option<(String, usize)>, pub makepkg_modal: Option<usize>,
    pub cargo_cursor: usize, pub cargo_output: Option<(String, bool, String)>,
    pub cargo_scroll: usize, pub cargo_running: Option<String>, pub cargo_rx: Option<Receiver<CargoMsg>>, pub cargo_abort: Option<Arc<AtomicBool>>, pub cargo_started: Option<std::time::Instant>,
        pub cargo_verbose: [u8; 4], pub cargo_units: usize, pub cargo_link_started: Option<std::time::Instant>, pub cargo_est_cache: (usize, Option<f64>, usize, f64),
    pub tick: usize, pub self_exec_after_build: bool, pub self_exec_now: bool, pub open_tui_editor: bool,
    pub todo_scroll: usize, pub todo_items: Vec<String>, pub todo_cursor: usize, pub todo_edit: Option<(bool, String, usize)>, pub cmd_logs: Vec<CmdLog>, pub unseen_logs: HashSet<usize>, pub log_cursor: usize, pub log_expanded: Option<usize>, pub log_scroll: usize,
    pub preview_title: String, pub preview_lines: Vec<String>, pub preview_scroll: usize, pub preview_sel: Option<(usize, usize)>, pub preview_drag_dir: i8,
    pub status_message: String, pub should_quit: bool, pub handled_hashes: HashSet<u64>, pub pending_cmd: Option<(u64, String)>,
    pub clip_viewer: Option<ClipTab>, pub clip_contents: (String, String), pub clip_scroll: usize,
    pub hovered_top: Option<usize>, pub tree_hover: Option<usize>, pub menu_open: Option<usize>, pub menu_item: usize, pub menu_search: String, pub sound_mode: u8,
    pub ctrl_held: (bool, bool), pub splash_info: SplashInfo, pub export_cursor: usize, pub checked_files: HashSet<PathBuf>, pub include_directives: bool,
    pub archive_modal: Option<(String, String, String, usize, String)>,
    pub archive_fmt: String, pub archive_lvl: u8, pub archive_dir: PathBuf,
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
        pub archive_rx: Option<Receiver<(bool,
        String,
    u64)>>,
        pub restore_rx: Option<Receiver<(bool,
    String)>>,
    pub restore_hold: Option<std::time::Instant>,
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
    pub git_stage_cursor: usize,
    pub modified_files: HashMap<PathBuf,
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
            modal: None, confirm_quit: false, confirm_cancel_cargo: false, confirm_delete: None, destroy_project_modal: None, makepkg_modal: None,
            cargo_cursor: 0, cargo_output: None, cargo_scroll: 0, cargo_running: None, cargo_rx: None, cargo_abort: None, cargo_started: None, cargo_verbose: [1, 1, 1, 1], cargo_units: 0, cargo_link_started: None, cargo_est_cache: (0, None, 0, 0.0),
            tick: 0, self_exec_after_build: false, self_exec_now: false, open_tui_editor: false,
            todo_scroll: 0, todo_items: Vec::new(), todo_cursor: 0, todo_edit: None, cmd_logs: Vec::new(), unseen_logs: HashSet::new(), log_cursor: 0, log_expanded: None, log_scroll: 0,
            preview_title: "Aucun fichier".into(), preview_lines: Vec::new(), preview_scroll: 0, preview_sel: None, preview_drag_dir: 0,
            status_message: "Prêt".into(), should_quit: false, handled_hashes: HashSet::new(), pending_cmd: None,
            clip_viewer: None, clip_contents: (String::new(), String::new()), clip_scroll: 0,
            hovered_top: None, tree_hover: None, menu_open: None, menu_item: 0, menu_search: String::new(), sound_mode: 3,
            ctrl_held: (false, false), splash_info: SplashInfo::default(), export_cursor: 0, checked_files: HashSet::new(), include_directives: true,
            archive_modal: None, archive_fmt: "7z".into(), archive_lvl: 1, archive_dir: clipboard::default_archive_dir(),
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
            restore_rx: None,
            restore_hold: None,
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
            git_stage_cursor: 0,
            modified_files: HashMap::new(),
            file_diffs: HashMap::new(),
            last_replayed_norm: None,
            force_next: false,
        };
        let (sm, af, al, ad, pd, ed, vb, ghu, last_p) = clipboard::load_config(); app.github_user = ghu;
        app.sound_mode = sm; app.archive_fmt = af; app.archive_lvl = al; app.archive_dir = ad; app.projects_dir = pd; app.export_dir = ed; app.cargo_verbose = vb;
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
        app.todo_items = clipboard::load_lines("todo", &proj);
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

    pub fn sound_modes() -> &'static [&'static str] { &["Aucun son", "Son d'action OK", "Son d'action Erreur", "Son d'action OK + Erreur"] }
    pub fn cargo_commands() -> &'static [&'static str] { &["cargo check", "cargo clippy", "cargo build", "cargo test"] }
    pub fn package_field(&self, key: &str) -> Option<String> { let toml = fs::read_to_string(self.root_dir.join("Cargo.toml")).ok()?; let mut in_pkg = false; for line in toml.lines() { let tr = line.trim(); if tr.starts_with(char::from(91)) { in_pkg = tr == "[package]"; continue; }
            if in_pkg { if let Some(v) = tr.strip_prefix(key).and_then(|r| r.trim().strip_prefix(char::from(61))) { let c = v.trim().trim_matches(char::from(34)).trim_matches(char::from(39)); if !c.is_empty() { return Some(c.into()); } } } } None }
    pub fn root_name(&self) -> Option<String> { self.root_dir.file_name().map(|n| n.to_string_lossy().into_owned()) }
    pub fn rel_path(&self, p: &Path) -> String { p.strip_prefix(&self.root_dir).unwrap_or(p).display().to_string() }
    pub fn menu_items(idx: usize) -> &'static [&'static str] {
        match idx {
            0 => &["Source > Text (Ctrl+E)", "Archivage (F8)", "Dépendances (F4)", "Cargo (c)", "GitHub (Alt+G)", "Rafraîchir (r)", "Package Arch"],
            1 => &["Presse-papiers (F2)", "Journal commandes (F3)", "TODO List (F5)"],
            _ => &[],
        }
    }
    pub fn refresh_projects_cache(&mut self) { self.projects_cache = self.scan_projects(); }
    fn scan_projects(&self) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(&self.projects_dir) else { return out; };
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !path.is_dir() { continue; }
            if path.join("Cargo.toml").is_file() { out.push((name, path)); }
            else if let Ok(rd2) = fs::read_dir(&path) {
                for e2 in rd2.flatten() {
                    let p2 = e2.path();
                    let n2 = e2.file_name().to_string_lossy().into_owned();
                    if !n2.starts_with('.') && p2.is_dir() && p2.join("Cargo.toml").is_file() { out.push((n2, p2)); }
                }
            }
        }
        out.sort_by_key(|a| a.0.to_lowercase());
        out
    }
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
    pub fn git_select_tab(&mut self, tab: crate::git::GitTab) { if tab.enabled(self.git_is_repo_cache) { self.git_dialog = Some((tab, false, String::new(), 0)); } }
    pub fn switch_project(&mut self, dir: PathBuf) {
        self.root_dir = dir;
        self.selected_index = 0; self.preview_scroll = 0; self.checked_files.clear(); self.modified_files.clear();
        let proj = self.project_bin_name();
        self.cmd_logs = Self::load_persisted_logs(&proj);
        self.unseen_logs.clear();
        self.log_cursor = 0;
        self.log_expanded = None;
        self.todo_items = clipboard::load_lines("todo", &proj);
        self.todo_cursor = 0;
        self.saved_commits = clipboard::load_lines("commits", &proj);
        self.commit_cursor = 0;
        self.commit_scroll = 0;
        self.commit_expanded = None;
        self.refresh_view();
        self.refresh_last_archive();
        clipboard::save_last_project(&self.root_dir); self.save_cfg(); self.status_message = format!("✓ Projet actif : {}", self.project_bin_name());
    }
    pub fn refresh_view(&mut self) { self.rebuild_tree(); self.load_selected_preview(); }
    pub fn run_git_preset(&mut self, tab: crate::git::GitTab) {
        self.git_dialog = None;
        let (lbl, args) = match tab {
            crate::git::GitTab::Status => ("git status", vec![vec!["status".into(), "-sb".into()]]),
            crate::git::GitTab::Push => ("git push", vec![vec!["push".into(), "-u".into(), "origin".into(), "HEAD".into()]]),
            crate::git::GitTab::Pull => ("git pull", vec![vec!["pull".into()]]),
            _ => return,
        };
        self.git_rx = Some(crate::git::spawn_git(self.root_dir.clone(), lbl.into(), args));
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
            || self.destroy_project_modal.is_some() || self.makepkg_modal.is_some() || self.pending_cmd.is_some()
    }
    pub fn close_all_modals(&mut self) {
        self.menu_open = None; self.confirm_quit = false; self.confirm_delete = None; self.destroy_project_modal = None; self.makepkg_modal = None;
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
    pub fn refresh_git_stage(&mut self) {
        self.git_stage_cursor = 0;
        self.git_status_data = crate::git::quick_status(&self.root_dir);
        self.git_staged_set = self.git_status_data.as_ref().map(|(_, r, _, _)| r.iter().filter(|x| !x.5 && x.0 < 5).map(|x| x.4.clone()).collect()).unwrap_or_default();
    }
    pub fn open_git_dialog(&mut self) {
        self.close_all_modals();
        self.git_status_scroll = 0;
        self.git_log_scroll = 0;
        self.git_stage_cursor = 0;
        self.git_log_cache = crate::git::recent_commits(&self.root_dir);
        self.refresh_git_stage();
        self.git_remote_cache = crate::git::remote_url(&self.root_dir);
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
    pub fn open_menu(&mut self, idx: usize) { self.close_all_modals(); if idx == 2 { self.refresh_projects_cache(); } else if idx == 3 { self.open_git_dialog(); return;
        } else if idx == 4 { self.config_modal = Some((0, 0)); self.menu_open = None; return; } self.menu_open = Some(idx); self.menu_item = 0; self.menu_search.clear(); }
    pub fn save_cfg(&self) { clipboard::save_config(self.sound_mode, &self.archive_fmt, self.archive_lvl, clipboard::ConfigPaths { archive: &self.archive_dir, projects: &self.projects_dir, export: &self.export_dir }, self.cargo_verbose, &self.github_user, &self.root_dir); }
    pub fn set_sound_mode(&mut self, mode: u8) { self.sound_mode = mode % 4; self.save_cfg(); self.status_message = format!("Cloche : {}", Self::sound_modes()[self.sound_mode as usize]); }
    pub fn menu_norm(s: &str) -> String {
        s.chars().map(|ch| char::from_u32(match ch.to_lowercase().next().unwrap_or(ch) as u32 {
            224|226|228 => 97, 231 => 99, 232..=235 => 101, 238|239 => 105, 244|246 => 111, 249|251|252 => 117, x => x
        }).unwrap_or(ch)).collect()
    } pub fn menu_typeahead(&mut self, c: char) {
        let Some(m) = self.menu_open else {
            return;
        };
        if m == 2 {
            return;
        } let find = |s: &str| Self::menu_items(m).iter().position(|it| Self::menu_norm(it).starts_with(s));
        let mut s = self.menu_search.clone();
        s.push_str(&Self::menu_norm(&c.to_string()));
        if let Some(i) = find(&s) {
            self.menu_search = s;
            self.menu_item = i;
        } else {
            let one = Self::menu_norm(&c.to_string());
            if let Some(i) = find(&one) {
                self.menu_search = one;
                self.menu_item = i;
            }
        } self.status_message = format!("Menu : {}", self.menu_search);
        if Self::menu_items(m).iter().filter(|it| Self::menu_norm(it).starts_with(&self.menu_search)).count() == 1 {
            self.execute_menu_item();
        }
    } pub fn menu_backspace(&mut self) {
        self.menu_search.pop();
        if let Some(m) = self.menu_open {
            if let Some(i) = Self::menu_items(m).iter().position(|it| Self::menu_norm(it).starts_with(&self.menu_search)) {
                self.menu_item = i;
            }
        } self.status_message = format!("Menu : {}", self.menu_search);
    } pub fn execute_menu_item(&mut self) {
        let Some(m) = self.menu_open else { return; };
        if m == 2 {
            let ps = self.projects_cache.clone();
            let base = ps.len().max(1);
            self.menu_open = None;
            if self.menu_item == base + 1 { self.open_destroy_project_modal(); }
            else if let Some((_, dir)) = ps.get(self.menu_item).cloned() { self.switch_project(dir); }
            return;
        }
        self.menu_open = None;
        match (m, self.menu_item) {
            (0, 0) => self.open_export_modal(), (0, 1) => self.open_archive_modal(), (0, 2) => self.open_crates_modal(), (0, 3) => self.open_cargo_modal(),
            (0, 4) => self.open_git_dialog(),
            (0, 5) => { self.refresh_view(); self.status_message = "Arborescence rafraîchie".into(); } (0, 6) => self.open_makepkg_modal(),
            (1, 0) => self.toggle_clip_viewer(), (1, 1) => { self.modal = Some(crate::app::Modal::Log); self.log_cursor = 0; } (1, 2) => { self.modal = Some(crate::app::Modal::Todo); } _ => {}
        }
    }
    pub fn open_crates_modal(&mut self) { self.close_all_modals(); self.crates_modal = Some((Vec::new(), 0, 0)); self.crates_rx = Some(crate::crates_upd::spawn_fetch(self.root_dir.clone())); }
    pub fn apply_crate_plan(&mut self) {
        let Some((rows, _, _)) = self.crates_modal.clone() else { return; };
        let plan: Vec<(String,String)> = rows.iter().filter(|r| r.checked).filter_map(|r| r.target().map(|v| (r.name.clone(), v.to_string()))).collect();
        if plan.is_empty() { self.status_message = "Aucune crate sélectionnée".into(); return; }
        self.archive_with_suffix("CRATES");
        let toml_bak = std::fs::read_to_string(self.root_dir.join("Cargo.toml")).unwrap_or_default();
        let lock_bak = std::fs::read_to_string(self.root_dir.join("Cargo.lock")).unwrap_or_default();
        for (name, ver) in &plan {
            if !crate::crates_upd::set_cargo_toml_ver(&self.root_dir, name, ver) {
                self.status_message = format!("✗ {name} : Cargo.toml non modifié"); return;
            }
        }
        self.crates_backup = Some((toml_bak, lock_bak));
        self.crates_modal = None; self.refresh_view();
        self.launch_custom_cargo("cargo update --color never".into());
        self.status_message = format!("⏳ {} crate(s) en cours...", plan.len());
    }

    pub fn rollback_crates(&mut self) {
        if let Some((tb, lb)) = self.crates_backup.take() {
            let _ = std::fs::write(self.root_dir.join("Cargo.toml"), tb);
            let _ = std::fs::write(self.root_dir.join("Cargo.lock"), lb);
            self.refresh_view();
            self.status_message = "↩ Rollback crates : Cargo.toml + Cargo.lock restaurés".into();
        }
    }
    pub fn clamp_scrolls(&mut self, tw: u16, th: u16) {
        fn wrapped(text: &str, w: usize) -> usize { text.lines().map(|l| (l.chars().count() / w.max(10)) + 1).sum() }
        let (tw, th) = (tw as usize, th as usize);
        let pv: usize = self.preview_lines.iter().map(|l| (l.chars().count() / (tw / 2).max(10)) + 1).sum();
        self.preview_scroll = self.preview_scroll.min(pv.saturating_sub(th.saturating_sub(4)));
        if let Some((_, _, ref out)) = self.cargo_output {
            let max = wrapped(out, tw * 78 / 100).saturating_sub(th * 74 / 100);
            self.cargo_scroll = self.cargo_scroll.min(max);
        }
        let clip_max = wrapped(&self.clip_contents.0, tw * 76 / 100).max(wrapped(&self.clip_contents.1, tw * 76 / 100)).saturating_sub(th * 72 / 100);
        self.clip_scroll = self.clip_scroll.min(clip_max);
        if let Some((_, ref body, ref mut sc)) = self.crates_info {
            *sc = (*sc).min(wrapped(body, tw * 80 / 100).saturating_sub(th * 56 / 100));
        }
        if let Some((_, ref rows, _, _)) = self.git_status_data { self.git_status_scroll = self.git_status_scroll.min(rows.len().saturating_sub(th * 60 / 100)); }
        self.git_log_scroll = self.git_log_scroll.min(self.git_log_cache.len().saturating_sub(th * 60 / 100));
        self.commit_scroll = self.commit_scroll.min(self.saved_commits.len().saturating_sub(th * 60 / 100));
    }
    pub fn rebuild_tree(&mut self) {
        let prev = self.nodes.get(self.selected_index).map(|n| n.path.clone());
        self.nodes.clear();
        if !self.root_dir.join("Cargo.toml").is_file() { self.selected_index = 0; return; }
        self.collect_nodes(&self.root_dir.clone(), ""); self.checked_files.retain(|p| p.exists());
        if let Some(p) = prev { if let Some(pos) = self.nodes.iter().position(|n| n.path == p) { self.selected_index = pos; return; } }
        if self.selected_index >= self.nodes.len() { self.selected_index = self.nodes.len().saturating_sub(1); }
    }
    fn collect_nodes(&mut self, dir: &Path, anc: &str) {
        let Ok(rd) = fs::read_dir(dir) else { return; };
        let mut entries: Vec<_> = rd.flatten().filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if matches!(name.as_str(), ".git" | "target" | ".DS_Store" | "code_complet.txt") { return None; }
            let path = e.path();
            let is_dir = fs::symlink_metadata(&path).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false);
            Some((path, name, is_dir))
        }).collect();
        let split_ext = |name: &str, is_dir: bool| -> (String, String) {
            if is_dir { return (name.to_string(), String::new()); }
            if let Some((s, e)) = name.rsplit_once('.') {
                if !s.is_empty() && !e.is_empty() { return (s.to_string(), e.to_string()); }
            }
            (name.to_string(), String::new())
        };
        entries.sort_by(|a, b| {
            let (sa, ea) = split_ext(&a.1, a.2);
            let (sb, eb) = split_ext(&b.1, b.2);
            b.2.cmp(&a.2).then_with(|| ea.to_lowercase().cmp(&eb.to_lowercase())).then_with(|| sa.to_lowercase().cmp(&sb.to_lowercase()))
        });
        let count = entries.len();
        for (idx, (path, name, is_dir)) in entries.into_iter().enumerate() {
            let is_last = idx + 1 == count;
            let (stem, ext) = split_ext(&name, is_dir);
            let conn = if anc.is_empty() { "" } else if is_last { "└── " } else { "├── " };
            self.nodes.push(TreeNode { path: path.clone(), name, stem, ext, prefix: format!("{anc}{conn}"), is_dir });
            if is_dir {
                let next_anc = if anc.is_empty() { " ".to_string() } else { format!("{anc}{}", if is_last { "    " } else { "│   " }) };
                self.collect_nodes(&path, &next_anc);
            }
        }
    }
    pub fn move_up(&mut self) { match self.active_pane { ActivePane::Tree if self.selected_index > 0 => { self.selected_index -= 1; self.load_selected_preview(); } ActivePane::Preview => { self.preview_scroll = self.preview_scroll.saturating_sub(1); } _ => {} } }
    pub fn move_down(&mut self) { match self.active_pane { ActivePane::Tree if self.selected_index + 1 < self.nodes.len() => { self.selected_index += 1; self.load_selected_preview();
        } ActivePane::Preview if self.preview_scroll + 1 < self.preview_lines.len() => { self.preview_scroll += 1; } _ => {} } }
    pub fn page_up(&mut self) { self.preview_scroll = self.preview_scroll.saturating_sub(15); }
    pub fn page_down(&mut self) { if !self.preview_lines.is_empty() { self.preview_scroll = (self.preview_scroll + 15).min(self.preview_lines.len() - 1); } }
    pub fn nav_list(cursor: &mut usize, len: usize, delta: isize) { if len > 0 { *cursor = (*cursor as isize + delta).clamp(0, len as isize - 1) as usize; } }
    pub fn nav_scroll(scroll: &mut usize, delta: isize) { *scroll = (*scroll as isize + delta).max(0) as usize; }
    pub fn nav_expandable(cursor: &mut usize, expanded: Option<usize>, scroll: &mut usize, len: usize, delta: isize) {
        if expanded.is_some() { Self::nav_scroll(scroll, delta); } else { Self::nav_list(cursor, len, delta); }
    }
    pub fn ext_col_width(&self) -> usize { self.nodes.iter().map(|n| n.ext.chars().count()).max().unwrap_or(2).max(2) }
    pub fn tree_pane_width(&self, total_w: u16) -> u16 {
        let ext_w = self.ext_col_width();
        let content_w = self.nodes.iter().map(|n| ext_w + 1 + n.prefix.chars().count() + n.stem.chars().count() + usize::from(n.is_dir)).max().unwrap_or(18) + 3;
        let max_w = (total_w * 32 / 100).max(20);
        (content_w as u16).clamp(18, max_w)
    }

    pub fn toggle_pane(&mut self) { self.active_pane = if self.active_pane == ActivePane::Tree { ActivePane::Preview } else { ActivePane::Tree }; }
    pub fn editor_fish_cmd(path: &Path) -> (String, String, bool) {
        let ed = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| "xdg-open".into());
        let bin = ed.split_whitespace().next().unwrap_or("xdg-open").to_string();
        let is_tui = matches!(bin.as_str(), "hx" | "helix" | "nvim" | "vim" | "vi" | "nano" | "micro" | "kak");
        (bin, format!("{ed} '{}'", path.display().to_string().replace('\'', "'\\''")), is_tui)
    }
    pub fn open_selected_in_editor(&mut self) -> bool {
        let Some(node) = self.nodes.get(self.selected_index).cloned() else { return false; };
        if node.is_dir { self.status_message = "⚠ Sélectionnez un fichier (pas un dossier)".into(); return false; }
        let (bin, cmd, is_tui) = Self::editor_fish_cmd(&node.path);
        if is_tui { return true; }
        match Self::spawn_fish_bg(&cmd, &self.root_dir) {
            Ok(_) => self.status_message = format!("✏ Ouvert dans {bin} : {}", node.name),
            Err(e) => self.status_message = format!("✗ Erreur éditeur ({bin}) : {e}"),
        }
        false
    }
    pub fn load_selected_preview(&mut self) {
        self.preview_scroll = 0;
        let Some(node) = self.nodes.get(self.selected_index).cloned() else { self.preview_title = "Aucun élément".into(); self.preview_lines.clear(); return; };
        let rel = self.rel_path(&node.path);
        if node.is_dir { self.preview_title = format!("Dossier : {rel}/"); self.preview_lines = Vec::new(); return; }
        self.preview_title = rel;
        match fs::read(&node.path) {
            Ok(bytes) if bytes.iter().take(1024).any(|&b| b == 0) => { self.preview_lines = vec![format!("[Fichier binaire — {} octet(s)]", bytes.len())]; }
            Ok(bytes) => {
                self.preview_lines = String::from_utf8_lossy(&bytes).lines().map(crate::ui::clean_display_line).collect();
                if self.preview_lines.is_empty() { self.preview_lines.push("[Fichier vide]".into()); }
            }
            Err(e) => { self.preview_lines = vec![format!("Erreur : {e}")]; }
        }
    }
}
