//! Surveillance des deux presse-papiers, reconnaissance des blocs BIP.
//! Piege : toute nouvelle balise doit etre ajoutee dans la liste des
//! prefixes reconnus ici, plus main.rs et executor.rs, sinon le bloc
//! est ignore en silence. Deduplication par hash du bloc entier :
//! recopier le meme bloc ne relance rien, voir la balise de relance.
use arboard::{Clipboard, GetExtLinux, LinuxClipboardKind};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::{fs, thread, time::Duration};

#[derive(Debug, Clone)]
pub enum ClipEvent { ValidCommand { hash: u64, cmd: String, primary: bool }, CommitTag { hash: u64, msg: String }, Incomplete }

fn xdg_dir(env_key: &str, fallback_sub: &str) -> PathBuf {
    std::env::var_os(env_key).map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback_sub))).unwrap_or_else(std::env::temp_dir)
}

fn state_file() -> PathBuf { xdg_dir("XDG_CACHE_HOME", ".cache").join("sourcerer_last_hash") }
fn write_if_changed(path: &std::path::Path, content: &str) {
    if std::fs::read_to_string(path).map(|old| old == content).unwrap_or(false) {
    return;
    } let tmp = path.with_file_name(format!("{}.tmp{}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), std::process::id()));
    if fs::write(&tmp, content).is_ok() {
    let _ = fs::rename(&tmp, path);
    } }
pub fn ram_dir() -> PathBuf { let d = PathBuf::from("/dev/shm"); if d.is_dir() { d } else { std::env::temp_dir() } }
pub fn target_dir(proj: &str) -> PathBuf { ram_dir().join(format!("sourcerer_target_{proj}")) }
pub fn cache_dir() -> PathBuf { let d = xdg_dir("XDG_CACHE_HOME", ".cache").join("sourcerer"); let _ = fs::create_dir_all(&d); d }
pub fn last_project_path() -> PathBuf { cache_dir().join("last_project") }
pub fn save_last_project(p: &std::path::Path) { write_if_changed(&last_project_path(), &p.display().to_string()); }
pub fn load_last_project() -> Option<PathBuf> { fs::read_to_string(last_project_path()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(PathBuf::from) }
pub fn config_path() -> PathBuf { let d = xdg_dir("XDG_CONFIG_HOME", ".config").join("sourcerer"); let _ = fs::create_dir_all(&d); d.join("config.toml") }

pub fn load_saved_hash() -> u64 { fs::read_to_string(state_file()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0) }
pub fn save_hash(hash: u64) { if let Some(p) = state_file().parent() { let _ = fs::create_dir_all(p); } write_if_changed(&state_file(), &hash.to_string()); }
static LAST_SELF_HASH: AtomicU64 = AtomicU64::new(0);
pub fn hash_str(s: &str) -> u64 { let mut h = DefaultHasher::new(); s.hash(&mut h); h.finish() }

fn get_clipboard_text(primary: bool) -> Option<String> {
    let args: &[&str] = if primary { &["--no-newline", "--primary"] } else { &["--no-newline"] };
    if let Ok(out) = Command::new("wl-paste").args(args).output() { if out.status.success() { return Some(String::from_utf8_lossy(&out.stdout).into_owned()); } }
    let mut cb = Clipboard::new().ok()?;
    if primary { cb.get().clipboard(LinuxClipboardKind::Primary).text().ok() } else { cb.get_text().ok() }
}

pub fn read_first_nonempty() -> Option<String> { get_clipboard_text(false).filter(|s| !s.trim().is_empty()).or_else(|| get_clipboard_text(true).filter(|s| !s.trim().is_empty())) }
pub fn read_both() -> (String, String) {
    (get_clipboard_text(false).filter(|s| !s.is_empty()).unwrap_or_else(|| "(Vide)".into()),
     get_clipboard_text(true).filter(|s| !s.is_empty()).unwrap_or_else(|| "(Vide)".into()))
}

fn parse_clip(tr: &str, h: u64, primary: bool) -> Option<ClipEvent> {
            if tr.starts_with("TODO:") && !tr.contains(char::from(10)) {
                match tr.strip_suffix("# BIP") { Some(body) => { let msg = body.strip_prefix("TODO:").unwrap_or("").trim(); if msg.is_empty() { None } else { Some(ClipEvent::CommitTag { hash: h, msg: msg.into() }) } } None => Some(ClipEvent::Incomplete) }
            } else if let Some(start) = ["BIP FORCE #", "BIP RETOUR", "BIP RELANCER", "BIP #"].iter().filter_map(|pat| tr.match_indices(pat).find(|(i, _)| *i == 0 || tr.as_bytes()[i - 1] == 10).map(|(i, _)| i)).min() {
                let c = tr[start..].trim();
                Some(if c.ends_with("# BIP") { ClipEvent::ValidCommand { hash: h, cmd: c.into(), primary } } else { ClipEvent::Incomplete })
            } else { None }
}

pub fn spawn_watcher() -> Receiver<ClipEvent> {
    let (tx, rx) = mpsc::channel();
    let saved = load_saved_hash();
    let last_sent = std::sync::Arc::new(std::sync::Mutex::new((0u64, std::time::Instant::now() - Duration::from_secs(10))));
    for primary in [false, true] {
        let tx = tx.clone(); let last_sent = last_sent.clone();
        thread::spawn(move || {
            let mut args: Vec<&str> = vec!["--no-newline"];
            if primary { args.push("--primary"); }
            args.extend(["--watch", "python3", "-c", "import sys; d=sys.stdin.buffer.read(); sys.stdout.buffer.write(d+bytes([0])); sys.stdout.buffer.flush()"]);
            let Ok(mut child) = Command::new("wl-paste").args(&args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return; };
            let Some(out) = child.stdout.take() else { return; };
            let mut reader = std::io::BufReader::new(out);
            let mut first = true;
            loop {
                let mut buf = Vec::new();
                match std::io::BufRead::read_until(&mut reader, 0, &mut buf) { Ok(0) | Err(_) => break, Ok(_) => {} }
                if buf.last() == Some(&0) { buf.pop(); }
                let txt = String::from_utf8_lossy(&buf).into_owned();
                let h = hash_str(&txt);
                if first { first = false; if h == saved { continue; } }
                if h == LAST_SELF_HASH.load(Ordering::Relaxed) || txt.trim().is_empty() { continue; }
                let clean_txt = txt.replace(char::from(13), "").replace(char::from(160), " ");
                let tr = clean_txt.trim();
                let ev = parse_clip(tr, h, primary);
                if let Some(ev) = ev {
                    let mut ls = last_sent.lock().unwrap_or_else(|e| e.into_inner());
                    if h != ls.0 || ls.1.elapsed() >= Duration::from_millis(1500) { *ls = (h, std::time::Instant::now()); let _ = tx.send(ev); }
                }
            }
        });
    }
    rx
}

fn run_wl_copy(args: &[&str], data: &[u8]) {
    if let Ok(mut child) = Command::new("wl-copy").args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(data); }
        std::thread::spawn(move || { let _ = child.wait(); });
    }
}
pub fn clear() { LAST_SELF_HASH.store(hash_str(" "), Ordering::Relaxed); run_wl_copy(&[], b" "); run_wl_copy(&["--primary"], b" "); }
pub enum Dest { Primary, Both }
pub fn write(dest: Dest, text: &str) {
    LAST_SELF_HASH.store(hash_str(text), Ordering::Relaxed);
    match dest {
        Dest::Primary => run_wl_copy(&["--primary", "--trim-newline"], text.as_bytes()),
        Dest::Both => { run_wl_copy(&["--primary", "--trim-newline"], text.as_bytes()); run_wl_copy(&["--trim-newline"], text.as_bytes()); }
    }
}
pub fn write_file_uri(path: &std::path::Path) { let mut uri = String::from("file://"); for b in path.display().to_string().bytes() { if b.is_ascii_alphanumeric() || [47, 45, 46, 95, 126].contains(&b) { uri.push(b as char); } else { uri.push_str(&format!("%{b:02X}")); } } run_wl_copy(&["--type", "text/uri-list"], uri.as_bytes()); }
pub fn default_archive_dir() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Documents") }
pub fn default_projects_dir() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("GITHUB") }
pub struct ConfigSave<'a> {
    pub fmt: &'a str, pub lvl: u8,
    pub archive: &'a std::path::Path,
    pub projects: &'a std::path::Path,
    pub export: &'a std::path::Path,
    pub verbose: [u8; 4], pub gh_user: &'a str,
    pub last_proj: &'a std::path::Path,
    pub makepkg: usize, pub auto_send: bool,
}
pub fn save_config(cfg: ConfigSave<'_>) {
    let ConfigSave { fmt, lvl, archive, projects, export, verbose, gh_user, last_proj, makepkg, auto_send } = cfg;
    write_if_changed(&config_path(), &format!("[archive]
format = {fmt}
level = {lvl}
dir = {}
projects_dir = {}
export_dir = {}
[cargo]
verbose = {}_{}_{}_{}
[github]
user = {gh_user}
[package]
profile = {makepkg}
[project]
last = {}
[retour]
auto_send = {}
", archive.display(), projects.display(), export.display(), verbose[0], verbose[1], verbose[2], verbose[3], last_proj.display(), if auto_send { 1 } else { 0 }));
}
pub type LoadedConfig = (String, u8, PathBuf, PathBuf, PathBuf, [u8; 4], String, Option<PathBuf>, usize, bool);
pub fn load_config() -> LoadedConfig {
    let raw = fs::read_to_string(config_path()).unwrap_or_default();
    let get = |k: &str| raw.lines().find_map(|l| l.trim().strip_prefix(k).and_then(|r| r.trim().strip_prefix(char::from(61))).map(|v| v.trim().to_string()));
    let fmt = get("format").filter(|v| v == "7z" || v == "zip").unwrap_or_else(|| "7z".into());
    let lvl = get("level").and_then(|v| v.parse().ok()).filter(|&l| l <= 2).unwrap_or(1);
    let dir = get("dir").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(default_archive_dir);
    let pdir = get("projects_dir").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(default_projects_dir);
    let vb = get("verbose").map(|s| { let p: Vec<u8> = s.split(char::from(95)).filter_map(|x| x.parse().ok()).map(|x: u8| x.min(2)).collect(); [p.first().copied().unwrap_or(1), p.get(1).copied().unwrap_or(1), p.get(2).copied().unwrap_or(1), p.get(3).copied().unwrap_or(1)] }).unwrap_or([1, 1, 1, 1]);
    let edir = get("export_dir").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(default_archive_dir);
    (fmt, lvl, dir, pdir, edir, vb, get("user").unwrap_or_default(), get("last").filter(|v| !v.is_empty()).map(PathBuf::from), get("profile").and_then(|v| v.parse().ok()).unwrap_or(0), get("auto_send").map(|v| v == "1").unwrap_or(false))
}
pub fn save_lines(kind: &str, proj: &str, list: &[String]) { write_if_changed(&cache_dir().join(format!("{kind}_{proj}.log")), &list.join("
")); }
pub fn load_lines(kind: &str, proj: &str) -> Vec<String> { fs::read_to_string(cache_dir().join(format!("{kind}_{proj}.log"))).map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::{parse_clip, ClipEvent};
    #[test]
    fn bip_valide_et_incomplet() {
        assert!(matches!(parse_clip("BIP # t\nls # BIP", 1, false), Some(ClipEvent::ValidCommand { primary: false, .. })));
        assert!(matches!(parse_clip("BIP # t\nls", 1, true), Some(ClipEvent::Incomplete)));
        assert!(parse_clip("texte BIP # t\nls # BIP", 1, false).is_none());
    }
    #[test]
    fn todo_et_prefixes() {
        assert!(matches!(parse_clip("TODO: corriger # BIP", 2, false), Some(ClipEvent::CommitTag { .. })));
        assert!(matches!(parse_clip("BIP RETOUR SORTIE # t\nls # BIP", 3, true), Some(ClipEvent::ValidCommand { primary: true, .. })));
        assert!(parse_clip("rien", 4, false).is_none());
    }
}
