//! Verification des mises a jour de crates et ecriture Cargo.toml.
//! Piege : verifier l'ecriture reelle avant d'annoncer le succes,
//! rollback prevu si le check echoue apres mise a jour.
use crate::theme::Theme;
use crate::ui::centered_rect;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::style::Modifier;
use ratatui::text::Span;
use ratatui::widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, TableState};
use ratatui::Frame;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

fn curl_text(url: &str) -> String {
    let ua = format!("sourcerer/{}", env!("CARGO_PKG_VERSION"));
    Command::new("curl").args(["-fsSL", "--connect-timeout", "5", "--max-time", "15", "-A", &ua, url])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct CrateRow {
    pub name: String,
    pub current: String,
    pub minor_upd: Option<String>,
    pub major_bump: Option<String>,
    pub pre_upd: Option<String>,
    pub desc: String,
    pub repo: String,
    pub choice: u8,
    pub checked: bool,
}
impl CrateRow {
    pub fn target(&self) -> Option<&str> { match self.choice { 1 => self.minor_upd.as_deref(), 2 => self.major_bump.as_deref(), 3 => self.pre_upd.as_deref(), _ => None } }
    pub fn cycle_choice(&mut self, dir: isize) { let valid=[true,self.minor_upd.is_some(),self.major_bump.is_some(),self.pre_upd.is_some()]; let mut c=self.choice as isize; for _ in 0..4 { c=(c+dir).rem_euclid(4); if valid[c as usize] { break; } } self.choice=c as u8; self.checked=self.choice>0; }
}

fn json_str(json: &str, key: &str) -> String {
    let qq = char::from(34); let pat = format!("{0}{1}{0}:{0}", qq, key);
    let Some(rest) = json.split(&pat).nth(1) else { return String::new(); };
    let mut out = String::new(); let mut esc = false;
    for c in rest.chars() {
        if esc { out.push(if c == char::from(110) { char::from(10) } else if c == char::from(116) { char::from(9) } else { c }); esc = false; }
        else if c == char::from(92) { esc = true; }
        else if c == char::from(34) { break; }
        else { out.push(c); }
    }
    out
}

pub fn spawn_fetch(root: PathBuf) -> Receiver<Vec<CrateRow>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let rows = fetch_all(&root);
        let _ = tx.send(rows);
    });
    rx
}

fn parse_ver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut it = clean.split(char::from(46));
    let maj = it.next()?.parse().ok()?;
    let min = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pat = it.next().and_then(|s| s.split('-').next()?.parse().ok()).unwrap_or(0);
    Some((maj, min, pat))
}

fn is_stable(v: &str) -> bool { !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == char::from(46)) && parse_ver(v).is_some() }

fn same_compat(cur: (u64, u64, u64), cand: (u64, u64, u64)) -> bool {
    if cur.0 == 0 { cand.0 == 0 && cand.1 == cur.1 } else { cand.0 == cur.0 }
}

fn fetch_all(root: &Path) -> Vec<CrateRow> {
    let toml_txt = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let lock_txt = fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default();
    let mut deps = Vec::new();
    let mut in_deps = false;
    for l in toml_txt.lines() {
        let tr = l.trim();
        if tr.starts_with('[') { in_deps = matches!(tr, "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]"); continue; }
        if in_deps && !tr.is_empty() && !tr.starts_with('#') {
            if let Some((k, v)) = tr.split_once('=') {
                let name = k.trim().to_string();
                let v_part = v.split_once("version").map(|(_, r)| r).unwrap_or(v);
                let raw_v = v_part.split(char::from(34)).nth(1).unwrap_or("").to_string();
                if !name.is_empty() && !raw_v.is_empty() { deps.push((name, raw_v)); }
            }
        }
    }
    let mut out = Vec::new();
    for (name, decl_v) in deps {
        let cur_v = lock_txt.split("[[package]]").skip(1).find_map(|blk| {
            let n = blk.lines().find_map(|l| l.trim().strip_prefix("name = "))?.trim_matches(char::from(34));
            if n == name { blk.lines().find_map(|l| l.trim().strip_prefix("version = ")).map(|v| v.trim_matches(char::from(34)).to_string()) } else { None }
        }).unwrap_or(decl_v);
        let Some(cur_t) = parse_ver(&cur_v) else { out.push(CrateRow { name, current: cur_v, minor_upd: None, major_bump: None, pre_upd: None, desc: String::new(), repo: String::new(), choice: 0, checked: false }); continue; };
        let url = format!("https://crates.io/api/v1/crates/{name}");
        let json = curl_text(&url);
        let (mut minor_upd, mut major_bump, mut pre_upd) = (None, None, None);
        let desc = json_str(&json, "description"); let repo = json_str(&json, "repository");
        let (mut best_min, mut best_maj, mut best_pre) = (cur_t, cur_t, cur_t);
        for part in json.split("\"num\":\"").skip(1) {
            let v_str = part.split(char::from(34)).next().unwrap_or("");
            if v_str.is_empty() || part.split("}").next().unwrap_or("").contains("\"yanked\":true") { continue; }
            if let Some(vt) = parse_ver(v_str) {
                if vt > cur_t {
                    if !is_stable(v_str) { if vt >= best_pre { best_pre = vt; pre_upd = Some(v_str.to_string()); } }
                    else if same_compat(cur_t, vt) && vt > best_min { best_min = vt; minor_upd = Some(v_str.to_string()); }
                    else if !same_compat(cur_t, vt) && vt > best_maj { best_maj = vt; major_bump = Some(v_str.to_string()); }
                }
            }
        }
        let choice=if minor_upd.is_some() {1} else if major_bump.is_some() {2} else {0}; let checked=choice==1; out.push(CrateRow { name, current: cur_v, minor_upd, major_bump, pre_upd, desc, repo, choice, checked });
    }
    out
}

pub fn set_cargo_toml_ver(root: &Path, crate_name: &str, new_ver: &str) -> bool {
    let p = root.join("Cargo.toml");
    let Ok(txt) = fs::read_to_string(&p) else { return false; };
    let mut out = Vec::new();
    let mut changed = false;
    for l in txt.lines() {
        let tr = l.trim();
        if tr.starts_with(&format!("{crate_name} ")) || tr.starts_with(&format!("{crate_name}=")) {
            let Some(base) = l.find("version").or_else(|| tr.split(char::from(61)).nth(1).filter(|v| v.trim().starts_with(char::from(34))).map(|_| 0)) else { out.push(l.to_string()); continue; };
            if let Some(q1_rel) = l[base..].find(char::from(34)) {
                let q1 = base + q1_rel;
                if let Some(q2_rel) = l[q1 + 1..].find(char::from(34)) {
                    out.push(format!("{}{}{}", &l[..=q1], new_ver.trim(), &l[q1 + 1 + q2_rel..]));
                    changed = true; continue;
                }
            }
        }
        out.push(l.to_string());
    }
    if changed { let mut s = out.join(&char::from(10).to_string()); if txt.ends_with(char::from(10)) { s.push(char::from(10)); } return fs::write(&p, s).is_ok(); }
    changed
}

fn clean_notes(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_code = false;
    for line in raw.lines() {
        let tr = line.trim();
        if tr.starts_with("```") { in_code = !in_code; continue; }
        if in_code || tr.starts_with("cargo ") || tr.starts_with("$ ") || tr.starts_with("![") || tr.starts_with("<") { continue; }
        let mut s = String::new();
        let mut rest = tr;
        loop {
            if let Some(i) = rest.find("http") {
                s.push_str(&rest[..i]);
                let tail = &rest[i..];
                let end = tail.find(char::from(32)).unwrap_or(tail.len());
                rest = &tail[end..];
            } else { s.push_str(rest); break; }
        }
        let s = s.replace("**", "").replace(char::from(96), "");
        let s = s.trim().trim_end_matches(char::from(40)).trim().to_string();
        if s.is_empty() && out.last().map(|l: &String| l.is_empty()).unwrap_or(true) { continue; }
        out.push(s);
    }
    out.join("
").trim().chars().take(6000).collect()
}

pub fn spawn_release(name: String, repo: String, ver: String) -> Receiver<(String, String)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let title = format!("{name} → {ver}");
        let slug = repo.trim_end_matches(char::from(47)).split("github.com/").nth(1).unwrap_or("").trim_end_matches(".git").to_string();
        if slug.split(char::from(47)).count() < 2 { let _ = tx.send((title, "Repo GitHub introuvable pour cette crate.".into())); return; }
        
        for tag in [format!("v{ver}"), ver.clone()] {
            let json = curl_text(&format!("https://api.github.com/repos/{slug}/releases/tags/{tag}"));
            let body = json_str(&json, "body");
            if !body.trim().is_empty() { let _ = tx.send((title, clean_notes(&body))); return; }
        }
        let cl = curl_text(&format!("https://raw.githubusercontent.com/{slug}/HEAD/CHANGELOG.md"));
        if let Some(pos) = cl.find(&ver) {
            let start = cl[..pos].rfind("
#").unwrap_or(0);
            let _ = tx.send((title, clean_notes(&cl[start..]))); return;
        }
        let _ = tx.send((title, "Aucune release GitHub ni CHANGELOG trouvés pour cette version.".into()));
    });
    rx
}

pub fn render_popup(frame: &mut Frame, rows: &[CrateRow], cursor: usize, _col: usize, loading: bool, tick: usize, info: Option<&(String, String, usize)>) {
    let area = centered_rect(crate::ui::CRATES_PCT.0, crate::ui::CRATES_PCT.1, frame.area()); frame.render_widget(Clear, area);
    let frames = ["⠋","⠙","⠹","⠸","⠼","⠴","⠦","⠧","⠇","⠏"];
    let nsel = rows.iter().filter(|r| r.checked && r.target().is_some()).count();
    let nmaj = rows.iter().filter(|r| r.checked && r.choice==2).count();
    let title = if loading { format!(" 📦 Dépendances — {} crates.io... ", frames[tick % frames.len()]) } else { format!(" 📦 Dépendances — {nsel} sélectionnée(s), {nmaj} majeure(s) ") };
    let block = Block::default().title(Span::styled(title, Theme::border_active())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active());
    if let Some((ititle, ibody, iscroll)) = info {
        frame.render_widget(Paragraph::new(format!("{ititle}

{ibody}

[↑/↓] défiler  [D/Esc] retour")).block(block).wrap(ratatui::widgets::Wrap { trim: false }).scroll((*iscroll as u16, 0)), area);
        return;
    }
    if loading && rows.is_empty() { frame.render_widget(Paragraph::new("Analyse...").alignment(Alignment::Center).block(block), area); return; }
    let chunks = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(3), Constraint::Length(3), Constraint::Length(2)]).split(area);
    let header = Row::new(["Crate","Actuelle","Cible","Choix"]).style(Theme::tree_dir().add_modifier(Modifier::BOLD)).bottom_margin(1);
    let t_rows: Vec<Row> = rows.iter().enumerate().map(|(i,r)| {
        let sel = i==cursor;
        let boxx = if r.target().is_none() && r.choice==0 { "·" } else if r.checked { "☑" } else { "☐" };
        let cible = r.target().map(|v| format!("→ {v}")).unwrap_or_else(|| "✓ à jour".into());
        let choix = match r.choice { 1=>"mineure", 2=>"majeure", 3=>match r.target().unwrap_or("") { v if v.contains("alpha")=>"alpha", v if v.contains("beta")=>"beta", v if v.contains("rc")=>"rc", _=>"préversion" }, _=>"garder" };
        let st = if sel { Theme::sel_hover() } else if r.choice==3 && r.checked { Theme::restored() } else if r.choice==2 && r.checked { Theme::warn() } else if r.choice==1 && r.checked { Theme::ok() } else { Theme::code_text() };
        Row::new([Cell::from(format!("{boxx} {}", r.name)), Cell::from(r.current.clone()), Cell::from(cible), Cell::from(choix)]).style(st)
    }).collect();
    let table = Table::new(t_rows,[Constraint::Percentage(34),Constraint::Percentage(22),Constraint::Percentage(22),Constraint::Percentage(22)]).header(header).block(block);
    let mut ts=TableState::default(); if !rows.is_empty() { ts.select(Some(cursor)); }
    frame.render_stateful_widget(table, chunks[0], &mut ts);
    let sel_desc = rows.get(cursor).map(|r| if r.repo.is_empty() { r.desc.clone() } else { format!("{}
{}", r.desc, r.repo) }).unwrap_or_default();
    frame.render_widget(Paragraph::new(sel_desc).wrap(ratatui::widgets::Wrap { trim: true }).style(Theme::info()), chunks[1]);
    frame.render_widget(Paragraph::new("[Espace] cocher  [←/→] cible  [A] mineures  [M] majeures  [N] rien  [D] changelog  [Entrée] appliquer").alignment(Alignment::Center).style(Theme::line_number()), chunks[2]);
}

#[cfg(test)]
mod tests {
    use super::{is_stable, parse_ver, same_compat};

    #[test]
    fn test_semver_compat_and_cols() {
        assert_eq!(parse_ver("^0.29.1"), Some((0, 29, 1)));
        assert!(is_stable("2.0.0")); assert!(!is_stable("2.0.0-beta.1")); assert!(!is_stable("2.0.0alpha")); assert!(!is_stable("2.0.0-rc.1"));
        assert!(same_compat((1, 2, 0), (1, 9, 5)));
        assert!(!same_compat((1, 2, 0), (2, 0, 0)));
        assert!(same_compat((0, 29, 0), (0, 29, 4)));
        assert!(!same_compat((0, 29, 0), (0, 30, 0)));

    }
}
