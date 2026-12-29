#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitTab { Init, Status, Commit, Push, Pull, Log, Guide }

impl GitTab {
    pub const ALL: [GitTab; 7] = [GitTab::Init, GitTab::Status, GitTab::Commit, GitTab::Push, GitTab::Pull, GitTab::Log, GitTab::Guide];
    pub fn label(self) -> &'static str {
        match self {
            GitTab::Init => "Initialiser (init)",
            GitTab::Status => "Statut (status)",
            GitTab::Commit => "Commit (sauvegarder)",
            GitTab::Push => "Push (envoyer)",
            GitTab::Pull => "Pull (récupérer)",
            GitTab::Log => "Historique (log)",
            GitTab::Guide => "Guide / Aide",
        }
    }
    pub fn enabled(self, is_repo: bool) -> bool {
        match self { GitTab::Guide => true, GitTab::Init => !is_repo, _ => is_repo }
    }
    pub fn step(self, is_repo: bool, delta: isize) -> GitTab {
        let valid: Vec<GitTab> = Self::ALL.into_iter().filter(|t| t.enabled(is_repo)).collect();
        let pos = valid.iter().position(|&t| t == self).unwrap_or(0) as isize;
        valid[(pos + delta).rem_euclid(valid.len() as isize) as usize]
    }
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

pub fn is_repo(root: &Path) -> bool { root.join(".git").exists() }

pub fn has_remote(root: &Path) -> bool {
    Command::new("git").args(["remote", "get-url", "origin"]).current_dir(root)
        .output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn spawn_git(root: PathBuf, label: String, args: Vec<Vec<String>>) -> Receiver<(bool, String, String)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut combined = String::new();
        let mut all_ok = true;
        for cmd_args in args {
            match Command::new("git").args(&cmd_args).current_dir(&root).output() {
                Ok(out) => {
                    let s_out = String::from_utf8_lossy(&out.stdout);
                    let s_err = String::from_utf8_lossy(&out.stderr);
                    if !s_out.trim().is_empty() { combined.push_str(s_out.trim()); combined.push(char::from(10)); }
                    if !s_err.trim().is_empty() { combined.push_str(s_err.trim()); combined.push(char::from(10)); }
                    if !out.status.success() { all_ok = false; break; }
                }
                Err(e) => { combined = format!("Erreur git : {e}"); all_ok = false; break; }
            }
        }
        if all_ok && combined.trim().is_empty() { combined = "✓ Opération réussie.".into(); }
        let _ = tx.send((all_ok, label, combined));
    });
    rx
}
pub fn init_repo(root: &Path) -> Result<String, String> {
    let gi = root.join(".gitignore");
    if !gi.exists() { let _ = fs::write(&gi, format!("/target{}", char::from(10))); }
    let out = Command::new("git").args(["init", "-b", "main"]).current_dir(root).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok("✓ Dépôt Git initialisé (branche main)".into()) }
    else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

pub fn set_remote(root: &Path, url: &str) -> Result<String, String> {
    let clean = url.trim();
    if clean.is_empty() { return Err("URL vide".into()); }
    let sub = if has_remote(root) { ["remote", "set-url", "origin", clean] } else { ["remote", "add", "origin", clean] };
    let out = Command::new("git").args(sub).current_dir(root).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok("✓ Dépôt distant origin configuré".into()) }
    else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}
pub fn remote_url(root: &Path) -> String {
    Command::new("git").args(["remote", "get-url", "origin"]).current_dir(root)
        .output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty()).unwrap_or_else(|| "(aucun dépôt distant)".into())
}

pub type StatusRow = (u8, String, String, String, String, bool);

pub fn parse_status_rows(raw: &str) -> (String, Vec<StatusRow>) {
    let mut branch = String::from("inconnue");
    let mut rows = Vec::new();
    for line in raw.lines() {
        if let Some(b) = line.strip_prefix("## ") { branch = b.split("...").next().unwrap_or(b).trim().into(); continue; }
        if line.len() < 4 { continue; }
        let (code, path) = (&line[..2], line[3..].trim().trim_matches(char::from(34)));
        let ignored = code == "!!";
        let (ord, st) = match code.trim() {
            "??" => (0, "● Nouveau"),
            "A" => (1, "+ Ajouté"),
            "M" | "MM" | "AM" => (2, "✎ Modifié"),
            "R" => (3, "⇄ Renommé"),
            "D" => (4, "✖ Supprimé"),
            "!!" => (6, "⊘ Ignoré"),
            _ => (7, "• Autre"),
        };
        let (dir_p, fname) = path.rsplit_once('/').map(|(d, f)| (format!("{d}/"), f)).unwrap_or((String::new(), path));
        let (stem, ext) = fname.rsplit_once('.').filter(|(s, e)| !s.is_empty() && !e.is_empty()).unwrap_or((fname, "-"));
        rows.push((ord, format!("{dir_p}{stem}"), ext.to_string(), st.to_string(), path.to_string(), ignored));
    }
    sort_status_rows(&mut rows, 3, false, &std::collections::HashSet::new());
    (branch, rows)
}

pub fn sort_status_rows(rows: &mut [StatusRow], col: usize, desc: bool, staged: &std::collections::HashSet<String>) {
    rows.sort_by(|a, b| {
        let c = match col {
            0 => (!a.5 && staged.contains(&a.4)).cmp(&(!b.5 && staged.contains(&b.4))).reverse().then_with(|| a.5.cmp(&b.5)),
            1 => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
            2 => a.2.to_lowercase().cmp(&b.2.to_lowercase()).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())),
            _ => a.0.cmp(&b.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())),
        };
        if desc { c.reverse() } else { c }
    });
}

pub fn quick_status(root: &Path) -> Option<(String, Vec<StatusRow>, usize, bool)> {
    let out = Command::new("git").args(["status", "-sb", "-uall", "--ignored=matching"]).current_dir(root).output().ok()?;
    if !out.status.success() { return None; }
    let (br, mut rows) = parse_status_rows(&String::from_utf8_lossy(&out.stdout));
    let seen: std::collections::HashSet<String> = rows.iter().map(|r| r.4.clone()).collect();
    if let Ok(ls) = Command::new("git").args(["ls-files"]).current_dir(root).output() {
        if ls.status.success() {
            for f in String::from_utf8_lossy(&ls.stdout).lines().map(str::trim).filter(|s| !s.is_empty()) {
                if !seen.contains(f) {
                    let (dir_p, fname) = f.rsplit_once('/').map(|(d, fnm)| (format!("{d}/"), fnm)).unwrap_or((String::new(), f));
                    let (stem, ext) = fname.rsplit_once('.').filter(|(s, e)| !s.is_empty() && !e.is_empty()).unwrap_or((fname, "-"));
                    rows.push((5, format!("{dir_p}{stem}"), ext.to_string(), "✓ Suivi".to_string(), f.to_string(), false));
                }
            }
        }
    }
    sort_status_rows(&mut rows, 3, false, &std::collections::HashSet::new());
    Some((br, rows, 3, false))
}

pub fn recent_commits(root: &Path) -> Vec<(bool, String, String, String)> {
    let synced: std::collections::HashSet<String> = Command::new("git").args(["log", "origin/main", "--format=%h", "-n", "40"]).current_dir(root).output().ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|s| s.trim().to_string()).collect())
        .unwrap_or_default();
    let Ok(out) = Command::new("git").args(["log", "-n", "25", "--format=%h%x09%cr%x09%s"]).current_dir(root).output() else { return Vec::new(); };
    if !out.status.success() { return Vec::new(); }
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| {
        let mut p = l.splitn(3, char::from(9));
        let h = p.next()?.trim().to_string();
        let dt = p.next()?.trim().to_string();
        let msg = p.next()?.trim().to_string();
        Some((synced.contains(&h), h, dt, msg))
    }).collect()
}

pub fn preview_push(root: &Path) -> (String, Vec<String>) {
    let br = Command::new("git").args(["branch", "--show-current"]).current_dir(root).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "main".into());
    let out = Command::new("git").args(["log", "@{u}..HEAD", "--oneline"]).current_dir(root).output().ok().filter(|o| o.status.success()).or_else(|| Command::new("git").args(["log", "-n", "10", "--oneline"]).current_dir(root).output().ok());
    let commits = out.map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    (br, commits)
}

