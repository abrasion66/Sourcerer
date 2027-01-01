//! Appels git et analyse de la sortie status.
//! Piege : set_remote peut echouer, toujours verifier le retour
//! avant d'afficher un succes a l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitTab { Init, Status, Commit, Push, Pull, Log, Workflows, Guide }

impl GitTab {
    pub const ALL: [GitTab; 8] = [GitTab::Init, GitTab::Status, GitTab::Commit, GitTab::Push, GitTab::Pull, GitTab::Log, GitTab::Workflows, GitTab::Guide];
    pub fn label(self) -> &'static str {
        match self {
            GitTab::Init => "Initialiser (init)",
            GitTab::Status => "Statut (status)",
            GitTab::Commit => "Commit (sauvegarder)",
            GitTab::Push => "Push (envoyer)",
            GitTab::Pull => "Pull (récupérer)",
            GitTab::Log => "Historique (log)",
            GitTab::Workflows => "Workflows (CI)",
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

pub fn git_out(root: &Path, args: &[&str]) -> Option<String> { let o = Command::new("git").args(args).current_dir(root).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()) }
pub fn git_run(root: &Path, args: &[&str]) -> Result<String, String> { let o = Command::new("git").args(args).current_dir(root).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) } }

pub fn has_remote(root: &Path) -> bool { git_out(root, &["remote", "get-url", "origin"]).is_some() }

pub fn spawn_git(root: PathBuf, label: String, args: Vec<Vec<String>>) -> Receiver<(bool, String, String)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut combined = String::new();
        let mut all_ok = true;
        for cmd_args in args {
            if cmd_args.first().map(|s| s.as_str()) == Some("commit") && Command::new("git").args(["diff", "--cached", "--quiet"]).current_dir(&root).status().map(|s| s.success()).unwrap_or(false) { combined.push_str("Rien à commiter, arbre propre."); combined.push(char::from(10)); continue; }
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
    let cur = fs::read_to_string(&gi).unwrap_or_default(); if !cur.lines().any(|l| ["/target", "target", "/target/"].contains(&l.trim())) { let _ = fs::write(&gi, format!("{}{}/target{}", cur, if cur.is_empty() || cur.ends_with(char::from(10)) { String::new() } else { char::from(10).to_string() }, char::from(10))); }
    git_run(root, &["init", "-b", "main"]).map(|_| "✓ Dépôt Git initialisé (branche main)".into())
}

pub fn set_remote(root: &Path, url: &str) -> Result<String, String> {
    let clean = url.trim();
    if clean.is_empty() { return Err("URL vide".into()); }
    let sub = if has_remote(root) { ["remote", "set-url", "origin", clean] } else { ["remote", "add", "origin", clean] };
    git_run(root, &sub).map(|_| "✓ Dépôt distant origin configuré".into())
}
pub fn remote_url(root: &Path) -> String { git_out(root, &["remote", "get-url", "origin"]).filter(|s| !s.is_empty()).unwrap_or_else(|| "(aucun dépôt distant)".into()) }

pub type StatusRow = (u8, String, String, String, String, bool);

fn split_label(path: &str) -> (String, String) { let (dir_p, fname) = path.rsplit_once(char::from(47)).map(|(d, f)| (format!("{d}/"), f)).unwrap_or((String::new(), path)); let (stem,
    ext) = fname.rsplit_once(char::from(46)).filter(|(s, e)| !s.is_empty() && !e.is_empty()).unwrap_or((fname, "-")); (format!("{dir_p}{stem}"), ext.to_string()) }

pub fn parse_status_rows(raw: &str) -> (String, Vec<StatusRow>) {
    let mut branch = String::from("inconnue");
    let mut rows = Vec::new();
    for line in raw.lines() {
        if let Some(b) = line.strip_prefix("## ") { branch = b.split("...").next().unwrap_or(b).trim().trim_start_matches("No commits yet on ").into(); continue; }
        if line.len() < 4 { continue; }
        let (code, path) = (&line[..2], line[3..].trim().trim_matches(char::from(34)));
        let path = path.rsplit(" -> ").next().unwrap_or(path);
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
        let (label, ext) = split_label(path);
        rows.push((ord, label, ext, st.to_string(), path.to_string(), ignored));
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
    let raw = git_out(root, &["status", "-sb", "-uall", "--ignored=matching"])?;
    let (br, mut rows) = parse_status_rows(&raw);
    let seen: std::collections::HashSet<String> = rows.iter().map(|r| r.4.clone()).collect();
    if let Some(ls) = git_out(root, &["ls-files"]) {
        {
            for f in ls.lines().map(str::trim).filter(|s| !s.is_empty()) {
                if !seen.contains(f) {
                    let (label, ext) = split_label(f);
                    rows.push((5, label, ext, "✓ Suivi".to_string(), f.to_string(), false));
                }
            }
        }
    }
    sort_status_rows(&mut rows, 3, false, &std::collections::HashSet::new());
    Some((br, rows, 3, false))
}

pub fn recent_commits(root: &Path) -> Vec<(bool, String, String, String)> {
    let synced: std::collections::HashSet<String> = git_out(root, &["log", "@{u}", "--format=%h", "-n", "40"]).map(|o| o.lines().map(|s| s.trim().to_string()).collect()).unwrap_or_default();
    let Some(raw) = git_out(root, &["log", "-n", "25", "--format=%h%x09%cr%x09%s"]) else { return Vec::new(); };
    raw.lines().filter_map(|l| { let mut p = l.splitn(3, char::from(9)); let h = p.next()?.trim().to_string(); let dt = p.next()?.trim().to_string(); let msg = p.next()?.trim().to_string(); Some((synced.contains(&h), h, dt, msg)) }).collect()
}

pub fn preview_push(root: &Path) -> (String, Vec<String>) {
    let br = git_out(root, &["branch", "--show-current"]).filter(|s| !s.is_empty()).unwrap_or_else(|| "HEAD".into());
    let raw = git_out(root, &["log", "@{u}..HEAD", "--oneline"]).or_else(|| git_out(root, &["log", "-n", "10", "--oneline"])).unwrap_or_default();
    (br, raw.lines().map(|l| l.trim().to_string()).filter(|s| !s.is_empty()).collect())
}

#[cfg(test)]
mod tests {
    use super::parse_status_rows;
    #[test]
    fn parse_status_branche_codes_ignores() {
        let raw = "## main...origin/main\n M src/main.rs\n?? nouveau.txt\n!! target/\nA  ajoute.rs";
        let (br, rows) = parse_status_rows(raw);
        assert_eq!(br, "main");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].4, "nouveau.txt");
        assert!(rows.iter().find(|r| r.4 == "target/").map(|r| r.5).unwrap_or(false));
        assert!(rows.iter().all(|r| r.4 != "main...origin/main"));
    }
}
