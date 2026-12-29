use crate::theme::Theme;
use crate::ui::centered_rect;
use ratatui::layout::{Alignment, Constraint};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, TableState};
use ratatui::Frame;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

#[derive(Debug, Clone)]
pub struct CrateRow {
    pub name: String,
    pub current: String,
    pub minor_upd: Option<String>,
    pub major_bump: Option<String>,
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
        if tr.starts_with('[') { in_deps = tr == "[dependencies]"; continue; }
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
        let Some(cur_t) = parse_ver(&cur_v) else { out.push(CrateRow { name, current: cur_v, minor_upd: None, major_bump: None }); continue; };
        let url = format!("https://crates.io/api/v1/crates/{name}");
        let json = Command::new("curl").args(["-fsSL", "-A", "sourcerer/0.1", &url]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let (mut minor_upd, mut major_bump) = (None, None);
        let (mut best_min, mut best_maj) = (cur_t, cur_t);
        for part in json.split("\"num\":\"").skip(1) {
            let v_str = part.split(char::from(34)).next().unwrap_or("");
            if v_str.is_empty() || v_str.contains(char::from(45)) || part.split("}").next().unwrap_or("").contains("\"yanked\":true") { continue; }
            if let Some(vt) = parse_ver(v_str) {
                if vt > cur_t {
                    if same_compat(cur_t, vt) && vt > best_min { best_min = vt; minor_upd = Some(v_str.to_string()); }
                    else if !same_compat(cur_t, vt) && vt > best_maj { best_maj = vt; major_bump = Some(v_str.to_string()); }
                }
            }
        }
        out.push(CrateRow { name, current: cur_v, minor_upd, major_bump });
    }
    out
}

pub fn crates_move_row(rows: &[CrateRow], cur: usize, col: usize, delta: isize) -> (usize, usize) { let nc = if delta < 0 { cur.saturating_sub(1) } else if cur + 1 < rows.len() { cur + 1 } else { cur }; let ncol = rows.get(nc).map(|r| if (col == 1 && r.minor_upd.is_none()) || (col == 2 && r.major_bump.is_none()) { 0 } else { col }).unwrap_or(0); (nc, ncol) }
pub fn next_valid_col(row: &CrateRow, cur_col: usize, dir: isize) -> usize {
    let valid = [true, row.minor_upd.is_some(), row.major_bump.is_some()];
    let mut c = cur_col as isize;
    for _ in 0..3 {
        c = (c + dir).rem_euclid(3);
        if valid[c as usize] { return c as usize; }
    }
    0
}

pub fn set_cargo_toml_ver(root: &Path, crate_name: &str, new_ver: &str) -> bool {
    let p = root.join("Cargo.toml");
    let Ok(txt) = fs::read_to_string(&p) else { return false; };
    let mut out = Vec::new();
    let mut changed = false;
    for l in txt.lines() {
        let tr = l.trim();
        if tr.starts_with(&format!("{crate_name} ")) || tr.starts_with(&format!("{crate_name}=")) {
            let base = l.find("version").unwrap_or(0);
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
    if changed { let _ = fs::write(&p, out.join(std::str::from_utf8(&[10]).unwrap_or(""))); }
    changed
}

pub fn render_popup(frame: &mut Frame, rows: &[CrateRow], cursor: usize, col: usize, loading: bool, tick: usize) {
    let area = centered_rect(80, 56, frame.area()); frame.render_widget(Clear, area);
    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let title = if loading {
        format!(" 📦 Dépendances — {} Interrogation de crates.io... ", frames[tick % frames.len()])
    } else {
        " 📦 Dépendances — [↑/↓] Crate | [←/→] Colonne | [Entrée] Appliquer (Cargo.toml) | [R] Actualiser ".into()
    };
    let block = Block::default().title(Span::styled(title, Theme::border_active())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active());
    if loading && rows.is_empty() {
        frame.render_widget(Paragraph::new(vec![Line::from(""), Line::from(Span::styled(format!(" {} Analyse de Cargo.toml et crates.io...", frames[tick % frames.len()]), Theme::tree_file()))]).alignment(Alignment::Center).block(block), area);
        return;
    }
    let header = Row::new(["Crate", "1. Garder actuelle", "2. Update mineure", "3. Bump majeure"]).style(Theme::tree_dir().add_modifier(Modifier::BOLD)).bottom_margin(1);
    let t_rows: Vec<Row> = rows.iter().enumerate().map(|(r_idx, r)| {
        let sel_row = r_idx == cursor;
        let cell_st = |c_idx: usize, base: Style| if sel_row && col == c_idx { Theme::tree_selected() } else { base };
        let cur_lbl = if sel_row && col == 0 { format!("▶ {} (garder)", r.current) } else { r.current.clone() };
        let u_lbl = match &r.minor_upd {
            Some(v) => if sel_row && col == 1 { format!("▶ ⬆ {v}") } else { format!("⬆ {v}") },
            None => if sel_row && col == 1 { "▶ ✓ À jour".into() } else { "✓ À jour".into() },
        };
        let b_lbl = match &r.major_bump {
            Some(v) => if sel_row && col == 2 { format!("▶ 🚀 {v}") } else { format!("🚀 {v}") },
            None => if sel_row && col == 2 { "▶ —".into() } else { "—".into() },
        };
        let u_st = cell_st(1, if r.minor_upd.is_some() { Theme::ok() } else { Theme::line_number() });
        let b_st = cell_st(2, if r.major_bump.is_some() { Theme::warn() } else { Theme::line_number() });
        Row::new([
            Cell::from(r.name.clone()).style(if sel_row { Theme::tree_dir() } else { Theme::tree_file() }),
            Cell::from(cur_lbl).style(cell_st(0, Theme::code_text())),
            Cell::from(u_lbl).style(u_st),
            Cell::from(b_lbl).style(b_st),
        ])
    }).collect();
    let table = Table::new(t_rows, [Constraint::Percentage(28), Constraint::Percentage(24), Constraint::Percentage(24), Constraint::Percentage(24)])
        .header(header).block(block);
    let mut ts = TableState::default(); if !rows.is_empty() { ts.select(Some(cursor)); }
    frame.render_stateful_widget(table, area, &mut ts);
}

#[cfg(test)]
mod tests {
    use super::{next_valid_col, parse_ver, same_compat, CrateRow};

    #[test]
    fn test_semver_compat_and_cols() {
        assert_eq!(parse_ver("^0.29.1"), Some((0, 29, 1)));
        assert!(same_compat((1, 2, 0), (1, 9, 5)));
        assert!(!same_compat((1, 2, 0), (2, 0, 0)));
        assert!(same_compat((0, 29, 0), (0, 29, 4)));
        assert!(!same_compat((0, 29, 0), (0, 30, 0)));

        let row = CrateRow { name: "demo".into(), current: "1.0.0".into(), minor_upd: None, major_bump: Some("2.0.0".into()) };
        assert_eq!(next_valid_col(&row, 0, 1), 2);
        assert_eq!(next_valid_col(&row, 2, 1), 0);
    }
}
