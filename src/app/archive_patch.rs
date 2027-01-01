
//! Patch archive tar : decompression RAM, analyse, ecrasement.
//! Pieges : parent unique retire, fichier en vrac cherche par nom,
//! ambigu ou introuvable jamais ecrase, chemins sortants refuses.
use super::App;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

pub struct PatchItem { pub src: PathBuf, pub rel: String, pub target: Option<PathBuf>, pub action: u8 }
pub struct PatchPlan { pub name: String, pub tmp: PathBuf, pub items: Vec<PatchItem> }

pub fn has_7z() -> bool { static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *HAS.get_or_init(|| std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join("7z").is_file())).unwrap_or(false)) }
pub fn extract_archive(name: &str, archive: &Path, tmp: &Path) -> bool {
    let p = archive.display().to_string();
    let out = tmp.display().to_string();
    let lname = name.to_lowercase(); let mut cmd = if lname.ends_with(".7z") {
        let mut c = Command::new("7z"); c.args(["x", "-aoa", &p, &format!("-o{out}")]); c
    } else if [".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst"].iter().any(|e| lname.ends_with(e)) {
        let mut c = Command::new("tar"); c.args(["-xf", &p, "-C", &out]); c
    } else {
        let mut c = Command::new("7z"); c.args(["x", "-aoa", &p, &format!("-o{out}")]); c
    };
    cmd.stdout(Stdio::null()).stderr(Stdio::null())
        .status().map(|st| st.success()).unwrap_or(false)
}

pub fn is_tar_name(name: &str) -> bool { let n = name.to_lowercase(); [".7z", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst", ".zip"].iter().any(|e| n.ends_with(e)) }

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path(); let n = e.file_name().to_string_lossy().into_owned();
            if super::IGNORED_NAMES.contains(&n.as_str()) { continue; }
            match fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() && !m.file_type().is_symlink() => walk_files(&p, out),
                Ok(m) if m.is_file() => out.push(p),
                _ => {}
            }
        }
    }
}

fn build_patch_plan(root: PathBuf, archive: PathBuf) -> Result<(PatchPlan, Vec<String>), String> {
        let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let base = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = crate::clipboard::ram_dir().join(format!("sourcerer_patch_{}_{}", std::process::id(), base));
        if fs::create_dir_all(&tmp).is_err() { return Err("Dossier RAM impossible".into()); }
        let ok = extract_archive(&name, &archive, &tmp);
        if !ok { let _ = fs::remove_dir_all(&tmp); return Err(format!("Extraction archive impossible : {name}")); }
        let mut extracted = Vec::new(); walk_files(&tmp, &mut extracted); extracted.sort();
        let mut rels: Vec<PathBuf> = extracted.iter().filter_map(|p| p.strip_prefix(&tmp).ok().map(|r| r.to_path_buf())).collect();
        let firsts: Vec<String> = rels.iter().filter_map(|r| r.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned())).collect();
        let stripped: Vec<PathBuf> = rels.iter().map(|r| r.components().skip(1).collect()).collect();
        let single_parent = !firsts.is_empty() && firsts.iter().all(|f| *f == firsts[0]) && rels.iter().all(|r| r.components().count() > 1) && stripped.iter().any(|r| root.join(r).is_file() || r.components().next().map(|c| root.join(c.as_os_str()).is_dir()).unwrap_or(false));
        if single_parent { rels = stripped; }
        let mut project_files = Vec::new(); walk_files(&root, &mut project_files);
        let mut items = Vec::new();
        for (src, rel) in extracted.into_iter().zip(rels) {
            let rel_str = rel.display().to_string();
            let unsafe_path = rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)));
            if unsafe_path { items.push(PatchItem { src, rel: rel_str, target: None, action: 5 }); continue; }
            let direct = root.join(&rel);
            let (target, action) = if direct.is_file() {
                let same = fs::read(&src).ok() == fs::read(&direct).ok() && fs::read(&src).is_ok();
                (Some(direct), if same { 2 } else { 0 })
            } else if rel.components().count() > 1 {
                (Some(direct), 1)
            } else {
                let fname = rel.file_name().map(|n| n.to_os_string());
                let cands: Vec<PathBuf> = project_files.iter().filter(|p| p.file_name().map(|n| n.to_os_string()) == fname).cloned().collect();
                match cands.len() {
                    1 => { let t = cands[0].clone(); let same = fs::read(&src).ok() == fs::read(&t).ok() && fs::read(&src).is_ok(); (Some(t), if same { 2 } else { 0 }) }
                    0 => (None, 4),
                    _ => (None, 3),
                }
            };
            items.push(PatchItem { src, rel: rel_str, target, action });
        }
        let count = |a: u8| items.iter().filter(|i| i.action == a).count();
        let mut lines = vec![
            format!("Patch : {name}"),
            format!("Ecraser : {}   Creer : {}   Deja a jour : {}", count(0), count(1), count(2)),
            format!("Ambigu : {}   Introuvable : {}   Refuse : {}", count(3), count(4), count(5)),
            String::new(),
        ];
        for i in &items {
            let label = match i.action { 0 => "ECRASER", 1 => "CREER", 2 => "A JOUR", 3 => "AMBIGU", 4 => "INTROUVABLE", _ => "REFUSE" };
        let cible = i.target.as_ref().map(|t| t.strip_prefix(&root).map(|r| r.display().to_string()).unwrap_or_else(|_| t.display().to_string())).unwrap_or_else(|| "-".into());
            lines.push(format!("{label:<12} {}  ->  {cible}", i.rel));
        }
        lines.push(String::new());
        lines.push("Maintenir Espace 2s pour appliquer, Echap pour annuler".into());
        Ok((PatchPlan { name, tmp, items }, lines))
}

impl App {
    pub fn start_patch_archive(&mut self, chosen: Option<PathBuf>) {
        if self.patch_plan.is_some() { if chosen.is_some() { return; } self.cancel_patch(); }
        if self.patch_rx.is_some() && chosen.is_none() { return; }
        let archive = match chosen {
            Some(p) => Some(p),
            None => {
                let mut cands: Vec<PathBuf> = Vec::new();
                if let Ok(rd) = fs::read_dir(&self.root_dir) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().into_owned(); if is_tar_name(&n) { cands.push(e.path()); } } }
                cands.sort();
                let cur = self.nodes.get(self.selected_index).filter(|n| is_tar_name(&n.name)).map(|n| n.path.clone());
                match cur.and_then(|c| cands.iter().position(|p| *p == c)) { Some(i) if cands.len() > 1 => Some(cands[(i + 1) % cands.len()].clone()), _ => cands.into_iter().max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok()) }
            }
        };
        let Some(archive) = archive else { self.splash_info.negative("Aucune archive tar a la racine"); self.status_message = "Aucune archive tar a cote de Cargo.toml".into(); return; };
        self.rebuild_tree(); if let Some(pos) = self.nodes.iter().position(|n| n.path == archive) { self.selected_index = pos; }
        if self.patch_pending.as_ref() == Some(&archive) { return; }
        self.patch_pending = Some(archive.clone()); self.preview_title = "Patch archive".into(); self.preview_lines = vec!["⏳ Extraction archive...".into()]; self.preview_scroll = 0;
        let (tx, rx) = std::sync::mpsc::channel(); self.patch_rx = Some(rx); let root = self.root_dir.clone();
        std::thread::spawn(move || { let _ = tx.send(build_patch_plan(root, archive)); });
    }
    pub fn cancel_patch(&mut self) {
        if let Some(plan) = self.patch_plan.take() { let _ = fs::remove_dir_all(&plan.tmp); self.status_message = "Patch annule, rien ecrase".into(); self.patch_auto_suppress = true; self.load_selected_preview(); self.patch_auto_suppress = false; }
        self.patch_hold = None;
    }
    pub fn apply_patch(&mut self) {
        let Some(plan) = self.patch_plan.take() else { return; };
        self.patch_hold = None;
        let mut done = 0usize; let mut created = 0usize; let mut failed: Vec<String> = Vec::new();
        let mut backups: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        for i in &plan.items {
            if i.action > 1 { continue; }
            let Some(target) = &i.target else { continue; };
            backups.push((target.clone(), fs::read(target).ok()));
            if let Ok(old) = fs::read_to_string(target) { self.file_diffs.entry(target.clone()).or_insert_with(|| old.lines().map(crate::ui::clean_display_line).collect()); }
            let parent_ok = target.parent().map(|p| fs::create_dir_all(p).is_ok()).unwrap_or(false);
            if parent_ok && fs::copy(&i.src, target).is_ok() {
                if i.action == 1 { created += 1; } else { done += 1; }
                self.modified_files.insert(target.clone(), 0);
            } else { failed.push(i.rel.clone()); }
        }
        if !failed.is_empty() {
            let mut restore_failed: Vec<String> = Vec::new();
            for (target, old) in backups {
                let ok = match old {
                    Some(bytes) => fs::write(&target, bytes).is_ok(),
                    None => fs::remove_file(&target).is_ok() || !target.exists(),
                };
                if !ok { restore_failed.push(target.display().to_string()); }
            }
            self.splash_info.negative(format!("Patch refuse, retour arriere : {}", failed.join(", ")));
            self.status_message = if restore_failed.is_empty() {
                "Patch echoue, fichiers restaures".into()
            } else {
                format!("Patch echoue, restauration incomplete : {}", restore_failed.join(", "))
            };
        } else {
            if done == 0 && created == 0 { self.splash_info.negative("Patch : rien applique, voir le recap"); } else { self.splash_info.positive(format!("Patch applique : {done} ecrase(s), {created} cree(s)")); }
            self.status_message = format!("Patch {} applique : {done} ecrase(s), {created} cree(s)", plan.name);
        }
        let _ = fs::remove_dir_all(&plan.tmp);
        self.patch_auto_suppress = true; self.rebuild_tree(); self.load_selected_preview(); self.patch_auto_suppress = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_build_patch_plan() {
        let base = std::env::temp_dir().join(format!("sourcerer_patch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("root"); let stage = base.join("stage");
        fs::create_dir_all(root.join("src")).unwrap(); fs::create_dir_all(root.join("other")).unwrap();
        fs::create_dir_all(stage.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "old").unwrap();
        fs::write(root.join("src/util.rs"), "a").unwrap(); fs::write(root.join("other/util.rs"), "b").unwrap();
        fs::write(stage.join("src/main.rs"), "new").unwrap();
        fs::write(stage.join("src/nouveau.rs"), "n").unwrap();
        fs::write(stage.join("util.rs"), "x").unwrap();
        let archive = base.join("patch.tar.zst");
        let st = Command::new("tar").args(["--zstd", "-cf", &archive.display().to_string(), "-C", &stage.display().to_string(), "."]).status().unwrap();
        assert!(st.success());
        let (plan, _lines) = build_patch_plan(root, archive).unwrap();
        let action = |rel: &str| plan.items.iter().find(|i| i.rel == rel).map(|i| i.action);
        assert_eq!(action("src/main.rs"), Some(0));
        assert_eq!(action("src/nouveau.rs"), Some(1));
        assert_eq!(action("util.rs"), Some(3));
        let _ = fs::remove_dir_all(&plan.tmp); let _ = fs::remove_dir_all(&base);
    }
}
