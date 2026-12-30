use super::{render_text_editor_popup, SPINNER};
use crate::app::App;
use crate::git::GitTab;
use crate::theme::Theme;
use crate::ui::centered_rect;
use ratatui::layout::Alignment;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

fn hold_span(t0: std::time::Instant) -> Span<'static> { let pct = ((t0.elapsed().as_secs_f64() / 2.0) * 100.0).min(100.0) as usize; let f = pct * 8 / 100; Span::styled(format!(" [ ⏳ {}{} {:>3}% ] ", "█".repeat(f), "░".repeat(8 - f), pct), Theme::warn()) }
fn render_expl(frame: &mut Frame, expl: &str, area: ratatui::layout::Rect) { frame.render_widget(Paragraph::new(Line::from(Span::styled(expl.to_string(),
    Theme::code_text()))).wrap(ratatui::widgets::Wrap { trim: true }).block(crate::ui::modal_block(Span::styled(" Explication ", Theme::border_inactive()), Theme::border_inactive(), true)), area); }

pub fn startup_picker_box(app: &App, w: u16, h: u16) -> (u16, u16, u16, u16) {
    let longest = app.projects_cache.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0) as u16;
    let mw = (longest + 6).max(81).min(w.saturating_sub(4).max(24)).min(w);
    let mh = ((app.projects_cache.len() as u16) + 9).min(h.saturating_sub(2).max(11)).min(h);
    ((w.saturating_sub(mw)) / 2, (h.saturating_sub(mh)) / 2, mw, mh)
}
pub fn render_startup_picker(frame: &mut Frame, app: &App, cursor: usize) {
    use ratatui::style::{Color, Style};
        const ART: &[&str] = &["███████╗ ██████╗ ██╗   ██╗██████╗  ██████╗███████╗██████╗ ███████╗██████╗",
        "██╔════╝██╔═══██╗██║   ██║██╔══██╗██╔════╝██╔════╝██╔══██╗██╔════╝██╔══██╗",
        "███████╗██║   ██║██║   ██║██████╔╝██║     █████╗  ██████╔╝█████╗  ██████╔╝",
        "╚════██║██║   ██║██║   ██║██╔══██╗██║     ██╔══╝  ██╔══██╗██╔══╝  ██╔══██╗",
        "███████║╚██████╔╝╚██████╔╝██║  ██║╚██████╗███████╗██║  ██║███████╗██║  ██║",
    "╚══════╝ ╚═════╝  ╚═════╝ ╚═╝  ╚═╝ ╚═════╝╚══════╝╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝"];
    let palette = [Color::Red, Color::Yellow, Color::Green, Color::Cyan, Color::Blue, Color::Magenta];
    let r = frame.area(); let (x, y, mw, mh) = startup_picker_box(app, r.width, r.height);
    let area = ratatui::layout::Rect::new(r.x + x, r.y + y, mw, mh); frame.render_widget(Clear, area);
    let block = Block::default().title_bottom(Line::from(" [Entrée] Ouvrir | [Échap] Dernier projet ").alignment(Alignment::Center)).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active());
    let inner = block.inner(area); frame.render_widget(block, area);
    let chunks = ratatui::layout::Layout::default().direction(ratatui::layout::Direction::Vertical).constraints([ratatui::layout::Constraint::Length(6), ratatui::layout::Constraint::Length(1), ratatui::layout::Constraint::Min(1)]).split(inner);
    let art_lines: Vec<Line> = if mw >= 81 {
        ART.iter().enumerate().map(|(yy, row)| Line::from(row.chars().enumerate().map(|(xx, c)| Span::styled(c.to_string(), Style::default().fg(palette[(xx / 8 + yy + app.tick / 6) % 6]))).collect::<Vec<_>>())).collect()
    } else {
        vec![Line::from(""), Line::from(""), Line::from(Span::styled("S O U R C E R E R", Style::default().fg(palette[(app.tick / 6) % 6]).add_modifier(Modifier::BOLD)))]
    };
    frame.render_widget(Paragraph::new(art_lines).alignment(Alignment::Center), chunks[0]);
    frame.render_widget(Paragraph::new(Span::styled("─".repeat(inner.width as usize), Theme::border_inactive())), chunks[1]);
    let items: Vec<ListItem> = app.projects_cache.iter().map(|(n, d)| ListItem::new(Line::from(Span::styled(format!("{} {}", if *d == app.root_dir { "●" } else { " " }, n), Theme::tree_file())).alignment(Alignment::Center))).collect();
    let mut ls = ListState::default(); ls.select(Some(cursor));
    frame.render_stateful_widget(List::new(items).highlight_style(Theme::tree_selected()), chunks[2], &mut ls);
}
pub fn render_export_popup(frame: &mut Frame, app: &App) {
    let area = crate::ui::modal_area(frame, 66, 74);
    let items: Vec<ListItem> = app.nodes.iter().map(|n| {
        let chk = if app.is_node_checked(n) { "[x] " } else { "[ ] " };
        let st = if n.is_dir { Theme::tree_dir() } else if n.name.starts_with("main.") { Theme::tree_file().add_modifier(Modifier::BOLD) } else { Theme::tree_file() };
        let label = if n.is_dir { format!("{}/", n.name) } else { n.name.clone() };
        ListItem::new(Line::from(vec![Span::styled(chk, if app.is_node_checked(n) { Theme::border_active() } else { Theme::line_number() }), Span::styled(&n.prefix, Theme::line_number()), Span::styled(label, st)]))
    }).collect();
    let mut ls = ListState::default(); if !app.nodes.is_empty() { ls.select(Some(app.export_cursor)); }
    let title = format!(" Source > Text ({} fichier(s)) — [Espace] Cocher | [Ctrl+A] Tout | [c] RAM | [Entrée] Disque ", app.checked_files.len());
    let d_chk = if app.include_directives { "[x]" } else { "[ ]" };
    let d_st = if app.include_directives { Theme::ok() } else { Theme::line_number() };
    let bottom = Line::from(Span::styled(format!(" [D] {d_chk} Joindre {} ", app.projects_dir.join("AGENTS.md").display()), d_st)).alignment(Alignment::Center);
    frame.render_stateful_widget(List::new(items).block(Block::default().title(title).title_bottom(bottom).borders(Borders::ALL).border_style(Theme::border_active())).highlight_style(Theme::tree_selected()), area, &mut ls);
}
pub fn archive_popup_box(app: &App, w: u16, h: u16) -> (u16, u16, u16, u16, u16) { let lh = app.archive_list.len().min(7) as u16; let ex = if app.archive_list.is_empty() { 0 } else { lh + 2 };
    let (mw, mh) = (76u16.min(w.saturating_sub(4)), (9 + ex).min(h.saturating_sub(2))); ((w.saturating_sub(mw)) / 2, (h.saturating_sub(mh)) / 2, mw, mh, lh) }
pub fn render_archive_popup(frame: &mut Frame, app: &App, ts: &str, proj: &str, suffix: &str, cursor: usize, ext: &str) {
    let r = frame.area();
    let (x, y, w, h, list_h) = archive_popup_box(app, r.width, r.height);
    let area = ratatui::layout::Rect::new(r.x + x, r.y + y, w, h);
    frame.render_widget(Clear, area);
    let chars: Vec<char> = suffix.chars().collect();
    let pos = cursor.min(chars.len());
    let (before, after): (String, String) = (chars[..pos].iter().collect(), chars[pos..].iter().collect());
    let lvl = match app.archive_lvl {
        0 => "Faible", 1 => "Moyen", _ => "Max"
    };
    let footer = if app.archive_rx.is_some() {
        Line::from(Span::styled(format!(" {} Compression en cours... ", SPINNER[app.tick % SPINNER.len()]), Theme::tree_selected())).alignment(Alignment::Center)
    } else {
        let b_st = |i: usize| if i == 1 && app.archive_list.is_empty() {
            Theme::inactive()
        } else if app.archive_btn == i {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        };
        Line::from(vec![Span::styled(" [ ✓ Créer l'archive ] ", b_st(0)), Span::raw("  "), Span::styled(if let Some(t0) = app.restore_hold {
            let pct = ((t0.elapsed().as_secs_f64() / 2.0) * 100.0).min(100.0) as usize;
            let f = pct * 8 / 100;
            format!(" [ ↺ {}{} {:>3}% ] ", "█".repeat(f), "░".repeat(8 - f), pct)
        } else {
            " [ ↺ Restaurer ] ".into()
        }, if app.restore_hold.is_some() {
            Theme::warn()
        } else {
            b_st(1)
        }), Span::raw("  "), Span::styled(" [ ✗ Annuler ] ", b_st(2))]).alignment(Alignment::Center)
    };
        let mut lines = vec![Line::from(""),
        Line::from(vec![Span::styled("   Dossier  │  ", Theme::line_number()), Span::styled(app.archive_dir.display().to_string(), Theme::code_text())]),
        Line::from(vec![Span::styled("   Format   │  ", Theme::line_number()), Span::styled(format!("{ext}  (compression : {lvl})"), Theme::tree_file())]),
                        Line::from(vec![Span::styled("   Fichier  │  ", Theme::line_number()), Span::styled(format!("{proj}_{ts}"), Theme::tree_file()), Span::styled(if before.is_empty() && after.is_empty() {
        "█".into()
    } else {
        format!("_{before}█{after}")
    }, Theme::tree_selected()), Span::styled(format!(".{ext}"), Theme::tree_dir())]), Line::from(""), footer];
    if !app.archive_list.is_empty() {
        lines.push(Line::from(Span::styled(format!("  ── Archives ({}) : du plus vieux au plus jeune ────────────", app.archive_list.len()), Theme::border_inactive())));
        let vis = list_h as usize;
        let skip = app.archive_cursor.saturating_sub(vis.saturating_sub(1));
        for (idx, (name, _, sz, dt)) in app.archive_list.iter().enumerate().skip(skip).take(vis) {
            let sel = idx == app.archive_cursor;
            let st = if sel {
                Theme::tree_selected()
            } else {
                Theme::tree_file()
            };
            let info = format!(" {} ({}) — {dt}", name, App::fmt_size(*sz));
            let pad = (w as usize).saturating_sub(info.chars().count() + 8);
            let locked = idx + 3 >= app.archive_list.len();
            let badge = if locked {
                Span::styled(" [🔒]", Theme::inactive())
            } else {
                Span::styled(" [✗] ", Theme::err())
            };
            lines.push(Line::from(vec![Span::styled(if sel {
                " ▶"
            } else {
                "  "
            }, st), Span::styled(format!("{info}{:<pad$}", ""), st), badge]));
        }
    } frame.render_widget(Paragraph::new(lines).block(crate::ui::modal_block(Span::styled(" 📦 Archivage — [↑/↓] Sélection ", Theme::border_active()), Theme::border_active(), true)), area);
}
pub fn render_dir_picker(frame: &mut Frame, dir: &std::path::Path, items: &[(String, std::path::PathBuf)], cursor: usize) {
    let area = crate::ui::modal_area(frame, 64, 68);
    let list: Vec<ListItem> = items.iter().map(|(n, _)| ListItem::new(Line::from(vec![Span::styled(" 📁 ", Theme::tree_dir()), Span::styled(n, Theme::tree_file())]))).collect();
    let mut ls = ListState::default();
    if !items.is_empty() {
        ls.select(Some(cursor));
    } let title = format!(" Dossier : {} — [→/Entrée] Ouvrir | [Espace] Choisir ici | [Esc] Annuler ", dir.display());
    frame.render_stateful_widget(List::new(list).block(crate::ui::modal_block(title, Theme::border_active(), false)).highlight_style(Theme::tree_selected()), area, &mut ls);
}
fn render_two_col_modal(frame: &mut Frame, pct: (u16, u16), left_w: u16, title: &str, active_left: bool, items: Vec<ListItem>) -> ratatui::layout::Rect {
    let area = centered_rect(pct.0, pct.1, frame.area()); frame.render_widget(Clear, area);
    let cols = ratatui::layout::Layout::default().direction(ratatui::layout::Direction::Horizontal).constraints([ratatui::layout::Constraint::Length(left_w), ratatui::layout::Constraint::Min(30)]).split(area);
    let b_st = if active_left { Theme::border_active() } else { Theme::border_inactive() };
    frame.render_widget(List::new(items).block(crate::ui::modal_block(title, b_st, true)), cols[0]);
    cols[1]
}
pub fn render_config_popup(frame: &mut Frame, app: &App, cat: usize, row: usize) {
    let cats = ["Cloche", "Archivage", "Dossiers", "Cargo", "GitHub"];
    let left_items: Vec<ListItem> = cats.iter().enumerate().map(|(i, &c)| ListItem::new(Line::from(Span::styled(format!(" {:<15}", c), if i == cat {
        Theme::tree_selected()
    } else {
        Theme::tree_file()
    })))).collect();
    let r_col = render_two_col_modal(frame, (74, 46), 18, " ⚙ Config ", true, left_items);
    let mut right = vec![Line::from("")];
    let short_p = |path: &std::path::Path| {
        let max_d = r_col.width.saturating_sub(30) as usize;
        let s = path.display().to_string();
        if s.chars().count() > max_d {
            format!("…{}", s.chars().rev().take(max_d.saturating_sub(1)).collect::<String>().chars().rev().collect::<String>())
        } else {
            s
        }
    };
    let radio = |on: bool, lbl: &str| {
        let dot = if on {
            "●"
        } else {
            " "
        };
        Span::styled(format!(" ({dot}) {lbl} "), if on {
            Theme::border_active().add_modifier(Modifier::BOLD)
        } else {
            Theme::inactive()
        })
    };
    if cat == 0 {
        for (i, &m) in App::sound_modes().iter().enumerate() {
            let on = i == app.sound_mode as usize;
            let mk = if on {
                "●"
            } else {
                " "
            };
            let st = if row == i {
                Theme::tree_selected()
            } else if on {
                Theme::border_active().add_modifier(Modifier::BOLD)
            } else {
                Theme::inactive()
            };
            right.push(Line::from(Span::styled(format!("  [{mk}] {m} "), st)));
        }
    } else if cat == 1 {
        let r_st = |i: usize| if row == i {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        };
        right.push(Line::from(vec![Span::styled("  Format      : ", r_st(0)), radio(app.archive_fmt == "7z", "7z"), radio(app.archive_fmt == "zip", "Zip")]));
        right.push(Line::from(vec![Span::styled("  Compression : ", r_st(1)), radio(app.archive_lvl == 0, "Faible"), radio(app.archive_lvl == 1, "Moyen"), radio(app.archive_lvl == 2, "Max")]));
    } else if cat == 2 {
        right.push(Line::from(vec![Span::styled(format!("  📁 Projets  : {}  ", short_p(&app.projects_dir)), if row == 0 {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 0 {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        })]));
        right.push(Line::from(vec![Span::styled(format!("  📁 Archives : {}  ", short_p(&app.archive_dir)), if row == 1 {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 1 {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        })]));
        right.push(Line::from(vec![Span::styled(format!("  📁 Export   : {}  ", short_p(&app.export_dir)), if row == 2 {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 2 {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        })]));
    } else if cat == 3 {
        for (i, lbl) in ["Check ", "Clippy", "Build ", "Test  "].iter().enumerate() {
            let v = app.cargo_verbose[i];
            let r_st = if row == i {
                Theme::tree_selected()
            } else {
                Theme::tree_file()
            };
            right.push(Line::from(vec![Span::styled(format!("  {lbl} : "), r_st), radio(v == 0, "Off"), radio(v == 1, "-v"), radio(v == 2, "-vv")]));
        }
    } else {
        let u_disp = if let Some((ref t, c)) = app.config_gh_edit {
            let ch: Vec<char> = t.chars().collect();
            let p = c.min(ch.len());
            format!(" {}█{} ", ch[..p].iter().collect::<String>(), ch[p..].iter().collect::<String>())
        } else if app.github_user.is_empty() {
            " (Entrée ou Clic pour saisir) ".into()
        } else {
            format!(" {} ", app.github_user)
        };
        let u_pv = if app.github_user.is_empty() {
            "<utilisateur>".into()
        } else {
            app.github_user.clone()
        };
        right.push(Line::from(vec![Span::styled("  Utilisateur : ", Theme::tree_dir()), Span::styled(u_disp, if app.config_gh_edit.is_some() || row == 0 {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        })]));
        right.push(Line::from(""));
        right.push(Line::from(vec![Span::styled("  URL projet  : ", Theme::line_number()), Span::styled(format!("https://github.com/{u_pv}/{}.git", app.project_bin_name()), Theme::code_text())]));
    } let r_title = match cat {
        0 => " Notifications sonores ", 1 => " Paramètres d'archivage ", 2 => " Répertoires du workspace ", 3 => " Paramètres Cargo ", _ => " Compte GitHub "
    };
    frame.render_widget(Paragraph::new(right).block(crate::ui::modal_block(r_title, Theme::border_active(), true)), r_col);
}
pub struct CommitView {
    pub lines: Vec<Line<'static>>,
    pub row_map: Vec<(usize, bool)>,
    pub btn_y_offset: u16,
}

pub fn build_commit_view(app: &App, r_col_w: u16, pane_h: u16) -> CommitView {
    let total_c = app.saved_commits.len();
    let rw = r_col_w.saturating_sub(13).max(12) as usize;
    let mut all_lines: Vec<Line<'static>> = Vec::new();
    let mut all_map: Vec<(usize, bool)> = Vec::new();

    for (disp_idx, m) in app.saved_commits.iter().rev().enumerate() {
        let idx = total_c - 1 - disp_idx;
        let head = format!("  {:02}  ", disp_idx + 1);
        let h_st = Theme::border_active().add_modifier(Modifier::BOLD);
        let p_st = Theme::tree_file();
        let m_chars: Vec<char> = crate::ui::clean_display_line(m).chars().collect();
        let l1: String = m_chars.iter().take(rw).collect();
        all_lines.push(Line::from(vec![
            Span::styled(head, h_st),
            Span::styled(format!("{:<w$}", l1, w = rw), p_st),
            Span::styled(" [✗]", Theme::err()),
        ]));
        all_map.push((idx, true));
        if m_chars.len() > rw {
            let rem = m_chars.len() - rw;
            let l2: String = if rem > rw { format!("{}…", m_chars[rw..rw + rw.saturating_sub(1)].iter().collect::<String>()) } else { m_chars[rw..].iter().collect() };
            all_lines.push(Line::from(vec![
                Span::styled("      ", h_st),
                Span::styled(format!("{:<w$}", l2, w = rw), p_st),
                Span::styled("    ", p_st),
            ]));
            all_map.push((idx, false));
        }
    }
    if all_lines.is_empty() {
        all_lines.push(Line::from(Span::styled("  Aucun commit préparé — [n] pour créer ou F5 + Entrée.", Theme::line_number())));
    }
    let view_h = pane_h.saturating_sub(2) as usize;
    let skip = app.commit_scroll.min(all_lines.len().saturating_sub(view_h));
    CommitView {
        lines: all_lines.into_iter().skip(skip).take(view_h).collect(),
        row_map: all_map.into_iter().skip(skip).take(view_h).collect(),
        btn_y_offset: pane_h.saturating_sub(1),
    }
}
pub fn render_git_dialog(frame: &mut Frame, app: &App, tab: GitTab, editing: bool, text: &str, cursor: usize) {
    let is_repo = app.git_is_repo_cache;
    let left: Vec<ListItem> = GitTab::ALL.iter().map(|&t| {
        let st = if !t.enabled(is_repo) { Theme::inactive() } else if t == tab { Theme::tree_selected() } else if t == GitTab::Guide { Theme::tree_dir() } else { Theme::tree_file() };
        ListItem::new(Line::from(Span::styled(format!(" {:<20}", t.label()), st)))
    }).collect();
    let r_col = render_two_col_modal(frame, (84, 66), 23, " 🐙 GitHub ", !app.git_right_focus, left);
    if tab == GitTab::Guide {
            let guide = vec![Line::from(""),
            Line::from(vec![Span::styled("  1. Initialiser (init) : ", Theme::tree_dir()), Span::styled("Active Git dans ce projet (1 seule fois).", Theme::tree_file())]),
            Line::from(vec![Span::styled("  2. Compte GitHub      : ", Theme::tree_dir()), Span::styled("Configure ton pseudo dans Config (Alt+C > GitHub).", Theme::tree_file())]),
            Line::from(vec![Span::styled("  3. Commit (sauvegarde): ", Theme::tree_dir()), Span::styled("Enregistre ton code localement avec un message.", Theme::tree_file())]),
            Line::from(vec![Span::styled("  4. Push (envoyer)     : ", Theme::tree_dir()), Span::styled("Envoie tes commits en ligne sur GitHub.", Theme::tree_file())]),
            Line::from(vec![Span::styled("  5. Pull (récupérer)   : ", Theme::tree_dir()), Span::styled("Télécharge les changements depuis GitHub.", Theme::tree_file())]),
            Line::from(""),
        Line::from(Span::styled("  Astuce : Ensuite au quotidien, fais juste 3 (Commit) puis 4 (Push).", Theme::border_active()))];
        frame.render_widget(Paragraph::new(guide).wrap(ratatui::widgets::Wrap { trim: true }).block(crate::ui::modal_block(" 📖 Guide pas-à-pas GitHub ", Theme::border_active(), true)), r_col); return;
    }
    let r_panes = ratatui::layout::Layout::default().direction(ratatui::layout::Direction::Vertical).constraints([ratatui::layout::Constraint::Min(8), ratatui::layout::Constraint::Length(6)]).split(r_col);
    let b_st = if app.git_right_focus { Theme::border_active() } else { Theme::border_inactive() };
    if tab == GitTab::Status {
        if let Some((ref branch, ref rows, s_col, desc)) = app.git_status_data {
            let arrow = if desc { "▼" } else { "▲" };
            let h_lbl = |i: usize, n: &str| if s_col == i { format!("{n} {arrow}") } else { n.into() };
            let header = ratatui::widgets::Row::new([h_lbl(0, "Add"), h_lbl(1, "Nom"), h_lbl(2, "Ext."), h_lbl(3, "Statut")]).style(Theme::tree_dir().add_modifier(Modifier::BOLD)).bottom_margin(1);
            let vis_h = r_panes[0].height.saturating_sub(4) as usize;
            let skip = app.git_status_scroll.min(rows.len().saturating_sub(vis_h));
            let t_rows: Vec<ratatui::widgets::Row> = rows.iter().enumerate().skip(skip).take(vis_h).map(|(idx, (ord, name, ext, st, raw_p, ign))| {
                let sel = app.git_right_focus && idx == app.git_stage_cursor;
                let chk = if *ign { " ⊘ " } else if app.git_staged_set.contains(raw_p) { "[x]" } else { "[ ]" };
                let st_sty = if *ign { Theme::inactive() } else { match ord { 0 | 1 => ratatui::style::Style::default().fg(ratatui::style::Color::Cyan).add_modifier(Modifier::BOLD),
                    2 | 3 => ratatui::style::Style::default().fg(ratatui::style::Color::Blue), 4 => ratatui::style::Style::default().fg(ratatui::style::Color::Magenta), _ => Theme::code_text() } };
                let row_st = if sel { Theme::tree_selected() } else if *ign { Theme::inactive() } else { Theme::tree_file() };
                ratatui::widgets::Row::new([ratatui::widgets::Cell::from(chk).style(if sel {
                    row_st
                } else {
                    st_sty
                }), ratatui::widgets::Cell::from(name.clone()).style(row_st), ratatui::widgets::Cell::from(ext.clone()).style(if sel {
                    row_st
                } else if *ign {
                    Theme::inactive()
                } else {
                    ratatui::style::Style::default().fg(ratatui::style::Color::Cyan)
                }), ratatui::widgets::Cell::from(st.clone()).style(if sel {
                    row_st
                } else {
                    st_sty
                })])
            }).collect();
            let tot_act = rows.iter().filter(|r| !r.5).count();
            let title = format!(" Statut ({branch}) — {}/{tot_act} cochés • [Espace/Clic] Add • [a] Tout ", app.git_staged_set.len());
            let tbl = ratatui::widgets::Table::new(t_rows, [ratatui::layout::Constraint::Percentage(12), ratatui::layout::Constraint::Percentage(48), ratatui::layout::Constraint::Percentage(14),
                ratatui::layout::Constraint::Percentage(26)]).header(header).block(crate::ui::modal_block(title, b_st, true));
            frame.render_widget(tbl, r_panes[0]);
            frame.render_widget(Paragraph::new(Line::from(Span::styled("Statut & Add : cochez [x] les fichiers à inclure dans le prochain commit (les fichiers ⊘ sont ignorés par .gitignore).",
                Theme::code_text()))).wrap(ratatui::widgets::Wrap { trim: true }).block(crate::ui::modal_block(Span::styled(" Explication ", Theme::border_inactive()), Theme::border_inactive(), true)), r_panes[1]);
            return;
        }
    }
    let hold_btn = |target: GitTab, idle: &str, active_st: ratatui::style::Style| -> Span<'static> {
        if let Some((ht, t0)) = app.git_hold {
            if ht == target {
                return hold_span(t0);
            }
        }
        Span::styled(idle.to_string(), active_st)
    };
    let mut top = vec![Line::from(""), Line::from(vec![Span::styled("  Dépôt : ", Theme::line_number()), Span::styled(app.git_remote_cache.clone(), Theme::code_text())]), Line::from("")];
    if editing && tab == GitTab::Commit { render_text_editor_popup(frame, format!(" ✏ Éditeur de Commit (#{}) ", app.commit_cursor + 1), text, cursor); return; }
    else if tab == GitTab::Commit {
        let total_c = app.saved_commits.len();
        let cv = build_commit_view(app, r_panes[0].width, r_panes[0].height);
        let c_btn = if let Some((_, t0)) = app.git_hold {
            hold_span(t0)
        } else {
            let lbl = format!(" [  git commit ({} fichier(s))  ] ", app.git_staged_set.len());
            Span::styled(lbl, if total_c == 0 || app.git_staged_set.is_empty() { Theme::inactive() } else { Theme::tree_selected() })
        };
        let c_title = format!(" Commits ({}/{}) — [Maintenir Espace/Clic 2s] Commit | [→/←] Déplier | [c] commit.txt | [n] Résumé ", if total_c == 0 { 0 } else { total_c - app.commit_cursor }, total_c);
        let copy_btn = Span::styled(" [c] Copier commit.txt ", if total_c == 0 { Theme::inactive() } else { Theme::tree_dir() });
        let blk = Block::default().title(c_title).title_bottom(Line::from(vec![copy_btn, Span::raw("  "), c_btn]).alignment(Alignment::Center)).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(b_st);
        frame.render_widget(Paragraph::new(cv.lines).block(blk), r_panes[0]);
        let expl = "Commit (git add + commit) : sélectionne un message préparé, puis maintiens Espace ou Clic 2s sur le bouton en bas pour valider.";
        render_expl(frame, expl, r_panes[1]);
        return;
    } else if tab == GitTab::Log {
        if app.git_log_cache.is_empty() { top.push(Line::from(Span::styled("  (Aucun commit enregistré pour le moment)", Theme::line_number()))); }
        else {
            let vis = r_panes[0].height.saturating_sub(5) as usize;
            let skip = app.git_log_scroll.min(app.git_log_cache.len().saturating_sub(vis));
            for (online, h, dt, msg) in app.git_log_cache.iter().skip(skip).take(vis) {
                let (badge, b_col) = if *online { ("[✓ GitHub]", ratatui::style::Style::default().fg(ratatui::style::Color::Cyan).add_modifier(Modifier::BOLD)) } else { ("[↑ Local ]", ratatui::style::Style::default().fg(ratatui::style::Color::Blue)) };
                top.push(Line::from(vec![Span::styled(format!("  {badge} "), b_col), Span::styled(format!("{h} "), Theme::tree_dir()), Span::styled(format!("({dt}) "), Theme::line_number()), Span::styled(msg.clone(), Theme::tree_file())]));
            }
        }
    } else if tab == GitTab::Push {
        let (br, pending) = crate::git::preview_push(&app.root_dir);
        top.push(Line::from(vec![Span::styled("  Branche : ", Theme::line_number()), Span::styled(format!("{br}  →  origin/{br}"), Theme::tree_dir())]));
        if let Some(msg) = app.saved_commits.first() {
            top.push(Line::from(vec![Span::styled("  Commit  : ", Theme::ok()), Span::styled(msg.clone(), Theme::tree_file())]));
            top.push(Line::from(vec![Span::styled("  Pipeline: ", Theme::line_number()), Span::styled("git add -A  →  git commit  →  git push", Theme::code_text())]));
        } else {
            top.push(Line::from(vec![Span::styled("  Commande: ", Theme::line_number()), Span::styled("git push -u origin HEAD", Theme::code_text())]));
        }
        top.push(Line::from(""));
        top.push(Line::from(Span::styled(format!("  Commits à envoyer ({}) :", pending.len()), Theme::border_active())));
        if pending.is_empty() { top.push(Line::from(Span::styled("    (Aucun commit en attente ou dépôt distant vierge)", Theme::line_number()))); }
        else { for c in pending.iter().take(5) { top.push(Line::from(vec![Span::styled("    ↑ ", Theme::ok()), Span::styled(c.clone(), Theme::tree_file())])); } }
        top.push(Line::from(""));
        top.push(Line::from(vec![Span::raw("  "), hold_btn(GitTab::Push, "[ ▶ Maintenir 2s : Envoyer sur GitHub (push) ]", Theme::tree_selected())]));
    } else { top.push(Line::from(Span::styled("  [ ▶ Exécuter cette action ]  ", Theme::tree_selected()))); }
    frame.render_widget(Paragraph::new(top).wrap(ratatui::widgets::Wrap { trim: true }).block(crate::ui::modal_block(" Action ", b_st, true)), r_panes[0]);
    let expl = match tab {
        GitTab::Init => "Initialiser (git init) : transforme ce dossier en dépôt Git local (branche main) et crée un .gitignore pour exclure /target.",
        GitTab::Status => "Statut (git status) : liste tous les fichiers modifiés, ajoutés ou supprimés depuis votre dernier commit.",
        GitTab::Commit => "Commit (git add + commit) : fige un point de sauvegarde local de tout votre code avec un message descriptif.",
        GitTab::Push => "Push (git push) : envoie vos commits locaux en ligne sur GitHub pour sauvegarder ou partager votre travail.",
        GitTab::Pull => "Pull (git pull) : télécharge et applique les dernières modifications présentes sur votre dépôt GitHub.",
        GitTab::Log => "Historique (git log) : affiche les commits enregistrés et indique s'ils sont déjà envoyés sur GitHub.",
        GitTab::Guide => ""
    };
    render_expl(frame, expl, r_panes[1]);
}

pub fn render_destroy_project_popup(frame: &mut Frame, app: &App, text: &str, cursor: usize) {
    let area = crate::ui::modal_area(frame, 62, 42);
    let (b, cur_ch, a) = super::cursor_spans(text, cursor);
    let ready = text.trim() == "YES";
    let lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled("Détruire définitivement le projet : ", Theme::tree_file()), Span::styled(app.root_name().unwrap_or_else(|| app.project_bin_name()), Theme::err())]),
        Line::from(Span::styled(app.root_dir.display().to_string(), Theme::line_number())),
        Line::from(""),
        Line::from(vec![Span::styled("Tapez ", Theme::tree_file()), Span::styled("YES", Theme::warn()), Span::styled(" en majuscules pour confirmer :", Theme::tree_file())]),
        Line::from(""),
        Line::from(vec![Span::styled(" > ", Theme::err()), Span::styled(b, Theme::tree_file()), Span::styled(cur_ch, Theme::tree_selected()), Span::styled(a, Theme::tree_file())]),
        Line::from(""),
        Line::from(vec![Span::styled("[Entrée] Détruire", if ready { Theme::err() } else { Theme::inactive() }), Span::styled("   |   ", Theme::line_number()), Span::styled("[Esc] Annuler", Theme::tree_dir())]),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" 💥 Destruction irréversible ", Theme::err()), Theme::err(), true)), area);
}

pub fn render_makepkg_popup(frame: &mut Frame, cursor: usize) {
    let r = frame.area();
    let (w, h) = (44u16.min(r.width.saturating_sub(4)), 12u16.min(r.height.saturating_sub(2)));
    let area = ratatui::layout::Rect::new(r.x + (r.width.saturating_sub(w)) / 2, r.y + (r.height.saturating_sub(h)) / 2, w, h);
    frame.render_widget(Clear, area);
    let opts = [("1", "Generic (x86-64)"), ("2", "v3 (AVX2)"), ("3", "Natif (CPU local)"), ("4", "SUPER (natif + LTO)"), ("5", "BOLT (SUPER + bolt)"), ("6", "Installer .desktop")];
    let mut lines = vec![Line::from("")];
    for (i, (k, l)) in opts.iter().enumerate() {
        let a = i == cursor;
        lines.push(Line::from(vec![Span::styled(format!("{}[{k}] ", if a {
            "  ▶ "
        } else {
            "    "
        }), if a {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        }), Span::styled(*l, if a {
            Theme::tree_selected()
        } else {
            Theme::tree_file()
        })]));
    } lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("  [Entrée/Clic] Lancer • [Esc] Fermer", Theme::line_number())));
    frame.render_widget(Paragraph::new(lines).block(crate::ui::modal_block(Span::styled(" 📦 Package Arch (RAM) ", Theme::border_active()), Theme::border_active(), true)), area);
}
