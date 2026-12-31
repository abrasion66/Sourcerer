//! Estimation du temps de build et barre de progression.
use crate::clipboard::ram_dir;
use std::fs;
use std::path::Path;

pub fn walk_rs(dir: &Path, out: &mut Vec<std::path::PathBuf>) { for e in fs::read_dir(dir).into_iter().flatten().flatten() { let p = e.path(); if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { walk_rs(&p, out); } else if p.extension().and_then(|s| s.to_str()) == Some("rs") { out.push(p); } } }

pub fn count_rust_stats(dir: &Path) -> (usize, usize) { let mut files = Vec::new(); walk_rs(dir, &mut files); let loc = files.iter().filter_map(|p| fs::read_to_string(p).ok()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).count()).sum(); (files.len(), loc) }

pub fn save_build_stat(project: &str, secs: f64, total_lines: usize, total_units: usize, link_secs: f64) {
    let path = ram_dir().join("sourcerer_build_stats.log");
    let mut rows: Vec<String> = fs::read_to_string(&path).unwrap_or_default().lines().filter(|l| !l.starts_with(&format!("{project}="))).map(String::from).collect();
    rows.push(format!("{project}={secs:.4}:{total_lines}:{total_units}:{link_secs:.4}"));
    let _ = fs::write(path, rows.join("\n"));
}

pub fn load_build_stat(project: &str) -> Option<(f64, usize, usize, f64)> {
    let raw = fs::read_to_string(ram_dir().join("sourcerer_build_stats.log")).ok()?;
    let val = raw.lines().find_map(|l| l.strip_prefix(&format!("{project}=")))?;
    let mut p = val.split(':');
    Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next().and_then(|v| v.parse().ok()).unwrap_or(0), p.next().and_then(|v| v.parse().ok()).unwrap_or(0.0)))
}

pub fn estimated_secs(root: &Path, project: &str) -> Option<f64> {
    let (secs, lines, _, _) = load_build_stat(project)?;
    if lines == 0 { return None; }
    let (_, cur_lines) = count_rust_stats(&root.join("src"));
    Some((secs / lines as f64) * cur_lines.max(1) as f64)
}

pub fn snapshot_for_build(root: &Path, project: &str) -> (usize, Option<f64>, usize, f64) {
    let (files, cur_lines) = count_rust_stats(&root.join("src"));
    let stat = load_build_stat(project);
    let est = stat.and_then(|(secs, lines, _, _)| if lines == 0 { None } else { Some((secs / lines as f64) * cur_lines.max(1) as f64) });
    (files, est, stat.map(|(_, _, u, _)| u).unwrap_or(0), stat.map(|(_, _, _, l)| l).unwrap_or(0.0))
}

pub fn progress_bar_cached(cache: (usize, Option<f64>, usize, f64), elapsed: f64, done_units: usize, link_elapsed: Option<f64>, done: bool) -> (u8, String) {
    let (files, est, k_units, k_link) = cache;
    let known_units = k_units.max(done_units + 1);
    let pct = if done { 100 } else if let Some(le) = link_elapsed {
        let l_ratio = if k_link > 0.05 { (le / k_link).min(0.95) } else { 0.5 };
        (80.0 + l_ratio * 19.0).min(99.0) as u8
    } else {
        let u_ratio = (done_units as f64 / known_units.max(1) as f64).min(0.95);
        let t_ratio = est.map(|e| (elapsed / e.max(0.2)).min(0.95)).unwrap_or(u_ratio);
        let w = (files.max(1) as f64 / (files.max(1) as f64 + 4.0)).clamp(0.3, 0.85);
        (((u_ratio * (1.0 - w) + t_ratio * w) * 80.0).min(80.0)) as u8
    };
    let filled = (pct as usize * 22) / 100;
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(22 - filled));
    let rem = if done { format!("Terminé en {elapsed:.1}s") } else if let Some(le) = link_elapsed {
        if k_link > 0.05 { format!("Final ~{:.1}s", (k_link - le).max(0.1)) } else { format!("Final {le:.1}s") }
    } else if let Some(e) = est { format!("~{:.1}s restant", (e - elapsed).max(0.1)) } else { format!("{elapsed:.1}s") };
    (pct, format!(" [{bar}] {pct:>3}% • {done_units} crates • {files} fichiers .rs • {rem} "))
}

#[cfg(test)]
mod tests {
    use super::progress_bar_cached;
    #[test]
    fn test_progress_bar_done_and_running() {
        let (pct_done, bar_done) = progress_bar_cached((2, None, 0, 0.0), 1.5, 4, None, true);
        assert_eq!(pct_done, 100);
        assert!(bar_done.contains("Terminé en 1.5s"));
        let (pct_run, bar_run) = progress_bar_cached((2, None, 0, 2.0), 0.5, 2, Some(1.0), false);
        assert!((80..100).contains(&pct_run));
        assert!(bar_run.contains("Final ~1.0s"));
    }
}
