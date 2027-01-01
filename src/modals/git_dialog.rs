//! Rendu de la modale GitHub, onglets et commit.
use super::config_popup::render_two_col_modal;
use super::project_ops::render_expl;
use super::CommitView;
use super::render_text_editor_popup;
use crate::app::App;
use crate::git::GitTab;
use crate::theme::Theme;
use ratatui::layout::Alignment;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, ListItem, Paragraph};
use ratatui::Frame;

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
        let st = if !t.enabled(is_repo) { Theme::inactive() } else if t == tab { Theme::sel_hover() } else if t == GitTab::Guide { Theme::tree_dir() } else { Theme::tree_file() };
        ListItem::new(Line::from(Span::styled(format!(" {:<20}", t.label()), st)))
    }).collect();
    let r_col = render_two_col_modal(frame, crate::ui::GIT_PCT, 23, " 🐙 GitHub ", !app.git_right_focus, left);
    if tab == GitTab::Workflows {
        let configured = &app.wf_configured_cache;
        let mut lines = vec![Line::from("")];
        if configured.is_empty() && app.wf_checked.is_empty() && app.wf_formats.is_empty() {
            lines.push(Line::from(Span::styled("  ⚠ Aucun workflow configuré", Theme::err())));
            } else {
            lines.push(Line::from(Span::styled(format!("  ✓ Workflow configuré : {}", if configured.is_empty() {
            "release.yml".to_string() } else {
            configured.join(", ") }), Theme::border_active())));
            }
        let (possible, present) = app.wf_lists(); let cw = ((r_col.width as usize).saturating_sub(6) / 3).max(14);
lines.push(Line::from("")); lines.push(Line::from(vec![Span::styled(format!("  {:<cw$}", "Builds possibles"), Theme::tree_dir()), Span::styled(format!("{:<cw$}", "Builds présents"), Theme::tree_dir()), Span::styled("Formats", Theme::tree_dir())]));
        let fmts = [("zip", "Archive .zip"),
            ("tar", "Archive .tar.zst"),
            ("arch", "Install Arch")];
        for i in 0..possible.len().max(present.len()).max(3) {
            let cell = |list: &Vec<(String, String, String, String, String)>,
                        active: bool| match list.get(i) {
                Some((name, _, _, _, _)) => {
                    let sel = active && app.git_right_focus && i == app.wf_cursor;
                    let mark = if sel { "▶ " } else { "  " };
                    let txt = format!("{mark}{}",
                        name.chars().take(cw.saturating_sub(3)).collect::<String>());
                    (txt, if sel { Theme::sel_hover() }
                        else { Theme::tree_file() })
                }
                None => (String::new(), Theme::tree_file()),
            };
            let (lt, ls) = cell(&possible, app.wf_col == 0);
            let (rt, rs) = cell(&present, app.wf_col == 1);
            let (ft, fs) = match fmts.get(i) {
                Some((id, label)) => {
                    let sel = app.wf_col == 2 && app.git_right_focus
                        && i == app.wf_cursor;
                    let mark = if sel { "▶ " } else { "  " };
                    let check = if app.wf_formats.contains(*id) {
                        "[x] " } else { "[ ] " };
                    (format!("{mark}{check}{label}"),
                        if sel { Theme::sel_hover() }
                        else { Theme::tree_file() })
                }
                None => (String::new(), Theme::tree_file()),
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {lt:<cw$}"), ls),
                Span::styled(format!("{rt:<cw$}"), rs),
                Span::styled(ft, fs),
            ]));
        }
if possible.is_empty() && present.is_empty() { lines.push(Line::from(Span::styled("  Aucun build", Theme::line_number()))); }
lines.push(Line::from("")); lines.push(Line::from(Span::styled(format!("  {}", "─".repeat(40)), Theme::line_number()))); lines.push(Line::from(""));
        lines.push(Line::from(Span::styled("  Détail du build sélectionné", Theme::tree_dir())));
let (possible, present) = app.wf_lists(); match if app.wf_col == 1 { present.get(app.wf_cursor) } else { possible.get(app.wf_cursor) } {
    Some((name, cmd, desc, wf, deps)) => {
        lines.push(Line::from(vec![Span::styled(format!("  {name}"), Theme::tree_selected()), Span::styled(if desc.is_empty() { String::new() } else { format!(" — {desc}") }, Theme::line_number())]));
        lines.push(Line::from(Span::styled(format!("  Commande locale : {cmd}"), Theme::tree_file())));
        lines.push(Line::from(Span::styled(format!("  Dépendances CI : {}", if deps.is_empty() { "aucune" } else { deps.as_str() }), Theme::tree_file())));
        lines.push(Line::from(Span::styled(format!("  Workflow associé : {}", if wf.is_empty() { "aucun (build.md)" } else { wf.as_str() }), Theme::tree_file())));
        lines.push(Line::from(Span::styled(if app.wf_checked.contains(name) { "  ✓ Étape ajoutée à release.yml, exécutée en bash sur GitHub" } else { "  ✗ Absent de release.yml, build local uniquement" }, if app.wf_checked.contains(name) { Theme::border_active() } else { Theme::line_number() })));
    }
    None => lines.push(Line::from(Span::styled("  Aucun build à détailler", Theme::line_number()))),
}
        frame.render_widget(Paragraph::new(lines)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .block(crate::ui::modal_block(
                " ⚙ Workflows GitHub ", if app.git_right_focus { Theme::border_active() } else { Theme::border_inactive() }, true)), r_col);
        return;
    }
    if tab == GitTab::Guide {
            let guide = vec![Line::from(""),
            Line::from(vec![Span::styled("  1. Initialiser (init) : ", Theme::tree_dir()), Span::styled("Active Git dans ce projet (1 seule fois).", Theme::tree_file())]),
            Line::from(vec![Span::styled("  2. Compte GitHub      : ", Theme::tree_dir()), Span::styled("Configure ton pseudo dans Config (Alt+C > GitHub).", Theme::tree_file())]),
            Line::from(vec![Span::styled("  3. Commit (sauvegarde): ", Theme::tree_dir()), Span::styled("Enregistre ton code localement avec un message.", Theme::tree_file())]),
            Line::from(vec![Span::styled("  4. Push (envoyer)     : ", Theme::tree_dir()), Span::styled("Envoie tes commits en ligne sur GitHub.", Theme::tree_file())]),
            Line::from(vec![Span::styled("  5. Pull (récupérer)   : ", Theme::tree_dir()), Span::styled("Télécharge les changements depuis GitHub.", Theme::tree_file())]),
            Line::from(""),
        Line::from(Span::styled("  Astuce : Ensuite au quotidien, fais juste 3 (Commit) puis 4 (Push).", Theme::border_active()))];
        frame.render_widget(Paragraph::new(guide)
            .wrap(ratatui::widgets::Wrap { trim: true })
            .block(crate::ui::modal_block(
                " 📖 Guide pas-à-pas GitHub ", if app.git_right_focus { Theme::border_active() } else { Theme::border_inactive() }, true)), r_col);
        return;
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
                let row_st = if sel { Theme::sel_hover() } else if *ign { Theme::inactive() } else { Theme::tree_file() };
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
                let _ = t0; return Span::styled(idle.to_string(), Theme::warn());
            }
        }
        Span::styled(idle.to_string(), active_st)
    };
    let mut top = vec![Line::from(""), Line::from(vec![Span::styled("  Dépôt : ", Theme::line_number()), Span::styled(app.git_remote_cache.clone(), Theme::code_text())]), Line::from("")];
    if editing && tab == GitTab::Commit { render_text_editor_popup(frame, format!(" ✏ Éditeur de Commit (#{}) ", app.commit_cursor + 1), text, cursor); return; }
    else if tab == GitTab::Commit {
        let total_c = app.saved_commits.len();
        let cv = build_commit_view(app, r_panes[0].width, r_panes[0].height);
        let c_btn = if app.git_hold.is_some() {
            Span::styled(" [ Maintien en cours... ] ", Theme::warn())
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
            top.push(Line::from(Span::styled("  Aucun message en attente : push seul, sans nouveau commit", Theme::warn())));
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
        GitTab::Workflows => "Workflows (CI) : builds automatiques GitHub.",
            GitTab::Guide => ""
    };
    render_expl(frame, expl, r_panes[1]);
}

