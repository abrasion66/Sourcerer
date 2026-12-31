
//! Patch archive tar : decompression RAM, analyse, ecrasement.
//! Pieges : parent unique retire, fichier en vrac cherche par nom,
//! ambigu ou introuvable jamais ecrase, chemins sortants refuses.
use super::App;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

pub struct PatchItem { pub src: PathBuf, pub rel: String, pub target: Option<PathBuf>, pub action: u8 }
pub struct PatchPlan { pub name: String, pub tmp: PathBuf, pub items: Vec<PatchItem> }

pub fn is_tar_name(name: &str) -> bool { [".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst", ".zip"].iter().any(|e| name.ends_with(e)) }

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path(); let n = e.file_name().to_string_lossy().into_owned();
            if n == ".git" || n == "target" { continue; }
            match fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() && !m.file_type().is_symlink() => walk_files(&p, out),
                Ok(m) if m.is_file() => out.push(p),
                _ => {}
            }
        }
    }
}

impl App {
    pub fn start_patch_archive(&mut self, chosen: Option<PathBuf>) {
        if self.patch_plan.is_some() { if chosen.is_some() { return; } self.cancel_patch(); }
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
        let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let base = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = crate::clipboard::ram_dir().join(format!("sourcerer_patch_{}_{}", std::process::id(), base));
        if fs::create_dir_all(&tmp).is_err() { self.splash_info.negative("Dossier RAM impossible"); return; }
        let ok = Command::new("7z").args(["x", "-y", &format!("-o{}", tmp.display()), &archive.display().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if !ok { let _ = fs::remove_dir_all(&tmp); self.splash_info.negative(format!("Extraction archive impossible : {name}")); return; }
        let mut extracted = Vec::new(); walk_files(&tmp, &mut extracted); extracted.sort();
        let mut rels: Vec<PathBuf> = extracted.iter().filter_map(|p| p.strip_prefix(&tmp).ok().map(|r| r.to_path_buf())).collect();
        let firsts: Vec<String> = rels.iter().filter_map(|r| r.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned())).collect();
        let stripped: Vec<PathBuf> = rels.iter().map(|r| r.components().skip(1).collect()).collect();
        let single_parent = !firsts.is_empty() && firsts.iter().all(|f| *f == firsts[0]) && rels.iter().all(|r| r.components().count() > 1) && stripped.iter().any(|r| self.root_dir.join(r).is_file() || r.components().next().map(|c| self.root_dir.join(c.as_os_str()).is_dir()).unwrap_or(false));
        if single_parent { rels = stripped; }
        let mut project_files = Vec::new(); walk_files(&self.root_dir, &mut project_files);
        let mut items = Vec::new();
        for (src, rel) in extracted.into_iter().zip(rels) {
            let rel_str = rel.display().to_string();
            let unsafe_path = rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)));
            if unsafe_path { items.push(PatchItem { src, rel: rel_str, target: None, action: 5 }); continue; }
            let direct = self.root_dir.join(&rel);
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
            let cible = i.target.as_ref().map(|t| self.rel_path(t)).unwrap_or_else(|| "-".into());
            lines.push(format!("{label:<12} {}  ->  {cible}", i.rel));
        }
        lines.push(String::new());
        lines.push("Maintenir Espace 2s pour appliquer, Echap pour annuler".into());
        self.preview_title = format!("Patch {name}");
        self.preview_lines = lines; self.preview_scroll = 0;
        self.status_message = format!("Patch {name} : maintenir Espace 2s, Echap annule");
        self.patch_plan = Some(PatchPlan { name, tmp, items });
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
            for (target, old) in backups { match old { Some(bytes) => { let _ = fs::write(&target, bytes); } None => { let _ = fs::remove_file(&target); } } }
            self.splash_info.negative(format!("Patch refuse, retour arriere : {}", failed.join(", ")));
            self.status_message = "Patch echoue, fichiers restaures".into();
        } else {
            if done == 0 && created == 0 { self.splash_info.negative("Patch : rien applique, voir le recap"); } else { self.splash_info.positive(format!("Patch applique : {done} ecrase(s), {created} cree(s)")); }
            self.status_message = format!("Patch {} applique : {done} ecrase(s), {created} cree(s)", plan.name);
        }
        let _ = fs::remove_dir_all(&plan.tmp);
        self.patch_auto_suppress = true; self.rebuild_tree(); self.load_selected_preview(); self.patch_auto_suppress = false;
    }
}
