//! Lancement des commandes cargo et affichage du resultat.
//! Pieges : ne jamais annoncer un succes sans verifier le code
//! de retour. cargo run sur Sourcerer devient build puis relance.
use super::{App, CargoMsg};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

fn read_cargo_lines<R: std::io::Read + Send + 'static>(src: R, tx: mpsc::Sender<CargoMsg>, proj: String) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(src); let mut buf = Vec::new(); loop { buf.clear(); match reader.read_until(10, &mut buf) { Ok(0) | Err(_) => break, Ok(_) => {} } let l = String::from_utf8_lossy(&buf).trim_end_matches([char::from(13), char::from(10)]).to_string(); let tr = l.trim_start();
            if tr.starts_with("Fresh ") || tr.starts_with("Compiling ") || tr.starts_with("Checking ") { if tr.starts_with(&proj) { let _ = tx.send(CargoMsg::FinalPhase); } let _ = tx.send(CargoMsg::Unit); } let _ = tx.send(CargoMsg::Line(l));
        }
    })
}

fn filter_errors(out: &str) -> Option<String> {
    let mut keep: Vec<String> = Vec::new();
    let mut has_err = false;
    let mut lines = out.lines().peekable();
    while let Some(l) = lines.next() {
        let tr = l.trim_start();
        if tr.starts_with("Compiling ") || tr.starts_with("Checking ") { keep.push(l.to_string()); }
        else if tr.starts_with("error:") || tr.starts_with("error[") || tr.starts_with("warning:") || tr.starts_with("warning[") {
            has_err = true;
            keep.push(l.to_string());
            if let Some(n) = lines.peek() { if n.trim_start().starts_with("-->") { keep.push(lines.next().unwrap().to_string()); } }
        }
    }
    has_err.then(|| keep.join(&char::from(10).to_string()))
}
impl App {
    pub fn open_cargo_modal(&mut self) { self.close_all_modals(); self.modal = Some(crate::app::Modal::Cargo); self.cargo_cursor = 0; self.cargo_output = None; self.cargo_scroll = 0; }
    pub fn contains_cargo_cmd(cmd: &str) -> Option<String> {
        let mut outside = String::with_capacity(cmd.len());
        let mut in_sq = false;
        for ch in cmd.chars() {
            if ch == '\x27' { in_sq = !in_sq; continue; }
            if !in_sq { outside.push(ch); }
        }
        if outside.contains(';') { return None; }
        outside.split(char::from(10)).map(str::trim).find_map(|tr| { let mut s = tr; loop { match s.split_once(char::from(32)) { Some((w, rest)) if w.contains(char::from(61)) && !w.starts_with(char::from(61)) && !w.contains(char::from(47)) => s = rest.trim_start(), _ => break } } if s == "cargo" || s.starts_with("cargo ") { Some(s) } else { None } }).and_then(|tr| { let seg = tr.split('|').next().unwrap_or(tr); let seg = &seg[..seg.find(" #").unwrap_or(seg.len())]; let cleaned = seg.split_whitespace().filter(|w| !w.contains('>') && !w.contains('<')).collect::<Vec<_>>().join(" "); if cleaned.split("&&").all(|part| part.split_whitespace().find(|w| !w.contains(char::from(61))) == Some("cargo")) { Some(cleaned) } else { None } })
    }
    pub fn declared_bin_name(&self) -> Option<String> { let toml = std::fs::read_to_string(self.root_dir.join("Cargo.toml")).ok()?; let mut in_bin = false; for line in toml.lines() { let tr = line.trim(); if tr.starts_with(char::from(91)) { in_bin = tr == "[[bin]]"; continue; }
        if in_bin { if let Some(v) = tr.strip_prefix("name").and_then(|r| r.trim().strip_prefix(char::from(61))) { let c = v.trim().trim_matches(char::from(34)); if !c.is_empty() { return Some(c.into()); } } } } None }
    pub fn project_bin_name(&self) -> String { self.declared_bin_name().or_else(|| self.package_field("name")).or_else(|| self.root_name()).unwrap_or_else(|| "app".into()) }
    pub fn kill_project_process_silent(&self) { let _ = Command::new("pkill").args(["-9", "-x", &self.project_bin_name()]).status(); }
    pub fn spawn_bash_bg(cmd: &str, dir: &std::path::Path) -> std::io::Result<std::process::Child> { Command::new("bash").args(["-c", cmd]).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() }
    pub fn execute_built_binary(&mut self, pkill_first: bool) {
        let bin = self.project_bin_name();
        if bin == "sourcerer" { self.self_exec_now = true; return; }
        if pkill_first { self.kill_project_process_silent(); }
        self.confirm_cancel_cargo = false;
        self.modal = None;
        self.cargo_output = None;
        self.cargo_running = None;
        self.cargo_rx = None;
        let exe = crate::clipboard::target_dir(&bin).join("debug").join(&bin);
        let spawned = if exe.is_file() { Command::new(&exe).current_dir(&self.root_dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() } else { Self::spawn_bash_bg("cargo run", &self.root_dir) };
        match spawned {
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
        let cleanup = self.cargo_cleanup.take(); let (tx, rx) = mpsc::channel(); let abort = Arc::new(AtomicBool::new(false)); self.cargo_abort = Some(abort.clone());
        self.close_all_modals();
        self.modal = Some(crate::app::Modal::Cargo);
        self.cargo_running = Some(cmd.clone());
        self.cargo_started = Some(std::time::Instant::now());
        self.cargo_units = 0;
        self.cargo_link_started = None;
        let proj_bin = self.project_bin_name(); let tgt = crate::clipboard::target_dir(&proj_bin);
        self.cargo_est_cache = crate::estimation::snapshot_for_build(&self.root_dir, &proj_bin);
        self.cargo_output = Some((cmd.clone(), true, String::new()));
        self.cargo_rx = Some(rx);
        self.cargo_scroll = 0;
        self.status_message = format!("En cours : {cmd}...");
        std::thread::spawn(move || {
            use std::os::unix::process::CommandExt; let mut command = Command::new("bash"); command.args(["-c", &cmd]).current_dir(&dir).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0).env("CARGO_TARGET_DIR", &tgt); let Ok(mut child) = command.spawn() else {
                let _ = tx.send(CargoMsg::Line("Erreur lancement bash".into())); let _ = tx.send(CargoMsg::Done(false)); return;
            };
            let proj = format!("Compiling {proj_bin} ");
            let h1 = child.stdout.take().map(|o| read_cargo_lines(o, tx.clone(), proj.clone()));
            let h2 = child.stderr.take().map(|e| read_cargo_lines(e, tx.clone(), proj));
            let ok = loop {
                if abort.load(Ordering::Relaxed) { let _ = Command::new("kill").args(["-9", &format!("-{}", child.id())]).status(); let _ = child.kill(); let _ = child.wait(); if let Some(dir) = &cleanup { let _ = std::fs::remove_dir_all(dir); } break false; }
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
            let filtered = filter_errors(out);
            let body = filtered.as_deref().unwrap_or(out);
            self.copy(crate::clipboard::Dest::Both, &format!("Retour de `{cmd}` dans Sourcerer :{nl}{nl}```{nl}{body}{nl}```"), Some(format!("Sortie de {cmd} copiée"))); self.splash_info.rainbow("copié, Ctrl+V dans le chat"); self.auto_send_return();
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
        assert_eq!(App::contains_cargo_cmd("cargo clippy --tests"), Some("cargo clippy --tests".into()));
        assert_eq!(App::contains_cargo_cmd("cargo clippy --all-targets 2>&1 | tail -40"), Some("cargo clippy --all-targets".into()));
        assert_eq!(App::contains_cargo_cmd("cargo build && ./run"), None);
        assert_eq!(App::contains_cargo_cmd("cargo clippy && cargo test"), Some("cargo clippy && cargo test".into()));
        assert_eq!(App::contains_cargo_cmd(r#"python3 -c 'print("cargo build")'"#), None);
    }
}
