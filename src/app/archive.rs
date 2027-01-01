//! Archivage, restauration et destruction de projet.
//! Pieges : destruction limitee aux enfants directs du dossier
//! projets, voir destroy_target_ok. Restauration : dossier
//! temporaire unique, ecrasement assume, securite sur GitHub.
use super::{App, TreeNode};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;

fn copy_tree(src: &std::path::Path, dst: &std::path::Path) -> bool {
    let md = match fs::symlink_metadata(src) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if md.is_dir() && !md.file_type().is_symlink() {
        if fs::create_dir_all(dst).is_err() { return false; }
        match fs::read_dir(src) {
            Ok(rd) => rd.flatten()
                .all(|e| copy_tree(&e.path(), &dst.join(e.file_name()))),
            Err(_) => false,
        }
    } else {
        fs::copy(src, dst).is_ok()
    }
}

fn civil_from_days(days: i64) -> (i64, u64, u64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 {
        mp + 3
    } else {
        mp - 9
    };
    (yoe as i64 + era * 400 + i64::from(m <= 2), m, d)
}

fn paris_offset_secs(utc_s: i64) -> i64 {
    let (_, m, d) = civil_from_days(utc_s.div_euclid(86400));
    let d = d as i64;
    let dow = (utc_s.div_euclid(86400) + 4).rem_euclid(7);
    let h = utc_s.rem_euclid(86400) / 3600;
    let last_sun = d - dow;
    let is_dst = match m {
        4..=9 => true, 3 => last_sun >= 25 && (d > last_sun || h >= 1), 10 => last_sun < 25 || (d == last_sun && h < 1), _ => false
    };
    if is_dst {
        7200
    } else {
        3600
    }
}

fn fmt_sys_time(st: std::time::SystemTime, compact: bool) -> String {
    let utc_s = st.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let s = utc_s + paris_offset_secs(utc_s);
    let (y, m, d) = civil_from_days(s.div_euclid(86400));
    let rem = s.rem_euclid(86400) as u64;
    let (h, mi, sc) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    if compact {
        format!("{:02}{:02}{:02}{:02}{:02}{:02}", y % 100, m, d, h, mi, sc)
    } else {
        format!("{:02}/{:02}/{:04} {:02}:{:02}:{:02}", d, m, y, h, mi, sc)
    }
}

fn destroy_ok(root: &Path, parent: &Path, pkg: Option<&str>, self_pkg: &str) -> bool {
    root.parent() == Some(parent) && pkg != Some(self_pkg) && root.join("Cargo.toml").is_file()
}

impl App {
    pub fn archive_with_suffix(&mut self, suffix: &str) { if self.archive_rx.is_some() { return; } if !super::archive_patch::has_7z() { self.splash_info.negative("7zip non installé : archivage désactivé"); return; } let ts = fmt_sys_time(std::time::SystemTime::now(), true); self.archive_modal = Some((ts,
        self.project_bin_name(), suffix.to_string(), 0, self.archive_fmt.clone())); self.confirm_project_archive(); self.archive_modal = None; }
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
        let mut fname = format!("{stem}.{ext}"); let mut dup = 1; while self.archive_dir.join(&fname).exists() { dup += 1; fname = format!("{stem}_{dup}.{ext}"); }
        let out = crate::clipboard::ram_dir().join(format!("{fname}.{}", std::process::id())); let final_out = self.archive_dir.join(&fname);
        let root = self.root_dir.clone();
        let mx = match self.archive_lvl { 0 => "-mx=1", 2 => "-mx=9", _ => "-mx=5" };
        let (tx, rx) = mpsc::channel();
        self.archive_rx = Some(rx);
        self.status_message = format!("⏳ Archivage : {fname}...");
        std::thread::spawn(move || {
            let ok = { let mut a: Vec<String> = vec!["a".into(), mx.into()]; if ext == "zip" { a.push("-tzip".into()); }
                a.extend(super::IGNORED_NAMES.iter().map(|n| format!("-xr!{n}")));
                a.extend(["-xr!*.zip".into(), "-xr!*.7z".into(), out.display().to_string(), ".".into()]);
                Command::new("7z").args(&a).current_dir(&root).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) };
            std::thread::sleep(std::time::Duration::from_millis(350));
            let copied = ok && fs::copy(&out, &final_out).is_ok(); let _ = fs::remove_file(&out); let sz = if copied { fs::metadata(&final_out).map(|m| m.len()).unwrap_or(0) } else { 0 };
            let _ = tx.send((ok && sz > 0, fname, sz));
        });
    }
    pub fn fmt_size(b: u64) -> String { if b < 1024 { format!("{b} o") } else if b < 1048576 { format!("{:.1} Ko", b as f64 / 1024.0) } else { format!("{:.1} Mo", b as f64 / 1048576.0) } }
    pub fn restore_selected_archive(&mut self) {
        if self.restore_rx.is_some() { return; }
        let Some((name, path, _, _)) = self.archive_list.get(self.archive_cursor).cloned() else { self.status_message = "Aucune archive à restaurer".into(); return; };
        self.archive_modal = None; let root = self.root_dir.clone(); let (tx, rx) = mpsc::channel(); self.restore_rx = Some(rx); self.status_message = format!("⏳ Restauration : {name}...");
        std::thread::spawn(move || {
            let tmp = {
                let base = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos()).unwrap_or(0);
                let mut found = None;
                for i in 0..100u32 {
                    let cand = crate::clipboard::ram_dir().join(format!(
                        "sourcerer_restore_{}_{}_{}",
                        std::process::id(), base, i));
                    if fs::create_dir(&cand).is_ok() {
                        found = Some(cand);
                        break;
                    }
                }
                found.unwrap_or_else(|| crate::clipboard::ram_dir().join(
                    format!("sourcerer_restore_absent_{}_{}",
                        std::process::id(), base)))
            };
            let extracted = super::archive_patch::extract_archive(&name, &path, &tmp);
            let ok = extracted && tmp.join("Cargo.toml").is_file() && {
                let backup = root.join(format!(".sourcerer_backup_{}", std::process::id()));
                let _ = fs::remove_dir_all(&backup);
                if fs::create_dir(&backup).is_err() { false } else {
                    let mut backed = true;
                    if let Ok(rd) = fs::read_dir(&root) {
                        for e in rd.flatten() {
                            let n = e.file_name();
                            if super::IGNORED_NAMES.contains(&n.to_string_lossy().as_ref()) || e.path() == backup { continue; }
                            if fs::rename(e.path(), backup.join(&n)).is_err() { backed = false; }
                        }
                    } else { backed = false; }
                    let (mut seen, mut moved) = (false, backed);
                    if backed {
                        if let Ok(rd) = fs::read_dir(&tmp) {
                            for e in rd.flatten() {
                                seen = true; if !copy_tree(&e.path(), &root.join(e.file_name())) { moved = false; }
                            }
                        }
                    }
                    let done = seen && moved && root.join("Cargo.toml").is_file();
                    if done {
                        let _ = fs::remove_dir_all(&backup);
                    } else {
                        if let Ok(rd) = fs::read_dir(&root) {
                            for e in rd.flatten() {
                                let n = e.file_name();
                                if super::IGNORED_NAMES.contains(&n.to_string_lossy().as_ref()) || e.path() == backup { continue; }
                                let ep = e.path();
                                if fs::symlink_metadata(&ep).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false) { let _ = fs::remove_dir_all(&ep); } else { let _ = fs::remove_file(&ep); }
                            }
                        }
                        if let Ok(rd) = fs::read_dir(&backup) {
                            for e in rd.flatten() { let _ = fs::rename(e.path(), root.join(e.file_name())); }
                        }
                        let _ = fs::remove_dir_all(&backup);
                    }
                    done
                }
            };
            let _ = fs::remove_dir_all(&tmp);
            let _ = tx.send((ok, name));
        });
    }
    pub fn delete_selected_archive(&mut self) {
        let newer = self.archive_list.get(self.archive_cursor).and_then(|(_, p, _, _)| fs::metadata(p).and_then(|m| m.modified()).ok()).map(|mt| self.archive_list.iter().filter(|(_, p, _, _)| fs::metadata(p).and_then(|m| m.modified()).map(|t| t > mt).unwrap_or(false)).count()).unwrap_or(0);
        if newer < 3 {
            self.status_message = "🔒 Sécurité : les 3 dernières archives sont protégées".into(); self.splash_info.negative("3 dernières archives protégées");
            return;
        }
        if let Some((name, path, _, _)) = self.archive_list.get(self.archive_cursor).cloned() {
            match fs::remove_file(&path) {
                Ok(()) => { self.refresh_last_archive(); self.status_message = format!("🗑 Archive détruite : {name}"); self.splash_info.positive(format!("Archive détruite : {name}")); }
                Err(e) => { self.status_message = format!("✗ Erreur suppression : {e}"); self.splash_info.negative(format!("Erreur suppression : {e}")); }
            }
        }
    }
    pub fn purge_count(len: usize) -> usize { len.saturating_sub(3) }
    pub fn purge_old_archives(&mut self) {
        self.refresh_last_archive();
        let n = Self::purge_count(self.archive_list.len());
        let mut ok = 0;
        for (_, path, _, _) in self.archive_list.iter().take(n) {
            if fs::remove_file(path).is_ok() { ok += 1; }
        }
        self.refresh_last_archive();
        self.status_message = format!(
            "🗑 {ok} archive(s) effacée(s), 3 locked gardées");
        if ok > 0 {
            self.splash_info.positive(
                format!("{ok} archive(s) purgée(s)"));
        } else {
            self.splash_info.positive("Rien à purger, 3 gardées");
        }
    }
    pub fn refresh_last_archive(&mut self) {
        let proj = self.project_bin_name();
        let mut found: Vec<(std::time::SystemTime, String, PathBuf, u64, String)> = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.archive_dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if [".7z",".zip",".tar",".tar.gz",".tgz",".tar.xz",".tar.zst"].iter().any(|e| n.to_lowercase().ends_with(e)) && (n.starts_with(&format!("{proj}_")) || n.contains(&format!("_{proj}.")) || n.contains(&format!("_{proj}_"))) {
                    if let Ok(meta) = e.metadata() { if let Ok(mt) = meta.modified() {
                        let dt = fmt_sys_time(mt, false);
                        found.push((mt, n, e.path(), meta.len(), dt)); } }
                }
            }
        }
        if let Ok(rd) = fs::read_dir(&self.root_dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if [".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst"].iter().any(|x| n.ends_with(x)) && !found.iter().any(|x| x.2 == e.path()) {
                    if let Ok(meta) = e.metadata() { if let Ok(mt) = meta.modified() { found.push((mt, n, e.path(), meta.len(), fmt_sys_time(mt, false))); } }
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
    pub fn open_export_modal(&mut self) { self.close_all_modals(); self.rebuild_tree(); self.export_cursor = self.selected_index.min(self.nodes.len().saturating_sub(1)); self.modal = Some(crate::app::Modal::Export); }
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
        let all: Vec<PathBuf> = self.nodes.iter().filter(|n| !n.is_dir && n.path.file_name().is_none_or(|f| f != "Cargo.lock")).map(|n| n.path.clone()).collect();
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
        let proj_md = format!("{}.md", self.project_bin_name().to_uppercase());
        if self.include_directives {
            for fnm in ["DIRECTIVES.md", "AGENTS.md", "Rulez.IA"] {
                if let Ok(c) = fs::read_to_string(self.projects_dir.join(fnm)) {
                    out.push_str(&format!("===== {fnm} =====\n{c}\n\n"));
                }
            }
            if let Ok(c) = fs::read_to_string(self.root_dir.join(&proj_md)) {
                out.push_str(&format!("===== {proj_md} =====\n{c}\n\n"));
            }
        }
        for n in &self.nodes {
            if !n.is_dir && self.checked_files.contains(&n.path) {
                if let Ok(c) = fs::read_to_string(&n.path) {
                    let rel = self.rel_path(&n.path); if self.include_directives && rel == proj_md { continue; }
                    out.push_str(&format!("===== {rel} =====\n{c}\n\n"));
                    count += 1;
                }
            }
        }
        (out, count)
    }
    pub fn export_checked_sources(&mut self, to_ram: bool) {
        let (out, count) = self.collect_checked_sources();
        self.modal = None;
        let stamp = std::process::Command::new("date").arg("+%Y-%m-%d_%H%M%S").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let target = if to_ram { crate::clipboard::ram_dir().join(format!("{}_rust_{stamp}.txt", self.root_name().map(|n| n.replace(" ", "_")).unwrap_or_else(|| "projet".into()))) } else { let _ = fs::create_dir_all(&self.export_dir); self.export_dir.join(format!("{}_source_{stamp}.txt", self.project_bin_name())) };
        match fs::write(&target, &out) {
            Ok(_) if to_ram => { self.copy_file(&target, "Source en RAM"); }
            Ok(_) => { self.status_message = format!("✓ Exporté dans {} ({count} fichiers)", target.display()); self.rebuild_tree(); }
            Err(e) => { self.status_message = format!("✗ Erreur {} : {e}", if to_ram { "RAM" } else { "export" }); }
        }
    }
    pub fn run_source_to_ram(&mut self) { self.export_checked_sources(true); }
    pub fn export_all_to_ram(&mut self) {
        self.open_export_modal();
        self.checked_files = self.nodes.iter()
            .filter(|n| !n.is_dir && n.path.file_name()
                .is_none_or(|f| f != "Cargo.lock"))
            .map(|n| n.path.clone()).collect();
        self.run_source_to_ram();
        if self.status_message.starts_with('\u{2713}') {
            self.splash_info.positive("En mémoire");
        }
    }
    pub fn run_source_to_text(&mut self) { self.export_checked_sources(false); }
    fn destroy_target_ok(&self) -> bool { let (Ok(root), Ok(parent)) = (self.root_dir.canonicalize(), self.projects_dir.canonicalize()) else { return false }; destroy_ok(&root, &parent, self.package_field("name").as_deref(), env!("CARGO_PKG_NAME")) }
    pub fn open_destroy_project_modal(&mut self) {
        self.close_all_modals();
        if !self.destroy_target_ok() {
            self.status_message = "🔒 Sécurité : impossible de détruire ce répertoire".into(); self.splash_info.negative("Destruction refusée : sécurité");
            return;
        }
        self.destroy_project_modal = Some((String::new(), 0));
    }
    pub fn execute_destroy_project(&mut self) {
        let Some((txt, _)) = self.destroy_project_modal.clone() else { return; };
        if txt.trim() != "YES" { return; }
        self.destroy_project_modal = None;
        let Ok(target) = self.root_dir.canonicalize() else { return };
        let name = self.root_name().unwrap_or_else(|| self.project_bin_name());
        if !self.destroy_target_ok() { return; }
        match fs::remove_dir_all(&target) {
            Ok(()) => {
                self.refresh_projects_cache();
                if let Some((_, next_dir)) = self.projects_cache.first().cloned() {
                    self.switch_project(next_dir);
                } else {
                    self.root_dir = self.projects_dir.clone();
                    self.refresh_view();
                }
                self.status_message = format!("💥 Projet détruit : {name}"); self.splash_info.positive(format!("Projet détruit : {name}"));
            }
            Err(e) => { self.status_message = format!("✗ Erreur destruction : {e}"); self.splash_info.negative(format!("Erreur destruction : {e}")); }
        }
    }
}

impl App {
    pub fn open_new_project_modal(&mut self) { self.close_all_modals(); self.new_project_modal = Some((String::new(), 0)); }
    pub fn execute_new_project(&mut self) {
        let Some((txt, _)) = self.new_project_modal.clone() else { return; };
        let name = txt.trim().to_string();
        let valid = !name.is_empty() && name.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == char::from(45) || c == char::from(95));
        if !valid { self.splash_info.negative("Nom invalide : lettres, chiffres, - et _"); return; }
        let dir = self.projects_dir.join(&name);
        if dir.exists() { self.splash_info.negative(format!("Existe déjà : {name}")); return; }
        match std::process::Command::new("cargo").args(["init", "--bin", "--vcs", "none", "--name", &name]).arg(&dir).output() {
            Ok(o) if o.status.success() => { self.new_project_modal = None; self.refresh_projects_cache(); self.switch_project(dir); self.splash_info.positive(format!("Nouveau projet : {name}")); }
            Ok(o) => { let e = String::from_utf8_lossy(&o.stderr); self.splash_info.negative(format!("cargo init : {}", e.lines().last().unwrap_or("échec"))); }
            Err(e) => { self.splash_info.negative(format!("cargo init : {e}")); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{destroy_ok, fmt_sys_time, App};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn test_paris_timezone_dst() {
        let winter = UNIX_EPOCH + Duration::from_secs(1798531200); // 2026-12-29 08:00:00 UTC -> 09:00:00 CET
        assert_eq!(fmt_sys_time(winter, false), "29/12/2026 09:00:00");
        assert_eq!(fmt_sys_time(winter, true), "261229090000");

        let summer = UNIX_EPOCH + Duration::from_secs(1784116800); // 2026-07-15 12:00:00 UTC -> 14:00:00 CEST
        assert_eq!(fmt_sys_time(summer, false), "15/07/2026 14:00:00");
        assert_eq!(App::purge_count(0), 0); assert_eq!(App::purge_count(3), 0); assert_eq!(App::purge_count(10), 7);
        let base = std::env::temp_dir().join(format!("sourcerer_destroy_test_{}", std::process::id()));
        let proj = base.join("MonProjet"); std::fs::create_dir_all(&proj).unwrap(); std::fs::write(proj.join("Cargo.toml"), "x").unwrap();
        assert!(destroy_ok(&proj, &base, Some("monprojet"), "sourcerer"));
        assert!(!destroy_ok(&proj, &base, Some("sourcerer"), "sourcerer"));
        assert!(!destroy_ok(&base, &base, Some("x"), "sourcerer"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
