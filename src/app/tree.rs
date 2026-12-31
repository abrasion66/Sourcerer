//! Arbre de fichiers, navigation et defilements.
//! Piege : garder curseur et scroll coherents apres rebuild_tree.
use super::{ActivePane, App, TreeNode};
use std::fs;
use std::path::Path;

impl App {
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
