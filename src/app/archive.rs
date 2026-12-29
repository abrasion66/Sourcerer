use super::{App, TreeNode};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;

fn paris_offset_secs(utc_s: i64) -> i64 {
    let z = utc_s.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i64;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as i64;
    let dow = (utc_s.div_euclid(86400) + 4).rem_euclid(7);
    let h = utc_s.rem_euclid(86400) / 3600;
    let last_sun = d - dow;
    let is_dst = match m {
        4..=9 => true,
        3 => last_sun >= 25 && (d > last_sun || h >= 1),
        10 => last_sun < 25 || (d == last_sun && h < 1),
        _ => false,
    };
    if is_dst { 7200 } else { 3600 }
}

fn fmt_sys_time(st: std::time::SystemTime, compact: bool) -> String {
    let utc_s = st.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64; let s = utc_s + paris_offset_secs(utc_s);
    let z = s.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let rem = s.rem_euclid(86400) as u64;
    let (h, mi, sc) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    if compact { format!("{:02}{:02}{:02}{:02}{:02}{:02}", y % 100, m, d, h, mi, sc) }
    else { format!("{:02}/{:02}/{:04} {:02}:{:02}:{:02}", d, m, y, h, mi, sc) }
}

impl App {
    pub fn archive_with_suffix(&mut self, suffix: &str) { if self.archive_rx.is_some() { return; } let ts = fmt_sys_time(std::time::SystemTime::now(), true); self.archive_modal = Some((ts, self.project_bin_name(), suffix.to_string(), 0, self.archive_fmt.clone())); self.confirm_project_archive(); self.archive_modal = None; }
    pub fn open_archive_modal(&mut self) { self.close_all_modals(); self.archive_btn = 0; self.refresh_last_archive(); self.archive_cursor = self.archive_list.len().saturating_sub(1);
        let ts = fmt_sys_time(std::time::SystemTime::now(), true);
        self.archive_modal = Some((ts, self.project_bin_name(), String::new(), 0, self.archive_fmt.clone()));
    }
    pub fn confirm_project_archive(&mut self) {
        if self.archive_rx.is_some() { return; }
        let Some((ts, proj, suffix, _, ext)) = self.archive_modal.clone() else { return; };
        let clean: String = suffix.trim().chars().filter(|c| !c.is_control() && *c != '/').collect();
        let stem = if clean.is_empty() { format!("{proj}_{ts}") } else { format!("{proj}_{ts}_{clean}") };
        let _ = fs::create_dir_all(&self.archive_dir);
        let fname = format!("{stem}.{ext}");
        let out = self.archive_dir.join(&fname);
        let root = self.root_dir.clone();
        let (mx, zl) = match self.archive_lvl { 0 => ("-mx=1", "-1"), 2 => ("-mx=9", "-9"), _ => ("-mx=5", "-5") };
        let (tx, rx) = mpsc::channel();
        self.archive_rx = Some(rx);
        self.status_message = format!("⏳ Archivage : {fname}...");
        std::thread::spawn(move || {
            let ok = if ext == "7z" { Command::new("7z").args(["a", mx, "-xr!target", "-xr!.git", "-xr!*.zip", "-xr!*.7z", &out.display().to_string(), "."]).current_dir(&root).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) }
            else { Command::new("zip").args(["-r", zl, &out.display().to_string(), ".", "-x", "target/*", ".git/*", "*.zip", "*.7z"]).current_dir(&root).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) };
            std::thread::sleep(std::time::Duration::from_millis(350));
            let sz = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            let _ = tx.send((ok && sz > 0, fname, sz));
        });
    }
    pub fn fmt_size(b: u64) -> String { if b < 1024 { format!("{b} o") } else if b < 1048576 { format!("{:.1} Ko", b as f64 / 1024.0) } else { format!("{:.1} Mo", b as f64 / 1048576.0) } }
    pub fn restore_selected_archive(&mut self) {
        if self.restore_rx.is_some() { return; }
        let Some((name, path, _, _)) = self.archive_list.get(self.archive_cursor).cloned() else { self.status_message = "Aucune archive à restaurer".into(); return; };
        self.archive_modal = None; let root = self.root_dir.clone(); let (tx, rx) = mpsc::channel(); self.restore_rx = Some(rx); self.status_message = format!("⏳ Restauration : {name}...");
        std::thread::spawn(move || {
            if let Ok(rd) = fs::read_dir(&root) { for e in rd.flatten() { let n = e.file_name(); if n == ".git" || n == "target" { continue; } let ep = e.path(); if ep.is_dir() { let _ = fs::remove_dir_all(&ep); } else { let _ = fs::remove_file(&ep); } } }
            let (p_str, out_dir) = (path.display().to_string(), format!("-o{}", root.display()));
            let ok = if name.ends_with(".7z") { Command::new("7z").args(["x", "-aoa", &p_str, &out_dir]).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) } else { Command::new("unzip").args(["-o", &p_str, "-d", &root.display().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) };
            let _ = tx.send((ok, name));
        });
    }
    pub fn delete_selected_archive(&mut self) {
        let len = self.archive_list.len();
        if self.archive_cursor + 3 >= len {
            self.status_message = "🔒 Sécurité : les 3 dernières archives sont protégées".into();
            return;
        }
        if let Some((name, path, _, _)) = self.archive_list.get(self.archive_cursor).cloned() {
            match fs::remove_file(&path) {
                Ok(()) => { self.refresh_last_archive(); self.status_message = format!("🗑 Archive détruite : {name}"); }
                Err(e) => { self.status_message = format!("✗ Erreur suppression : {e}"); }
            }
        }
    }
    pub fn refresh_last_archive(&mut self) {
        let proj = self.project_bin_name();
        let mut found: Vec<(std::time::SystemTime, String, PathBuf, u64, String)> = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.archive_dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if (n.ends_with(".7z") || n.ends_with(".zip")) && (n.starts_with(&format!("{proj}_")) || n.contains(&format!("_{proj}.")) || n.contains(&format!("_{proj}_"))) {
                    if let Ok(meta) = e.metadata() { if let Ok(mt) = meta.modified() {
                        let dt = fmt_sys_time(mt, false);
                        found.push((mt, n, e.path(), meta.len(), dt)); } }
                }
            }
        }
        found.sort_by_key(|x| x.0);
        let best = found.last().map(|(mt, _, _, sz, dt)| (*mt, dt.clone(), *sz));
        self.archive_list = found.into_iter().map(|(_, n, p, sz, dt)| (n, p, sz, dt)).collect();
        if self.archive_cursor >= self.archive_list.len() { self.archive_cursor = self.archive_list.len().saturating_sub(1); }
        self.last_archive_info = match best {
            Some((mt, dt, sz)) => {
                let s = mt.elapsed().map(|d| d.as_secs()).unwrap_or(0);
                let ago = if s < 60 { format!("{s}s") } else if s < 3600 { format!("{}m", s / 60) } else if s < 86400 { format!("{}h{:02}m", s / 3600, (s % 3600) / 60) } else { format!("{}j {}h", s / 86400, (s % 86400) / 3600) };
                format!(" Dernière archive ({proj}) : {dt} — {} (il y a {ago})", Self::fmt_size(sz))
            }
            None => format!(" Dernière archive ({proj}) : aucune ({})", self.archive_dir.display()),
        };
    }
    pub fn apply_dir_picker(&mut self, dir: PathBuf) { match self.dir_picker_target { 0 => { self.projects_dir = dir; self.refresh_projects_cache(); }, 1 => { self.archive_dir = dir; self.refresh_last_archive(); }, _ => self.export_dir = dir } self.save_cfg(); self.dir_picker = None; }
    pub fn load_dir_picker(&mut self, dir: PathBuf) {
        let mut items = Vec::new();
        if let Some(p) = dir.parent() { items.push((".. (Dossier parent)".into(), p.to_path_buf())); }
        if let Ok(rd) = fs::read_dir(&dir) {
            let mut sub: Vec<_> = rd.flatten().filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') { return None; }
                let p = e.path();
                if p.is_dir() { Some((format!("{name}/"), p)) } else { None }
            }).collect();
            sub.sort_by_key(|a| a.0.to_lowercase());
            items.extend(sub);
        }
        self.dir_picker = Some((dir, items, 0));
    }
    pub fn open_export_modal(&mut self) { self.close_all_modals(); self.rebuild_tree(); self.export_cursor = self.selected_index.min(self.nodes.len().saturating_sub(1)); self.export_modal_open = true; }
    pub fn is_node_checked(&self, node: &TreeNode) -> bool {
        if !node.is_dir { return self.checked_files.contains(&node.path); }
        let desc: Vec<_> = self.nodes.iter().filter(|n| !n.is_dir && n.path.starts_with(&node.path)).collect();
        !desc.is_empty() && desc.iter().all(|n| self.checked_files.contains(&n.path))
    }
    pub fn toggle_export_check(&mut self, idx: usize) {
        let Some(node) = self.nodes.get(idx).cloned() else { return; };
        if !node.is_dir { if !self.checked_files.remove(&node.path) { self.checked_files.insert(node.path); } }
        else {
            let check = !self.is_node_checked(&node);
            let targets: Vec<PathBuf> = self.nodes.iter().filter(|n| !n.is_dir && n.path.starts_with(&node.path)).map(|n| n.path.clone()).collect();
            for t in targets { if check { self.checked_files.insert(t); } else { self.checked_files.remove(&t); } }
        }
    }
    pub fn toggle_all_export(&mut self) {
        let all: Vec<PathBuf> = self.nodes.iter().filter(|n| !n.is_dir).map(|n| n.path.clone()).collect();
        if self.checked_files.len() == all.len() { self.checked_files.clear(); } else { self.checked_files = all.into_iter().collect(); }
    }
    pub fn export_move(&mut self, delta: isize, extend: bool) {
        if self.nodes.is_empty() { return; }
        let next = (self.export_cursor as isize + delta).clamp(0, self.nodes.len() as isize - 1) as usize;
        if extend { for i in self.export_cursor.min(next)..=self.export_cursor.max(next) { if let Some(n) = self.nodes.get(i) { if !n.is_dir { self.checked_files.insert(n.path.clone()); } } } }
        self.export_cursor = next;
    }

    fn collect_checked_sources(&self) -> (String, usize) {
        let (mut out, mut count) = (String::new(), 0);
        if self.include_directives {
            for fnm in ["AGENTS.md", "Rulez.IA"] {
                if let Ok(c) = fs::read_to_string(self.projects_dir.join(fnm)) {
                    out.push_str(&format!("===== {fnm} =====\n{c}\n\n"));
                    break;
                }
            }
        }
        for n in &self.nodes {
            if !n.is_dir && self.checked_files.contains(&n.path) {
                if let Ok(c) = fs::read_to_string(&n.path) {
                    let rel = n.path.strip_prefix(&self.root_dir).unwrap_or(&n.path).display();
                    out.push_str(&format!("===== {rel} =====\n{c}\n\n"));
                    count += 1;
                }
            }
        }
        (out, count)
    }
    pub fn export_checked_sources(&mut self, to_ram: bool) {
        let (out, count) = self.collect_checked_sources();
        self.export_modal_open = false;
        let target = if to_ram { PathBuf::from("/dev/shm/source.txt") } else { let _ = fs::create_dir_all(&self.export_dir); self.export_dir.join("source.txt") };
        match fs::write(&target, &out) {
            Ok(_) if to_ram => { crate::clipboard::write_file_uri(&target); self.status_message = format!("✓ {count} fichier(s) en RAM (/dev/shm/source.txt) prêt à coller (Ctrl+V)"); }
            Ok(_) => { self.status_message = format!("✓ Exporté dans {} ({count} fichiers)", target.display()); self.rebuild_tree(); }
            Err(e) => { self.status_message = format!("✗ Erreur {} : {e}", if to_ram { "RAM" } else { "export" }); }
        }
    }
    pub fn run_source_to_ram(&mut self) { self.export_checked_sources(true); }
    pub fn run_source_to_text(&mut self) { self.export_checked_sources(false); }
    pub fn run_makepkg_install(&mut self) {
        let bin = self.project_bin_name();
        let toml = fs::read_to_string(self.root_dir.join("Cargo.toml")).unwrap_or_default();
        let mut ver = String::from("0.1.0");
        let mut desc = format!("Application Rust {bin}");
        let mut in_pkg = false;
        for l in toml.lines() {
            let tr = l.trim();
            if tr.starts_with('[') { in_pkg = tr == "[package]"; continue; }
            if in_pkg {
                if let Some(v) = tr.strip_prefix("version").and_then(|r| r.trim().strip_prefix('=')) { let c = v.trim().trim_matches('"'); if !c.is_empty() { ver = c.replace('-', "_"); } }
                if let Some(d) = tr.strip_prefix("description").and_then(|r| r.trim().strip_prefix('=')) { let c = d.trim().trim_matches('"'); if !c.is_empty() { desc = c.to_string(); } }
            }
        }
        let rdir = self.root_dir.display().to_string().replace('"', "\\\"");
        let safe_desc = desc.replace('"', "\\\"");
        let content = format!("pkgname={bin}\npkgver={ver}\npkgrel=1\npkgdesc=\"{safe_desc}\"\narch=('x86_64' 'aarch64')\nlicense=('MIT')\nmakedepends=('cargo')\n\nbuild() {{\n  cd \"{rdir}\"\n  cargo build --release --locked\n}}\n\npackage() {{\n  cd \"{rdir}\"\n  install -Dm755 \"target/release/{bin}\" \"$pkgdir/usr/bin/{bin}\"\n}}\n");
        let shm_pkg = format!("/dev/shm/PKGBUILD_{bin}");
        if let Err(e) = fs::write(&shm_pkg, content) { self.status_message = format!("✗ Erreur RAM PKGBUILD : {e}"); return; }
        let script = format!("mkdir -p /dev/shm/makepkg_{bin}; cd /dev/shm/makepkg_{bin}; makepkg -f -p {shm_pkg} -si --noconfirm; set st $status; rm -rf /dev/shm/makepkg_{bin} {shm_pkg}; echo; read -P 'Termine (code $st) - Entree pour fermer... ' _");
        let terms: &[(&str, &[&str])] = &[("foot", &[]), ("kitty", &[]), ("alacritty", &["-e"]), ("wezterm", &["start", "--"]), ("ghostty", &["-e"]), ("ptyxis", &["--"]), ("gnome-terminal", &["--"]), ("konsole", &["-e"]), ("xterm", &["-e"])];
        for (t, pre) in terms {
            let mut args: Vec<&str> = pre.to_vec(); args.extend(["fish", "-c", &script]);
            if Command::new(t).args(&args).current_dir(&self.root_dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
                self.status_message = format!("📦 makepkg (RAM) lance dans {t} ({bin})");
                return;
            }
        }
        let _ = fs::remove_file(&shm_pkg);
        self.status_message = "⚠ Aucun terminal detecte pour makepkg -si".into();
    }
    pub fn open_destroy_project_modal(&mut self) {
        self.close_all_modals();
        if self.project_bin_name() == "sourcerer" || !self.root_dir.join("Cargo.toml").is_file() {
            self.status_message = "🔒 Sécurité : impossible de détruire ce répertoire".into();
            return;
        }
        self.destroy_project_modal = Some((String::new(), 0));
    }
    pub fn execute_destroy_project(&mut self) {
        let Some((txt, _)) = self.destroy_project_modal.clone() else { return; };
        if txt.trim() != "YES" { return; }
        self.destroy_project_modal = None;
        let target = self.root_dir.clone();
        let name = self.root_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.project_bin_name());
        if name == "sourcerer" || !target.join("Cargo.toml").is_file() { return; }
        match fs::remove_dir_all(&target) {
            Ok(()) => {
                self.refresh_projects_cache();
                if let Some((_, next_dir)) = self.projects_cache.first().cloned() {
                    self.switch_project(next_dir);
                } else {
                    self.root_dir = self.projects_dir.clone();
                    self.refresh_view();
                }
                self.status_message = format!("💥 Projet détruit : {name}");
            }
            Err(e) => { self.status_message = format!("✗ Erreur destruction : {e}"); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_sys_time;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn test_paris_timezone_dst() {
        let winter = UNIX_EPOCH + Duration::from_secs(1798531200); // 2026-12-29 08:00:00 UTC -> 09:00:00 CET
        assert_eq!(fmt_sys_time(winter, false), "29/12/2026 09:00:00");
        assert_eq!(fmt_sys_time(winter, true), "261229090000");

        let summer = UNIX_EPOCH + Duration::from_secs(1784116800); // 2026-07-15 12:00:00 UTC -> 14:00:00 CEST
        assert_eq!(fmt_sys_time(summer, false), "15/07/2026 14:00:00");
    }
}
