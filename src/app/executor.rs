use super::{ActivePane, App, ClipTab, CmdLog};
use crate::clipboard;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

impl App {
    pub fn toggle_clip_viewer(&mut self) { self.close_all_modals();
        self.clip_scroll = 0; self.clip_contents = clipboard::read_both();
        self.clip_viewer = match self.clip_viewer { None | Some(ClipTab::Primary) => Some(ClipTab::Clipboard), Some(ClipTab::Clipboard) => Some(ClipTab::Primary) };
    }
    pub fn apply_pending_cmd(&mut self) {
        if let Some((hash, cmd)) = self.pending_cmd.take() {
            self.handled_hashes.insert(hash); clipboard::save_hash(hash);
            if let Some(cargo_cmd) = Self::contains_cargo_cmd(&cmd) { self.launch_custom_cargo(cargo_cmd); } else { self.execute_auto_cmd(hash, cmd); }
        }
    }
    pub fn dismiss_pending_cmd(&mut self) { if let Some((hash, _)) = self.pending_cmd.take() { self.handled_hashes.insert(hash); clipboard::save_hash(hash); self.status_message = "Commande ignorée".into(); } }
    fn collect_rs_ram(dir: &std::path::Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { Self::collect_rs_ram(&p, out); }
            else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                if let Ok(b) = fs::read(&p) { out.push((p, b)); }
            }
        }
    }
    fn snap_ram(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        Self::collect_rs_ram(&self.root_dir.join("src"), &mut out);
        out
    }
    fn check_ram(&self, snap: &[(PathBuf, Vec<u8>)]) -> Option<String> {
        let mut hit = Vec::new();
        for (p, old) in snap {
            if !old.is_empty() && fs::read(p).map(|c| c.iter().all(u8::is_ascii_whitespace) || (old.len() > 100 && c.len() * 2 < old.len())).unwrap_or(true) {
                let _ = fs::write(p, old);
                if let Some(n) = p.strip_prefix(&self.root_dir).ok().map(|x| x.as_os_str()).or_else(|| p.file_name()) { hit.push(n.to_string_lossy().into_owned()); }
            }
        }
        if hit.is_empty() { None } else { Some(hit.join(", ")) }
    }
    fn format_log_title(&self, cmd: &str) -> (String, String) {
        let tr_cmd = cmd.strip_prefix("cls;").unwrap_or(cmd).trim();
        let (raw_title, raw_clean) = if let Some(rest) = tr_cmd.strip_prefix("BIP FORCE #").or_else(|| tr_cmd.strip_prefix("BIP #")) {
            if let Some((ttl, code)) = rest.split_once(char::from(10)) { (Some(ttl.trim()), code.trim()) }
            else { (None, cmd.trim()) }
        } else { (None, tr_cmd) };
        let clean_title = raw_title.map(|s| s.trim_end_matches("# BIP").trim().to_string()).filter(|s| !s.is_empty());
        let mut files: Vec<String> = self.nodes.iter().filter(|n| !n.is_dir).filter_map(|n| {
            let rel = n.path.strip_prefix(&self.root_dir).unwrap_or(&n.path).display().to_string();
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
        (label.chars().take(240).collect(), raw_clean.to_string())
    }
    pub fn execute_auto_cmd(&mut self, hash: u64, cmd: String) -> bool {
        self.handled_hashes.insert(hash); clipboard::save_hash(hash);
        let (preview, raw_owned) = self.format_log_title(&cmd);
        let raw_clean = raw_owned.as_str();
        let id = self.cmd_logs.first().map(|l| l.id + 1).unwrap_or(1);
        let (clean, fix_notes) = match crate::autofix::fix_command(raw_clean) {
            Ok((c, notes)) => (c, notes),
            Err(e) => { self.unseen_logs.insert(id); self.cmd_logs.insert(0, CmdLog { id, ok: false, sanitized: false, restored: false, reverted: false, duplicate: false, preview: preview.clone(), error_output: e }); self.persist_logs(); { let wc = self.cargo_modal_open; self.close_all_modals(); self.cargo_modal_open = wc; self.log_viewer_open = true; } self.log_cursor = 0; self.log_scroll = 0; self.status_message = format!("#{id:03} ERREUR : {preview}"); for n in &self.nodes { if !n.is_dir && raw_clean.contains(&n.name) { self.modified_files.insert(n.path.clone(), 2); } } return false; }
        };
        
        let snap = self.snap_ram();
        match Command::new("fish").args(["-c", &clean]).current_dir(&self.root_dir).output() {
            Ok(out) => {
                let filt = |b: &[u8]| String::from_utf8_lossy(b).lines().filter(|l| !l.trim_start().starts_with("Fresh ")).collect::<Vec<_>>().join(std::str::from_utf8(&[10]).unwrap_or(""));
                let (stdout, stderr) = (filt(&out.stdout).trim().to_string(), filt(&out.stderr).trim().to_string());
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
                self.unseen_logs.insert(id); self.cmd_logs.insert(0, CmdLog { id, ok, sanitized, restored: false, reverted: false, duplicate: false, preview: preview.clone(), error_output: detail });
                if self.cmd_logs.len() > 50 { self.cmd_logs.truncate(50); }
                let bypass = std::mem::take(&mut self.force_next) || cmd.trim_start().starts_with("BIP FORCE #");
                if let Some(f) = if bypass { None } else { self.check_ram(&snap) } { for part in f.split(", ") { self.modified_files.insert(self.root_dir.join(part), 1); } if let Some(l) = self.cmd_logs.first_mut() { l.ok = false; l.restored = true; l.error_output = format!("🛡 Bouclier RAM : {f} restauré depuis la mémoire.

{}", l.error_output); } self.persist_logs(); self.refresh_view(); self.status_message = format!("🛡 Alerte : {f} vidé — restauré depuis la RAM"); { let wc = self.cargo_modal_open; self.close_all_modals(); self.cargo_modal_open = wc; self.log_viewer_open = true; } self.log_cursor = 0; self.log_scroll = 0; self.log_scroll = 0; return false; }
                let mut changed = Vec::new();
                for (path, old_b) in &snap { if fs::read(path).map(|b| &b != old_b).unwrap_or(false) { changed.push(path.clone()); self.file_diffs.entry(path.clone()).or_insert_with(|| String::from_utf8_lossy(old_b).lines().map(crate::ui::clean_display_line).collect()); } }
                if !changed.is_empty() { let st = if ok { 0 } else { 2 }; for p in changed { self.modified_files.insert(p, st); } }
                self.persist_logs(); self.refresh_view();
                if ok {
                    let bins = ["grep", "sed", "awk", "cat", "head", "tail", "rg", "find", "ls"];
                    let segs: Vec<&str> = clean.split(&[';', '&', '|']).map(str::trim).filter(|s| !s.is_empty()).collect();
                    let is_read = !segs.is_empty() && !clean.contains('>') && segs.iter().all(|seg| { let first = seg.split_whitespace().next().unwrap_or(""); bins.contains(&first) });
                    if is_read && !stdout.is_empty() { clipboard::write_primary(&stdout); self.status_message = format!("#{id:03} {preview} (→ PRIMARY)"); }
                    else { self.status_message = format!("#{id:03} {preview}"); }
                    { let wc = self.cargo_modal_open; self.close_all_modals(); self.cargo_modal_open = wc; self.log_viewer_open = true; } self.log_cursor = 0; self.log_scroll = 0; self.log_scroll = 0;
                } else { for n in &self.nodes { if !n.is_dir && clean.contains(&n.name) { self.modified_files.insert(n.path.clone(), 2); } } self.status_message = format!("#{id:03} ERREUR : {preview}"); { let wc = self.cargo_modal_open; self.close_all_modals(); self.cargo_modal_open = wc; self.log_viewer_open = true; } self.log_cursor = 0; self.log_scroll = 0; }
                ok
            }
            Err(e) => { self.unseen_logs.insert(id); self.cmd_logs.insert(0, CmdLog { id, ok: false, sanitized: false, restored: false, reverted: false, duplicate: false, preview, error_output: format!("Erreur fish : {e}") }); { let wc = self.cargo_modal_open; self.close_all_modals(); self.cargo_modal_open = wc; self.log_viewer_open = true; } self.log_cursor = 0; self.log_scroll = 0; self.status_message = format!("✗ #{id:03} Erreur fish"); false }
        }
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
    pub fn revert_selected_log(&mut self) {
        let Some(entry) = self.cmd_logs.get(self.log_cursor).cloned() else { return; };
        let script = if entry.reverted {
            crate::reverse::extract_cmd(&entry.error_output)
        } else {
            let Some(inv) = crate::reverse::build_reverse_cmd(&entry.error_output) else { self.status_message = "⚠ Commande non inversible".into(); return; };
            inv
        };
        let ok = Command::new("fish").args(["-c", &script]).current_dir(&self.root_dir).status().map(|s| s.success()).unwrap_or(false);
        if ok {
            if let Some(l) = self.cmd_logs.iter_mut().find(|x| x.id == entry.id) { l.reverted = !l.reverted; }
            self.persist_logs(); self.refresh_view();
            self.status_message = if !entry.reverted { format!("↩ #{} inversée (barrée)", entry.id) } else { format!("↪ #{} rétablie", entry.id) };
        } else { self.status_message = format!("✗ Échec inversion #{}", entry.id); }
    }
    pub fn autofix_selected_log(&mut self) {
        let Some(entry) = self.cmd_logs.get(self.log_cursor).cloned() else { return; };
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
        let Some(entry) = self.cmd_logs.get(self.log_cursor).cloned() else { return; };
        let cmd = crate::reverse::extract_cmd(&entry.error_output);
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
            let rel = path.strip_prefix(&self.root_dir).unwrap_or(path).display();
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
        let mut diffs = self.format_unified_diffs();
        if diffs.is_empty() {
            if let Ok(out) = Command::new("git").args(["diff", "HEAD"]).current_dir(&self.root_dir).output() {
                if out.status.success() { diffs = String::from_utf8_lossy(&out.stdout).into_owned(); }
            }
        }
        if diffs.trim().is_empty() {
            self.status_message = "ℹ Aucune modification en cours (diff vide)".into();
        } else {
            let nl = char::from(10);
            let target = PathBuf::from("/dev/shm/diff.txt");
            let payload = format!("Diff de session dans `{}` :{nl}```diff{nl}{diffs}```", self.project_bin_name());
            match fs::write(&target, &payload) {
                Ok(_) => { clipboard::write_file_uri(&target); self.status_message = format!("✓ Diff ({} fichier(s)) en RAM (/dev/shm/diff.txt) prêt à coller (Ctrl+V)", self.file_diffs.len()); }
                Err(e) => { self.status_message = format!("✗ Erreur diff RAM : {e}"); }
            }
        }
    }
    pub fn copy_selected_log_error(&mut self) {
        if let Some(entry) = self.cmd_logs.get(self.log_cursor) {
            let nl = char::from(10);
            let sep = format!("{nl}Erreur :{nl}");
            let err_only = entry.error_output.split_once(&sep).map(|(_, e)| e.trim()).filter(|e| !e.is_empty()).unwrap_or(entry.error_output.trim());
            let diffs = self.format_unified_diffs();
            let diff_blk = if diffs.is_empty() { String::new() } else { format!("{nl}{nl}Diff contextuel :{nl}```diff{nl}{diffs}```") };
            clipboard::write_both(&format!("Erreur #{:03} ({}) :{nl}```{nl}{err_only}{nl}```{diff_blk}", entry.id, entry.preview));
            self.status_message = format!("✓ Erreur #{:03}{} copiée", entry.id, if diffs.is_empty() { "" } else { " + diff" });
        }
    }
    pub fn persist_logs(&self) {
        let (mut out, nl, tab) = (String::new(), char::from(10), char::from(9));
        for l in &self.cmd_logs {
            let st = if l.duplicate { "5" } else if l.reverted { "4" } else if l.restored { "3" } else if l.ok { if l.sanitized { "2" } else { "1" } } else { "0" };
            let prev = l.preview.replace([nl, tab], " ");
            let err_esc = l.error_output.replace(char::from(92), "\\").replace(nl, "\n").replace(tab, "\t");
            out.push_str(&format!("{}{tab}{}{tab}{}{tab}{}{nl}", l.id, st, prev, err_esc));
        }
        let _ = fs::write(clipboard::cache_dir().join(format!("cmd_logs_{}.tsv", self.project_bin_name())), out);
    }
    pub(super) fn load_persisted_logs(proj: &str) -> Vec<CmdLog> {
        let Ok(raw) = fs::read_to_string(clipboard::cache_dir().join(format!("cmd_logs_{proj}.tsv"))) else { return Vec::new(); };
        raw.lines().filter_map(|line| {
            let mut p = line.splitn(4, char::from(9));
            let id = p.next()?.parse().ok()?; let st = p.next()?; let preview = p.next()?.to_string();
            let error_output = p.next()?.replace("\t", "    ").replace("\n", std::str::from_utf8(&[10]).unwrap_or("")).replace("\\\\", "\\");
            Some(CmdLog { id, ok: st != "0" && st != "3" && st != "5", sanitized: st == "2", restored: st == "3", reverted: st == "4", duplicate: st == "5", preview, error_output })
        }).collect()
    }
    pub fn delete_selected_log(&mut self) { if self.log_cursor < self.cmd_logs.len() { self.cmd_logs.remove(self.log_cursor); if self.log_cursor >= self.cmd_logs.len() && self.log_cursor > 0 { self.log_cursor -= 1; } self.persist_logs(); self.status_message = "Entrée supprimée".into(); } }
    pub fn ask_delete_selected_node(&mut self) { if self.active_pane == ActivePane::Tree { if let Some(n) = self.nodes.get(self.selected_index) { self.confirm_delete = Some(n.path.clone()); } } }
    pub fn execute_delete_node(&mut self) {
        let Some(path) = self.confirm_delete.take() else { return; };
        let res = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        match res { Ok(()) => { self.refresh_view(); self.status_message = "✓ Élément supprimé".into(); } Err(e) => { self.status_message = format!("Erreur suppression : {e}"); } }
    }

}
