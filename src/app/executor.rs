//! Execution des commandes BIP recues par le presse-papiers.
//! Pieges : pending_cmd capture toutes les touches tant qu'elle est
//! active, Entree valide, Echap annule. Le bouclier RAM peut
//! restaurer un fichier modifie, voir la balise FORCE. Les prefixes
//! de balise sont retires ici pour le journal, garder la liste a jour.
use super::{ActivePane, App, ClipTab, CmdLog};
use crate::clipboard;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn is_read_cmd(clean: &str) -> bool { let bins = ["grep", "sed", "awk", "cat", "head", "tail", "rg", "find", "ls"]; let segs: Vec<&str> = clean.split(&[';', '&',
    '|']).map(str::trim).filter(|s| !s.is_empty()).collect(); !segs.is_empty() && !clean.contains('>') && segs.iter().all(|seg| bins.contains(&seg.split_whitespace().next().unwrap_or("")) && !(seg.starts_with("sed ") && seg.contains(" -i")) && !seg.contains(" -delete") && !seg.contains(" -exec") && !seg.contains("system(") && !seg.contains("--pre")) }

impl App {
    fn mark_handled(&mut self, hash: u64) { self.handled_hashes.insert(hash); clipboard::save_hash(hash); }
    fn current_log(&self) -> Option<CmdLog> { self.cmd_logs.get(self.log_cursor).cloned() }
    pub fn toggle_clip_viewer(&mut self) { self.close_all_modals();
        self.clip_scroll = 0; self.clip_contents = clipboard::read_both();
        self.clip_viewer = match self.clip_viewer { None | Some(ClipTab::Primary) => Some(ClipTab::Clipboard), Some(ClipTab::Clipboard) => Some(ClipTab::Primary) };
    }
    pub fn apply_pending_cmd(&mut self) {
        if self.cargo_running.is_some() { self.status_message = "Cargo en cours, commande en attente".into(); return; }
        if let Some((hash, cmd)) = self.pending_cmd.take() {
            self.mark_handled(hash);
            if let Some(cargo_cmd) = Self::contains_cargo_cmd(&cmd) { self.launch_custom_cargo(cargo_cmd); } else { self.execute_auto_cmd(hash, cmd); }
        }
    }
    pub fn dismiss_pending_cmd(&mut self) { if let Some((hash, _)) = self.pending_cmd.take() { self.mark_handled(hash); self.status_message = "Commande ignorée".into(); } }
    fn watch_paths(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        let mut stack = vec![self.root_dir.clone()];
        while let Some(dir) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&dir) { for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if super::IGNORED_NAMES.contains(&name.as_str()) { continue; }
                let p = e.path();
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { stack.push(p); } else if p.is_file() { paths.push(p); }
            } }
        }
        paths
    }
    pub fn sync_mtimes(&mut self) { for p in self.watch_paths() { if let Ok(mt) = fs::metadata(&p).and_then(|m| m.modified()) { self.file_mtimes.insert(p, mt); } } }
    pub fn watch_external(&mut self) {
        let paths = self.watch_paths();
        if self.file_mtimes.is_empty() { self.sync_mtimes(); return; }
        let mut changed: Vec<PathBuf> = Vec::new();
        for p in &paths { if let Ok(mt) = fs::metadata(p).and_then(|m| m.modified()) { match self.file_mtimes.get(p) { Some(old) if *old == mt => {} _ => { self.file_mtimes.insert(p.clone(), mt); changed.push(p.clone()); } } } }
        let path_set: std::collections::HashSet<&PathBuf> = paths.iter().collect(); let gone: Vec<PathBuf> = self.file_mtimes.keys().filter(|p| !path_set.contains(p)).cloned().collect();
        for p in &gone { self.file_mtimes.remove(p); }
        if changed.is_empty() && gone.is_empty() { return; }
        for p in &changed { self.modified_files.entry(p.clone()).or_insert(0); }
        let sel = self.nodes.get(self.selected_index).map(|n| n.path.clone());
        self.rebuild_tree();
        if let Some(sp) = &sel { if let Some(pos) = self.nodes.iter().position(|n| &n.path == sp) { self.selected_index = pos; } }
        if self.patch_plan.is_none() && sel.as_ref().map(|sp| changed.contains(sp)).unwrap_or(false) { self.load_selected_preview(); }
        if let Some(p) = changed.first() { self.status_message = format!("Changement externe : {}", self.rel_path(p)); }
    }
    fn snap_ram(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut paths = Vec::new();
        crate::estimation::walk_rs(&self.root_dir.join("src"), &mut paths);
        if let Ok(rd) = fs::read_dir(&self.root_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                let small = e.metadata()
                    .map(|m| m.len() <= 1_000_000).unwrap_or(false);
                if p.is_file()
                    && !crate::app::archive_patch::is_tar_name(&name)
                    && !name.ends_with(".7z") && small {
                    paths.push(p);
                }
            }
        }
        paths.into_iter()
            .filter_map(|p| fs::read(&p).ok().map(|b| (p, b)))
            .collect()
    }
    fn check_ram(&self, snap: &[(PathBuf, Vec<u8>)]) -> Option<String> {
        let mut hit = Vec::new();
        for (p, old) in snap {
            if !old.is_empty() && fs::read(p).map(|c| c.iter().all(u8::is_ascii_whitespace) || (old.len() > 100 && c.len() * 2 < old.len())).unwrap_or(true) {
                let restored = fs::write(p, old).is_ok();
                if let Some(n) = p.strip_prefix(&self.root_dir).ok().map(|x| x.as_os_str()).or_else(|| p.file_name()) { let name = n.to_string_lossy().into_owned(); hit.push(if restored { name } else { format!("{name} (restauration impossible)") }); }
            }
        }
        if hit.is_empty() { None } else { Some(hit.join(", ")) }
    }
    fn format_log_title(&self, cmd: &str) -> (String, String) {
        let tr_cmd = cmd.trim();
            let (raw_title,
            raw_clean) = if let Some(rest) = tr_cmd.strip_prefix("BIP FORCE #")
                .or_else(|| tr_cmd.strip_prefix("BIP RETOUR ERREUR #")
                .or_else(|| tr_cmd.strip_prefix("BIP RETOUR SORTIE #")
                .or_else(|| tr_cmd.strip_prefix("BIP RETOUR COMMANDE #")
                .or_else(|| tr_cmd.strip_prefix("BIP RETOUR DIFF #")
                .or_else(|| tr_cmd.strip_prefix("BIP RETOUR #"))))))
                .or_else(|| tr_cmd.strip_prefix("BIP RELANCER #"))
        .or_else(|| tr_cmd.strip_prefix("BIP #")) {
            if let Some((ttl, code)) = rest.split_once(char::from(10)) { (Some(ttl.trim()), code.trim()) }
            else { (None, cmd.trim()) }
        } else { (None, tr_cmd) };
        let clean_title = raw_title.map(|s| s.trim_end_matches("# BIP").trim().to_string()).filter(|s| !s.is_empty());
        let mut files: Vec<String> = self.nodes.iter().filter(|n| !n.is_dir).filter_map(|n| {
            let rel = self.rel_path(&n.path);
            if raw_clean.contains(&rel) { Some(rel) } else { None }
        }).collect();
        for tok in raw_clean.split(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '.' | '_' | '-')) {
            if (tok.starts_with("src/") || tok.ends_with(".rs") || tok.ends_with(".md") || tok.ends_with(".toml")) && !files.iter().any(|f| f == tok) {
                files.push(tok.to_string());
            }
        }
        files.dedup();
        let file_lbl = match files.len() { 0 => String::new(), 1 => files[0].clone(), n => format!("{} (+{})", files[0], n - 1) };
        let label = match (file_lbl.is_empty(), clean_title) {
            (false, Some(ttl)) => format!("{file_lbl} — {ttl}"),
            (true, Some(ttl)) => ttl,
            (false, None) => file_lbl,
            (true, None) => raw_clean.trim_end_matches("# BIP").split_whitespace().collect::<Vec<_>>().join(" "),
        };
        (label.chars().take(240).collect(), raw_clean.trim_end_matches("# BIP").trim().to_string())
    }
    fn push_cmd_log(&mut self, id: usize, ok: bool, sanitized: bool, preview: String, error_output: String) { self.unseen_logs.insert(id); self.cmd_logs.insert(0, CmdLog { id, ok, sanitized,
        restored: false, reverted: false, duplicate: false, preview, error_output }); if self.cmd_logs.len() > 50 { self.cmd_logs.truncate(50); } }
        fn finish_log(&mut self, kind: u8, msg: String, status: Option<String>) {
        self.persist_logs(); self.refresh_view(); self.log_cursor = 0; self.log_scroll = 0;
        match kind {
            1 => self.notify_color(msg, crate::theme::Theme::WARN, false),
            2 => { self.copy_latest_log_error_only(); self.status_message = format!("✗ {msg}"); self.splash_info.negative(format!("{msg} → Ctrl+V dans le chat")); self.auto_send_return(); }
            3 => { self.copy_latest_log_error_only(); self.status_message = msg.clone(); self.splash_info.colored(format!("{msg} → Ctrl+V dans le chat"), crate::theme::Theme::RESTORED, true); self.auto_send_return(); }
            _ => { self.status_message = msg.clone(); self.splash_info.positive(msg); }
        }
        if let Some(st) = status { self.status_message = st; }
    }
    pub fn execute_auto_cmd(&mut self, hash: u64, cmd: String) -> bool {
        self.mark_handled(hash);
        let (preview, raw_owned) = self.format_log_title(&cmd);
        let raw_clean = raw_owned.as_str();
        let id = self.cmd_logs.first().map(|l| l.id + 1).unwrap_or(1);
        let (clean, fix_notes) = match crate::autofix::fix_command(raw_clean) {
            Ok((c, notes)) => (c, notes),
            Err(e) => { self.push_cmd_log(id, false, false, preview.clone(), e); self.finish_log(2, format!("#{id:03} ERREUR : {preview} → copié 1er + 2e"), None); return false; }
        };
        
        let snap = self.snap_ram();
        let t0 = std::time::Instant::now();
        match Command::new("bash").args(["-c", &clean]).current_dir(&self.root_dir).stdin(std::process::Stdio::null()).env("CARGO_TARGET_DIR", clipboard::target_dir(&self.project_bin_name())).output() {
            Ok(out) => {
                let filt = |b: &[u8]| String::from_utf8_lossy(b).lines().filter(|l| !l.trim_start().starts_with("Fresh ")).collect::<Vec<_>>().join(std::str::from_utf8(&[10]).unwrap_or(""));
                let (stdout, stderr) = (filt(&out.stdout).trim().to_string(), filt(&out.stderr).trim().to_string());
                let trunc = |s: &str| { let ls: Vec<&str> = s.lines().collect(); if ls.len() > 60 { format!("{}
[... {} lignes coupées ...]
{}", ls[..25].join("\n"), ls.len() - 50, ls[ls.len() - 25..].join("\n")) } else { s.to_string() } };
                let (stdout, stderr) = (trunc(&stdout), trunc(&stderr));
                let code = out.status.code().unwrap_or(-1); let duree = t0.elapsed().as_millis();
                let ok = out.status.success() && !stdout.ends_with("ERREUR");
                let sanitized = !fix_notes.is_empty(); let fix_hdr = fix_notes.join(" | "); let detail = if sanitized { format!("Titre :
{preview}

Autofix :
{fix_hdr}

Originale :
{raw_clean}

Corrigée :
{clean}

Sortie :
{stdout}

Erreur :
{stderr}") } else { format!("Titre :
{preview}

Commande :
{clean}

Sortie :
{stdout}

Erreur :
{stderr}") };
                let branche = crate::git::git_out(&self.root_dir, &["branch", "--show-current"]).unwrap_or_default();
                let detail = format!("{detail}

Code : {code}
Durée : {duree} ms
Contexte : {} ({branche})", self.root_dir.display());
                let detail = if stderr.is_empty() { detail.replace("Erreur :


Code", "Code") } else { detail };
                self.push_cmd_log(id, ok, sanitized, preview.clone(), detail.clone());
                let want_return = cmd.trim_start().starts_with("BIP RETOUR");
                let detail_copy = if cmd.trim_start().starts_with("BIP RETOUR DIFF") { let d = crate::git::git_out(&self.root_dir, &["diff"]).unwrap_or_default(); format!("Titre :
{preview}

Diff :
{d}") } else if cmd.trim_start().starts_with("BIP RETOUR ERREUR") || cmd.trim_start().starts_with("BIP RETOUR #") {
                let e = stderr.lines().filter(|l| { let s = l.trim_start(); s.starts_with("error") || s.starts_with("-->") || s.starts_with("|") }).collect::<Vec<_>>().join("\n");
                let e = if e.is_empty() { stderr.clone() } else { e };
                format!("Titre :
{preview}

Erreur :
{e}") } else if cmd.trim_start().starts_with("BIP RETOUR SORTIE") { format!("Titre :
{preview}

Sortie :
{stdout}") } else if cmd.trim_start().starts_with("BIP RETOUR COMMANDE") { format!("Titre :
{preview}

Commande :
{clean}") } else { detail.clone() };
                let bypass = std::mem::take(&mut self.force_next) || cmd.trim_start().starts_with("BIP FORCE #");
                if let Some(f) = if bypass { None } else { self.check_ram(&snap) } { for part in f.split(", ") { self.modified_files.insert(self.root_dir.join(part), 1);
                    } if let Some(l) = self.cmd_logs.first_mut() { l.ok = false; l.restored = true; l.error_output = format!("🛡 Bouclier RAM : {f} restauré depuis la mémoire.

{}", l.error_output); } self.finish_log(3, format!("Bouclier RAM : {f} restauré → copié 1er + 2e"), None); return false; }
                let mut changed = Vec::new();
                for (path, old_b) in &snap { if fs::read(path).map(|b| &b != old_b).unwrap_or(false) { changed.push(path.clone()); self.file_diffs.entry(path.clone()).or_insert_with(|| String::from_utf8_lossy(old_b).lines().map(crate::ui::clean_display_line).collect()); } }
                if !changed.is_empty() { let st = if ok { 0 } else { 2 }; for p in changed { self.modified_files.insert(p, st); } }
                self.sync_mtimes();
                if ok {
                    let is_read = is_read_cmd(&clean);
                    if is_read || want_return { self.copy(crate::clipboard::Dest::Both, &detail_copy, None); }
                    let st = if is_read || want_return { format!("#{id:03} {preview} → copié, Ctrl+V dans le chat") } else { format!("#{id:03} {preview}") };
                    self.finish_log(if sanitized { 1 } else { 0 }, format!("#{id:03} {preview}"), Some(st)); if is_read || want_return { self.splash_info.rainbow("copié, Ctrl+V dans le chat"); }
                    if want_return { self.auto_send_return(); }
                } else { self.finish_log(2, format!("#{id:03} ERREUR : {preview} → copié 1er + 2e"), None); self.auto_send_return(); }
                ok
            }
            Err(e) => { self.push_cmd_log(id, false, false, preview, format!("Erreur bash : {e}")); self.finish_log(2, format!("#{id:03} Erreur bash → copié 1er + 2e"), None); false }
        }
    }
    pub fn auto_send_return(&mut self) {
        if !self.auto_send { return; }
        self.auto_send_pending = true; self.auto_focus_tried = false; self.auto_send_since = None; self.auto_send_click = !self.window_focused; self.auto_send_ref_app = if self.window_focused { None } else { self.active_app_id.clone() }; self.auto_send_armed_at = Some(std::time::Instant::now());
        self.status_message = "🤖 Retour prêt, envoi dès que tu es dans le chat".into();
    }
    pub fn fire_auto_send(&mut self) {
        self.auto_send_pending = false; self.auto_send_since = None;
        std::thread::spawn(|| {
            use evdev::{uinput::VirtualDevice, AttributeSet, InputEvent, KeyCode};
            let mut keys = AttributeSet::<KeyCode>::new();
            for k in [KeyCode::KEY_LEFTCTRL, KeyCode::KEY_V, KeyCode::KEY_ENTER] { keys.insert(k); }
            let Ok(mut dev) = VirtualDevice::builder().and_then(|b| b.name("Sourcerer Retour IA").with_keys(&keys)).and_then(|b| b.build()) else { return; };
            std::thread::sleep(std::time::Duration::from_millis(500));
            let ev = |k: KeyCode, v: i32| InputEvent::new(evdev::EventType::KEY.0, k.code(), v);
            let _ = dev.emit(&[ev(KeyCode::KEY_LEFTCTRL, 1), ev(KeyCode::KEY_V, 1), ev(KeyCode::KEY_V, 0), ev(KeyCode::KEY_LEFTCTRL, 0)]);
            std::thread::sleep(std::time::Duration::from_millis(200));
            let _ = dev.emit(&[ev(KeyCode::KEY_ENTER, 1), ev(KeyCode::KEY_ENTER, 0)]);
        });
    }
    pub fn toggle_log_expand(&mut self, open_only: Option<bool>) {
        if self.cmd_logs.get(self.log_cursor).is_some() {
            self.log_scroll = self.log_cursor;
            self.log_expanded = match open_only {
                Some(true) => Some(self.log_cursor),
                Some(false) => None,
                None => if self.log_expanded == Some(self.log_cursor) { None } else { Some(self.log_cursor) },
            };
        }
    }
    pub fn autofix_selected_log(&mut self) {
        let Some(entry) = self.current_log() else { return; };
        let Some((repaired, reason)) = crate::autofix::repair_failed_cmd(&entry.error_output, &self.project_bin_name()) else {
            self.status_message = "⚠ Aucune réparation automatique disponible pour cette entrée".into();
            return;
        };
        let norm_h = clipboard::hash_str(&repaired.split_whitespace().collect::<Vec<_>>().join(" "));
        self.handled_hashes.remove(&norm_h);
        let h = clipboard::hash_str(&format!("autofix{}{}", repaired, self.tick));
        self.log_expanded = None;
        self.status_message = format!("🔧 Autofix : {reason}");
        self.execute_auto_cmd(h, format!("BIP # [Autofix] {}
{repaired}", entry.preview));
    }
    pub fn force_replay_selected_log(&mut self) { self.force_next = true; self.replay_selected_log(); }
    pub fn replay_selected_log(&mut self) {
        let Some(entry) = self.current_log() else { return; };
        let cmd = crate::autofix::extract_cmd(&entry.error_output);
        let to_run = if cmd.is_empty() { entry.preview.clone() } else { cmd };
        let norm_h = clipboard::hash_str(&to_run.split_whitespace().collect::<Vec<_>>().join(" "));
        if self.last_replayed_norm != Some(norm_h) { self.handled_hashes.remove(&norm_h); self.last_replayed_norm = Some(norm_h); }
        let h = clipboard::hash_str(&format!("{}{}", to_run, self.tick));
        let full_run = if to_run.starts_with("BIP #") || to_run.starts_with("BIP FORCE #") { to_run } else { format!("BIP # {}
{to_run}", entry.preview) }; self.log_expanded = None; self.execute_auto_cmd(h, full_run);
    }
    pub fn format_unified_diffs(&self) -> String {
        let (mut out, nl) = (String::new(), char::from(10));
        for (path, old_lines) in &self.file_diffs {
            let Ok(cur_raw) = fs::read_to_string(path) else { continue; };
            let new_lines: Vec<String> = cur_raw.lines().map(crate::ui::clean_display_line).collect();
            let ops = crate::ui::compute_diff_ops(old_lines, &new_lines);
            let show: Vec<bool> = (0..ops.len()).map(|i| ops[i.saturating_sub(3)..=(i + 3).min(ops.len() - 1)].iter().any(|op| op.0 != 0)).collect();
            if !show.iter().any(|&b| b) { continue; }
            let rel = self.rel_path(path);
            out.push_str(&format!("--- a/{rel}{nl}+++ b/{rel}{nl}"));
            let mut prev_shown = true;
            for (idx, (st, lno, line)) in ops.into_iter().enumerate() {
                if !show[idx] { prev_shown = false; continue; }
                if !prev_shown && idx > 0 { out.push_str(&format!("  ...{nl}")); }
                let mk = match st { 2 => "-", 1 => "+", _ => " " };
                out.push_str(&format!("{mk}{lno:>3} | {line}{nl}"));
                prev_shown = true;
            }
        }
        out
    }

    pub fn copy_session_diff(&mut self) {
        let diffs = self.format_unified_diffs();
        if diffs.trim().is_empty() {
            self.status_message = "ℹ Aucune modification en cours (diff vide)".into();
        } else {
            let nl = char::from(10);
            let target = clipboard::ram_dir().join("diff.txt");
            let payload = format!("Diff de session dans `{}` :{nl}```diff{nl}{diffs}```", self.project_bin_name());
            match fs::write(&target, &payload) {
                Ok(_) => { self.copy_file(&target, format!("Diff {} fichier(s) en RAM", self.file_diffs.len())); }
                Err(e) => { self.status_message = format!("✗ Erreur diff RAM : {e}"); }
            }
        }
    }
    pub fn copy_latest_log_error_only(&mut self) {
        if let Some(entry) = self.cmd_logs.first() {
            let nl = char::from(10); let sep = format!("{nl}Erreur :{nl}");
            let err_only = entry.error_output.split_once(&sep).map(|(_, e)| e.trim()).filter(|e| !e.is_empty()).unwrap_or(entry.error_output.trim()).to_string();
            self.copy(crate::clipboard::Dest::Both, &err_only, None);
        }
    }
    pub fn copy_selected_log_error(&mut self) {
        if let Some(entry) = self.cmd_logs.get(self.log_cursor) {
            let nl = char::from(10);
            let sep = format!("{nl}Erreur :{nl}");
            let err_only = entry.error_output.split_once(&sep).map(|(_, e)| e.trim()).filter(|e| !e.is_empty()).unwrap_or(entry.error_output.trim());
            let payload = format!("{}{nl}```{nl}{err_only}{nl}```", entry.preview); let msg = format!("Titre + Erreur #{:03} copiés", entry.id);
            self.copy(crate::clipboard::Dest::Both, &payload, Some(msg)); self.auto_send_return();
        }
    }
    pub fn persist_logs(&self) {
        let (mut out, nl, tab) = (String::new(), char::from(10), char::from(9));
        for l in &self.cmd_logs {
            let st = if l.duplicate { "5" } else if l.reverted { "4" } else if l.restored { "3" } else if l.ok { if l.sanitized { "2" } else { "1" } } else { "0" };
            let prev = l.preview.replace([nl, tab], " ");
            let err_esc = l.error_output.replace(char::from(92), "\\\\").replace(nl, "\n").replace(tab, "\t");
            out.push_str(&format!("{}{tab}{}{tab}{}{tab}{}{nl}", l.id, st, prev, err_esc));
        }
        let _ = fs::write(clipboard::ram_dir().join(format!("sourcerer_cmd_logs_{}.tsv", self.project_bin_name())), out);
    }
    pub(super) fn load_persisted_logs(proj: &str) -> Vec<CmdLog> {
        let Ok(raw) = fs::read_to_string(clipboard::ram_dir().join(format!("sourcerer_cmd_logs_{proj}.tsv"))) else { return Vec::new(); };
        raw.lines().filter_map(|line| {
            let mut p = line.splitn(4, char::from(9));
            let id = p.next()?.parse().ok()?; let st = p.next()?; let preview = p.next()?.to_string();
            let error_output = p.next()?.replace("\\\\", &char::from(1).to_string()).replace("\n", &char::from(10).to_string()).replace("\t", "    ").replace(char::from(1), "\\");
            Some(CmdLog { id, ok: st != "0" && st != "3" && st != "5", sanitized: st == "2", restored: st == "3", reverted: st == "4", duplicate: st == "5", preview, error_output })
        }).collect()
    }
    pub fn delete_selected_log(&mut self) { if self.log_cursor < self.cmd_logs.len() { self.cmd_logs.remove(self.log_cursor); if self.log_cursor >= self.cmd_logs.len() && self.log_cursor > 0 { self.log_cursor -= 1; } self.persist_logs(); self.status_message = "Entrée supprimée".into(); } }
    pub fn ask_delete_selected_node(&mut self) { if self.active_pane == ActivePane::Tree { if let Some(n) = self.nodes.get(self.selected_index) { self.confirm_delete = Some(n.path.clone()); } } }
    pub fn execute_delete_node(&mut self) {
        let Some(path) = self.confirm_delete.take() else { return; };
        let res = if fs::symlink_metadata(&path).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false) { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        match res { Ok(()) => { self.refresh_view(); self.status_message = "✓ Élément supprimé".into(); } Err(e) => { self.status_message = format!("Erreur suppression : {e}"); } }
    }

}
