//! TODO et messages de commit sauvegardes.
use super::App;
use crate::clipboard;

fn push_unique_item(list: &mut Vec<String>, cursor: &mut usize, kind: &str, proj: &str, msg: &str) {
    if !list.iter().any(|m| m == msg) { list.insert(0, msg.to_string()); clipboard::save_lines(kind, proj, list); }
    *cursor = 0;
}
fn upsert_item(list: &mut Vec<String>, cursor: &mut usize, kind: &str, proj: &str, prepend: bool, msg: &str) -> Option<String> {
    let m = msg.trim().to_string(); if m.is_empty() { return None; }
    if prepend || *cursor >= list.len() { list.insert(0, m.clone()); *cursor = 0; } else { list[*cursor] = m.clone(); }
    clipboard::save_lines(kind, proj, list);
    Some(m)
}
fn remove_at_cursor(list: &mut Vec<String>, cursor: &mut usize, kind: &str, proj: &str) {
    if *cursor < list.len() {
        list.remove(*cursor);
        if *cursor >= list.len() && *cursor > 0 { *cursor -= 1; }
        clipboard::save_lines(kind, proj, list);
    }
}

impl App {
    pub fn ensure_update_todo(&mut self) { let proj = self.project_bin_name(); if proj == "sourcerer" && !self.todo_items.iter().any(|m| m == "update") { self.todo_items.push("update".into()); clipboard::save_lines("todo", &proj, &self.todo_items); } }
    pub fn add_todo(&mut self, msg: String) {
        let proj = self.project_bin_name();
        push_unique_item(&mut self.todo_items, &mut self.todo_cursor, "todo", &proj, &msg);
        self.notify_color(format!("TODO ajouté : {msg}"), crate::theme::Theme::INFO, false);
    }
    pub fn promote_todo_to_commit(&mut self) {
        if !self.saved_commits.is_empty() {
            self.status_message = "⚠ Un commit est déjà en attente : envoyez-le (Push) ou supprimez-le avant d'en valider un autre".into();
            return;
        }
        if self.todo_cursor >= self.todo_items.len() { return; }
        let msg = self.todo_items.remove(self.todo_cursor);
        if self.todo_cursor >= self.todo_items.len() && self.todo_cursor > 0 { self.todo_cursor -= 1; }
        clipboard::save_lines("todo", &self.project_bin_name(), &self.todo_items); self.ensure_update_todo();
        self.add_saved_commit(msg.clone());
        self.open_git_dialog();
        if self.git_is_repo_cache { self.git_dialog = Some((crate::git::GitTab::Push, false, String::new(), 0)); }
        self.status_message = format!("✓ Prêt pour Commit & Push : {msg}");
    }
    pub fn save_todo_edit(&mut self, is_new: bool, msg: String) {
        let proj = self.project_bin_name();
        if let Some(m) = upsert_item(&mut self.todo_items, &mut self.todo_cursor, "todo", &proj, is_new, &msg) {
            self.status_message = format!("✓ TODO sauvegardé : {m}"); self.splash_info.positive(format!("TODO sauvegardé : {m}"));
        }
    }
    pub fn remove_todo(&mut self) { let proj = self.project_bin_name(); remove_at_cursor(&mut self.todo_items, &mut self.todo_cursor, "todo", &proj); self.ensure_update_todo(); }
    pub fn commit_txt_path(&self) -> std::path::PathBuf {
        clipboard::cache_dir().join(format!("commit_{}.txt", self.project_bin_name()))
    }
    pub fn export_commits_to_ram(&mut self) {
        if self.saved_commits.is_empty() {
            self.status_message = "ℹ Aucun commit dans commit.txt".into();
            return;
        }
        let mut out = format!("# Journal complet des commits ({} entrée(s)) — {}
# Consigne : Résumer l'ensemble de ces étapes en un seul message de commit clair.

", self.saved_commits.len(), self.project_bin_name());
        for (i, m) in self.saved_commits.iter().rev().enumerate() {
            out.push_str(&format!("{:02}. {}
", i + 1, m));
        }
        let shm = clipboard::ram_dir().join("commit.txt");
        match std::fs::write(&shm, &out) {
            Ok(_) => {
                self.copy_file(&shm, format!("commit.txt {} entrée(s) en RAM", self.saved_commits.len()));
            }
            Err(e) => { self.status_message = format!("✗ Erreur RAM commit.txt : {e}"); self.splash_info.negative(format!("Erreur RAM commit.txt : {e}")); }
        }
    }
    pub fn add_saved_commit(&mut self, msg: String) {
        let proj = self.project_bin_name();
        push_unique_item(&mut self.saved_commits, &mut self.commit_cursor, "commits", &proj, &msg);
        self.notify_ok(format!("Commit ajouté : {msg}"));
    }
    pub fn update_saved_commit(&mut self, msg: String) {
        let proj = self.project_bin_name();
        if let Some(m) = upsert_item(&mut self.saved_commits, &mut self.commit_cursor, "commits", &proj, false, &msg) {
            self.status_message = format!("✓ Commit sauvegardé : {m}"); self.splash_info.positive(format!("Commit sauvegardé : {m}"));
        }
    }
    pub fn remove_saved_commit(&mut self) { let proj = self.project_bin_name(); remove_at_cursor(&mut self.saved_commits, &mut self.commit_cursor, "commits", &proj); }
    pub fn run_commit_msg(&mut self, msg: &str) {
        let m = msg.trim().to_string(); if m.is_empty() { return; }
        let mut add_args = vec!["add".into(), "-A".into(), "--".into()];
        let chosen: Vec<String> = self.git_staged_set.iter().cloned().collect();
        if chosen.is_empty() {
            self.status_message = "⚠ Aucun fichier coché dans Ajouter (add)".into();
            return;
        } add_args.extend(chosen);
        if self.git_rx.is_some() { return; } self.status_message = "⏳ git commit en cours...".into(); self.git_rx = Some(crate::git::spawn_git(self.root_dir.clone(), "git commit".into(), vec![add_args, vec!["commit".into(), "-m".into(), m]]));
        self.saved_commits.clear(); clipboard::save_lines("commits", &self.project_bin_name(), &self.saved_commits); let _ = std::fs::remove_file(self.commit_txt_path());
    }
}
