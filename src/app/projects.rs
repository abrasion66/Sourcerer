//! Liste des projets et bascule de projet courant.
//! Piege : switch_project reinitialise l'etat lie a l'ancien projet.
use super::App;
use crate::clipboard;
use std::fs;
use std::path::{Path, PathBuf};

impl App {
    pub fn package_field(&self, key: &str) -> Option<String> { let toml = fs::read_to_string(self.root_dir.join("Cargo.toml")).ok()?; let mut in_pkg = false; for line in toml.lines() { let tr = line.trim(); if tr.starts_with(char::from(91)) { in_pkg = tr == "[package]"; continue; }
            if in_pkg { if let Some(v) = tr.strip_prefix(key).and_then(|r| r.trim().strip_prefix(char::from(61))) { let c = v.trim().trim_matches(char::from(34)).trim_matches(char::from(39)); if !c.is_empty() { return Some(c.into()); } } } } None }
    pub fn package_list(&self, key: &str) -> Vec<String> { let Ok(toml) = fs::read_to_string(self.root_dir.join("Cargo.toml")) else { return Vec::new() }; let mut in_meta = false; for line in toml.lines() { let tr = line.trim(); if tr.starts_with(char::from(91)) { in_meta = tr == "[package.metadata.sourcerer]"; continue; }
            if in_meta { if let Some(v) = tr.strip_prefix(key).and_then(|r| r.trim().strip_prefix(char::from(61))) { return v.split(char::from(34)).skip(1).step_by(2).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._+".contains(c))).map(|s| s.to_string()).collect(); } } } Vec::new() }
    pub fn root_name(&self) -> Option<String> { self.root_dir.file_name().map(|n| n.to_string_lossy().into_owned()) }
    pub fn rel_path(&self, p: &Path) -> String { p.strip_prefix(&self.root_dir).unwrap_or(p).display().to_string() }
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
    pub fn switch_project(&mut self, dir: PathBuf) {
        self.root_dir = dir;
        self.selected_index = 0; self.preview_scroll = 0; self.checked_files.clear(); self.modified_files.clear(); self.file_mtimes.clear();
        self.crates_backup = None; self.git_staged_set.clear(); self.git_status_data = None; self.preview_sel = None;
        if let Some(plan) = self.patch_plan.take() { let _ = fs::remove_dir_all(&plan.tmp); }
        let proj = self.project_bin_name();
        self.cmd_logs = Self::load_persisted_logs(&proj);
        self.unseen_logs.clear();
        self.log_cursor = 0;
        self.log_expanded = None;
        self.todo_items = clipboard::load_lines("todo", &proj); self.ensure_update_todo();
        self.todo_cursor = 0;
        self.saved_commits = clipboard::load_lines("commits", &proj);
        self.commit_cursor = 0;
        self.commit_scroll = 0;
        self.commit_expanded = None;
        self.refresh_view();
        self.refresh_last_archive();
        clipboard::save_last_project(&self.root_dir); self.save_cfg(); self.status_message = format!("✓ Projet actif : {}", self.project_bin_name());
    }
}
