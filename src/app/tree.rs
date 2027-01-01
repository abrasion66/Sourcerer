//! Arbre de fichiers, navigation et defilements.
//! Piege : garder curseur et scroll coherents apres rebuild_tree.
use super::{ActivePane, App, TreeNode};
use std::fs;
use std::path::Path;
use std::process::Command;

fn archive_preview_lines(path: &Path) -> Vec<String> {
            let lname = path.display().to_string().to_lowercase();
            let entries: Vec<(String, bool, u64)> = if [".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst"].iter().any(|e| lname.ends_with(e)) {
                match Command::new("tar").args(["-tvf", &path.display().to_string()]).output() {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| { let parts: Vec<&str> = l.split_whitespace().collect(); if parts.len() < 6 { return None; } let name = parts[5..].join(" "); let clean = name.trim_start_matches("./").trim_end_matches(char::from(47)).to_string(); if clean.is_empty() { None } else { Some((clean, parts[0].starts_with(char::from(100)) || name.ends_with(char::from(47)), parts[2].parse().unwrap_or(0))) } }).collect(),
                    Ok(o) => return vec![format!("Erreur archive : {}", String::from_utf8_lossy(&o.stderr).trim())],
                    Err(e) => return vec![format!("Erreur archive : {e}")],
                }
            } else {
                match Command::new("7z").args(["l", "-ba", &path.display().to_string()]).output() {
                    Ok(o) if o.status.success() => {
                        let raw = String::from_utf8_lossy(&o.stdout).into_owned();
                        let mut entries: Vec<(String, bool, u64)> = Vec::new();
                        for l in raw.lines() {
                            let parts: Vec<&str> = l.split_whitespace().collect();
                            if parts.len() < 6 { continue; }
                            let size: u64 = parts[3].parse().unwrap_or(0);
                            let name = parts[5..].join(" ");
                            let clean = name.trim_start_matches("./").trim_end_matches(char::from(47)).to_string();
                            if clean.is_empty() { continue; }
                            let is_dir = parts[2].starts_with(char::from(68)) || name.ends_with(char::from(47));
                            entries.push((clean, is_dir, size));
                        }
                        entries
                    }
                    Ok(o) => return vec![format!("Erreur archive : {}", String::from_utf8_lossy(&o.stderr).trim())],
                    Err(e) => return vec![format!("Erreur archive : {e}")],
                }
            };
            let ext_w = entries.iter().filter(|(_, d, _)| !d).filter_map(|(n, _, _)| n.rsplit(char::from(46)).next().filter(|e| !e.contains(char::from(47)))).map(|e| e.chars().count()).max().unwrap_or(2).max(2);
                    let mut lines = vec!["Maintenir Espace 2s pour appliquer le patch, relacher avant la fin = rien ecrase".into(), String::new(), format!("Archive : {} entree(s)", entries.len()), String::new()];
                    for (idx, (path, is_dir, size)) in entries.iter().enumerate() {
                        let comps: Vec<&str> = path.split(char::from(47)).collect();
                        let depth = comps.len() - 1;
                        let last_of = |level: usize, comps: &[&str]| -> bool {
                            let parent = &comps[..level];
                            let mut last = comps[level];
                            for (p2, _, _) in &entries {
                                let c2: Vec<&str> =
                                    p2.split(char::from(47)).collect();
                                if c2.len() > level && &c2[..level] == parent {
                                    last = c2[level]
                                }
                            }
                            last == comps[level]
                        };
                        let mut prefix = String::new();
                        for level in 0..depth { prefix.push_str(if last_of(level, &comps) { "    " } else { "│   " }); }
                        if depth > 0 { prefix.push_str(if last_of(depth, &comps) { "└── " } else { "├── " }); }
                        let base = comps[depth];
                        let (stem, ext) = if *is_dir { (format!("{base}/"), String::new()) } else if let Some((st, e)) = base.rsplit_once(char::from(46)) { if st.is_empty() { (base.to_string(), String::new()) } else { (st.to_string(), e.to_string()) } } else { (base.to_string(), String::new()) };
                        let _ = idx;
                        if *is_dir { lines.push(format!("{ext:<ext_w$} {prefix}{stem}")); } else { lines.push(format!("{ext:<ext_w$} {prefix}{stem}  ({})", App::fmt_size(*size))); }
                    }
                    if lines.len() <= 2 { lines.push("[Archive vide]".into()); }
            lines
}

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
            if super::IGNORED_NAMES.contains(&name.as_str()) { return None; }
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
    pub fn move_up(&mut self) {
        if self.patch_plan.is_some() { self.cancel_patch(); }
        match self.active_pane {
            ActivePane::Tree if self.selected_index > 0 => {
                self.selected_index -= 1;
                self.load_selected_preview();
            }
            ActivePane::Preview => {
                self.preview_scroll =
                    self.preview_scroll.saturating_sub(1);
            }
            _ => {}
        }
    }
    pub fn move_down(&mut self) { if self.patch_plan.is_some() { self.cancel_patch(); } match self.active_pane { ActivePane::Tree if self.selected_index + 1 < self.nodes.len() => { self.selected_index += 1; self.load_selected_preview();
        } ActivePane::Preview if self.preview_scroll + 1 < self.preview_lines.len() => { self.preview_scroll += 1; } _ => {} } }
    pub fn page_up(&mut self) { if self.active_pane == ActivePane::Tree { if self.patch_plan.is_some() { self.cancel_patch(); } self.selected_index = self.selected_index.saturating_sub(15); self.load_selected_preview(); } else { self.preview_scroll = self.preview_scroll.saturating_sub(15); } }
    pub fn page_down(&mut self) { if self.active_pane == ActivePane::Tree { if self.patch_plan.is_some() { self.cancel_patch(); }
            if !self.nodes.is_empty() { self.selected_index = (self.selected_index + 15).min(self.nodes.len() - 1); self.load_selected_preview(); } } else if !self.preview_lines.is_empty() { self.preview_scroll = (self.preview_scroll + 15).min(self.preview_lines.len() - 1); } }
    pub fn tree_home(&mut self) { if self.active_pane == ActivePane::Tree { if self.patch_plan.is_some() { self.cancel_patch(); } self.selected_index = 0; self.load_selected_preview(); } else { self.preview_scroll = 0; } }
    pub fn tree_end(&mut self) { if self.active_pane == ActivePane::Tree { if self.patch_plan.is_some() { self.cancel_patch(); } self.selected_index = self.nodes.len().saturating_sub(1); self.load_selected_preview(); } else { self.preview_scroll = self.preview_lines.len().saturating_sub(1); } }
    pub fn nav_list(cursor: &mut usize, len: usize, delta: isize) { if len > 0 { *cursor = (*cursor as isize + delta).clamp(0, len as isize - 1) as usize; } }
    pub fn nav_scroll(scroll: &mut usize, delta: isize) { *scroll = (*scroll as isize + delta).max(0) as usize; }
    pub fn nav_expandable(cursor: &mut usize, expanded: Option<usize>, scroll: &mut usize, len: usize, delta: isize) {
        if expanded.is_some() { Self::nav_scroll(scroll, delta); } else { Self::nav_list(cursor, len, delta); }
    }
    pub fn ext_col_width(&self) -> usize { self.nodes.iter().map(|n| n.ext.chars().count()).max().unwrap_or(2).max(2) }
    pub fn tree_pane_width(&self, total_w: u16) -> u16 {
        let ext_w = self.ext_col_width();
        let content_w = self.nodes.iter().map(|n| ext_w + 1 + n.prefix.chars().count() + n.stem.chars().count() + usize::from(n.is_dir)).max().unwrap_or(18) + 3;
        let max_w = ((total_w as u32 * 32 / 100) as u16).max(20);
        (content_w as u16).clamp(18, max_w)
    }

    pub fn toggle_pane(&mut self) { self.active_pane = if self.active_pane == ActivePane::Tree { ActivePane::Preview } else { ActivePane::Tree }; }
    pub fn editor_bash_cmd(path: &Path) -> (String, String, bool) {
        let ed = std::env::var("VISUAL").ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| std::env::var("EDITOR").ok()
                .filter(|v| !v.trim().is_empty()))
            .unwrap_or_else(|| ["micro", "hx", "helix",
                "nvim", "vim", "nano", "kak", "vi"]
                .iter().find(|b| Path::new(&format!("/usr/bin/{b}"))
                    .exists()
                    || Path::new(&format!("/usr/local/bin/{b}"))
                        .exists())
                .map(|b| b.to_string())
                .unwrap_or_else(|| "xdg-open".into()));
        let bin = ed.split_whitespace().next().unwrap_or("xdg-open").rsplit("/").next().unwrap_or("xdg-open").to_string();
        let is_tui = matches!(bin.as_str(), "hx" | "helix" | "nvim" | "vim" | "vi" | "nano" | "micro" | "kak");
        (bin, format!("{ed} '{}'", path.display().to_string().replace('\'', "'\\''")), is_tui)
    }
    pub fn open_selected_in_editor(&mut self) -> bool {
        let Some(node) = self.nodes.get(self.selected_index).cloned() else { return false; };
        if node.is_dir { self.status_message = "⚠ Sélectionnez un fichier (pas un dossier)".into(); return false; }
        if crate::app::archive_patch::is_tar_name(&node.name) { self.start_patch_archive(Some(node.path.clone())); return false; }
        let (bin, cmd, is_tui) = Self::editor_bash_cmd(&node.path);
        if is_tui { return true; }
        match Self::spawn_bash_bg(&cmd, &self.root_dir) {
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
        self.preview_title = rel.clone();
        if [".7z", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst", ".zip"].iter().any(|e| node.name.ends_with(e)) {
            if !self.patch_auto_suppress { self.start_patch_archive(Some(node.path.clone())); if self.patch_plan.is_some() { return; } }
            self.preview_title = format!("{rel} (archive) - Espace 2s : patch");
            self.preview_lines = vec!["⏳ Lecture archive...".into()];
            let (tx, rx) = std::sync::mpsc::channel(); self.preview_archive_rx = Some(rx); let path = node.path.clone();
            std::thread::spawn(move || { let lines = archive_preview_lines(&path); let _ = tx.send((path, lines)); });
            return;
        }
        let total = fs::metadata(&node.path).map(|m| m.len()).unwrap_or(0);
        let capped = fs::File::open(&node.path).and_then(|f| { use std::io::Read as _; let mut b = Vec::new(); f.take(262144).read_to_end(&mut b).map(|_| b) });
        match capped {
            Ok(bytes) if bytes.iter().take(1024).any(|&b| b == 0) => { self.preview_lines = vec![format!("[Fichier binaire — {total} octet(s)]")]; }
            Ok(bytes) => {
                let truncated = total > bytes.len() as u64;
                self.preview_lines = String::from_utf8_lossy(&bytes).lines().map(crate::ui::clean_display_line).collect();
                if self.preview_lines.is_empty() { self.preview_lines.push("[Fichier vide]".into()); }
                if truncated { self.preview_lines.push(String::new()); self.preview_lines.push(format!("[Apercu tronque a 256 Ko : {total} octet(s) au total]")); }
            }
            Err(e) => { self.preview_lines = vec![format!("Erreur : {e}")]; }
        }
    }
}
