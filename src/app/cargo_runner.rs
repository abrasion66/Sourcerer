use super::{App, CargoMsg};
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

impl App {
    pub fn open_cargo_modal(&mut self) { self.close_all_modals(); self.modal = Some(crate::app::Modal::Cargo); self.cargo_cursor = 0; self.cargo_output = None; self.cargo_scroll = 0; }
    pub fn contains_cargo_cmd(cmd: &str) -> Option<String> {
        let mut outside = String::with_capacity(cmd.len());
        let mut in_sq = false;
        for ch in cmd.chars() {
            if ch == '\x27' { in_sq = !in_sq; continue; }
            if !in_sq { outside.push(ch); }
        }
        outside.split(&[';', '&', '|', char::from(10)]).map(str::trim).find(|tr| *tr == "cargo" || tr.starts_with("cargo ")).map(|tr| tr[..tr.find(" #").unwrap_or(tr.len())].trim().into())
    }
    pub fn project_bin_name(&self) -> String {
        if let Ok(toml) = fs::read_to_string(self.root_dir.join("Cargo.toml")) {
            let mut in_pkg = false;
            for line in toml.lines() {
                let tr = line.trim();
                if tr.starts_with('[') { in_pkg = tr == "[package]"; continue; }
                if in_pkg && tr.starts_with("name") { if let Some(v) = tr.split_once('=').map(|(_, v)| v.trim().trim_matches('"').trim_matches('\x27')) { if !v.is_empty() { return v.into(); } } }
            }
        }
        self.root_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into())
    }
    pub fn kill_project_process_silent(&self) { let _ = Command::new("pkill").args(["-9", "-x", &self.project_bin_name()]).status(); }
    pub fn spawn_fish_bg(cmd: &str, dir: &std::path::Path) -> std::io::Result<std::process::Child> { Command::new("fish").args(["-c", cmd]).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() }
    pub fn execute_built_binary(&mut self, pkill_first: bool) {
        let bin = self.project_bin_name();
        if bin == "sourcerer" { self.self_exec_now = true; return; }
        if pkill_first { self.kill_project_process_silent(); }
        self.confirm_cancel_cargo = false;
        self.modal = None;
        self.cargo_output = None;
        self.cargo_running = None;
        self.cargo_rx = None;
        let exe = self.root_dir.join("target/debug").join(&bin);
        let run_cmd = if exe.is_file() { exe.display().to_string() } else { "cargo run".into() };
        match Self::spawn_fish_bg(&run_cmd, &self.root_dir) {
            Ok(_) => self.status_message = format!("▶ Exécution lancée : {bin}"),
            Err(e) => self.status_message = format!("✗ Erreur lancement {bin} : {e}"),
        }
    }
    pub fn launch_custom_cargo(&mut self, mut full_cmd: String) {
        let mut self_after = false;
        if full_cmd.starts_with("cargo run") && self.project_bin_name() == "sourcerer" { self_after = true; full_cmd = full_cmd.replacen("cargo run", "cargo build", 1); }
        if full_cmd.starts_with("cargo run") && self.project_bin_name() != "sourcerer" { self.execute_built_binary(false); return; }
        self.spawn_cargo_process(full_cmd, self_after);
    }
    pub fn run_selected_cargo(&mut self) { let v = match self.cargo_verbose[self.cargo_cursor.min(3)] { 1 => " -v", 2 => " -vv", _ => "" }; self.spawn_cargo_process(format!("{}{v} --color never", Self::cargo_commands()[self.cargo_cursor]), false); }

    pub fn cancel_cargo(&mut self) {
        if let Some(flag) = self.cargo_abort.take() { flag.store(true, Ordering::Relaxed); }
        let was_running = self.cargo_running.take().is_some();
        self.confirm_cancel_cargo = false;
        self.modal = None;
        self.cargo_output = None;
        self.cargo_rx = None;
        if was_running { self.status_message = "⏹ Commande Cargo interrompue".into(); }
    }

    fn spawn_cargo_process(&mut self, cmd: String, self_after: bool) {
        if self.cargo_running.is_some() { return; }
        self.self_exec_after_build = self_after;
        let dir = self.root_dir.clone();
        let (tx, rx) = mpsc::channel(); let abort = Arc::new(AtomicBool::new(false)); self.cargo_abort = Some(abort.clone());
        self.close_all_modals();
        self.modal = Some(crate::app::Modal::Cargo); self.cargo_running = Some(cmd.clone()); self.cargo_started = Some(std::time::Instant::now()); self.cargo_units = 0; self.cargo_link_started = None; let proj_bin = self.project_bin_name(); self.cargo_est_cache = crate::estimation::snapshot_for_build(&self.root_dir, &proj_bin); self.cargo_output = Some((cmd.clone(), true, String::new())); self.cargo_rx = Some(rx); self.cargo_scroll = 0;
        self.status_message = format!("En cours : {cmd}...");
        std::thread::spawn(move || {
            let Ok(mut child) = Command::new("fish").args(["-c", &cmd]).current_dir(&dir).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else {
                let _ = tx.send(CargoMsg::Line("Erreur lancement fish".into())); let _ = tx.send(CargoMsg::Done(false)); return;
            };
            let (tx1, tx2, p1, p2) = (tx.clone(), tx.clone(), format!("Compiling {proj_bin} "), format!("Compiling {proj_bin} "));
            let h1 = child.stdout.take().map(|o| std::thread::spawn(move || { for l in BufReader::new(o).lines().map_while(Result::ok) { let tr = l.trim_start(); if tr.starts_with("Fresh ") || tr.starts_with("Compiling ") || tr.starts_with("Checking ") { if tr.starts_with(&p1) { let _ = tx1.send(CargoMsg::FinalPhase); } let _ = tx1.send(CargoMsg::Unit); } let _ = tx1.send(CargoMsg::Line(l)); } }));
            let h2 = child.stderr.take().map(|e| std::thread::spawn(move || { for l in BufReader::new(e).lines().map_while(Result::ok) { let tr = l.trim_start(); if tr.starts_with("Fresh ") || tr.starts_with("Compiling ") || tr.starts_with("Checking ") { if tr.starts_with(&p2) { let _ = tx2.send(CargoMsg::FinalPhase); } let _ = tx2.send(CargoMsg::Unit); } let _ = tx2.send(CargoMsg::Line(l)); } }));
            let ok = loop {
                if abort.load(Ordering::Relaxed) { let _ = child.kill(); let _ = child.wait(); break false; }
                match child.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)), Err(_) => break false }
            };
            if let Some(h) = h1 { let _ = h.join(); }
            if let Some(h) = h2 { let _ = h.join(); }
            let _ = tx.send(CargoMsg::Done(ok));
        });
    }

    pub fn try_autofix_cargo(&mut self) {
        if let Some((ref orig, _, ref out)) = self.cargo_output.clone() {
            if let Some((fix_cmd, reason)) = crate::autofix::repair_cargo_error(out, orig) {
                self.status_message = format!("🔧 Autofix Cargo : {reason}");
                self.launch_custom_cargo(fix_cmd);
            } else {
                self.status_message = "⚠ Aucun autofix Cargo disponible".into();
            }
        }
    }
    pub fn copy_cargo_output(&mut self) {
        if let Some((ref cmd, _, ref out)) = self.cargo_output {
            let nl = char::from(10);
            self.copy(crate::clipboard::Dest::Both, &format!("Retour de `{cmd}` dans Sourcerer :{nl}{nl}```{nl}{out}{nl}```"), Some(format!("Sortie de {cmd} copiée"))); self.splash_info.rainbow("copié, Ctrl+V dans le chat");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::App;

    #[test]
    fn test_contains_cargo_cmd() {
        assert_eq!(App::contains_cargo_cmd("BIP # Build
cargo check --tests # BIP"), Some("cargo check --tests".into()));
        assert_eq!(App::contains_cargo_cmd(r#"python3 -c 'print("cargo build")'"#), None);
    }
}
