//! Rendu picker demarrage, export, dossiers, destruction, makepkg.
//! Piege : startup_picker_box sert au rendu seul, souris coupee.
use crate::app::App;
use crate::theme::Theme;
use ratatui::layout::Alignment;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

pub(super) fn render_expl(frame: &mut Frame, expl: &str, area: ratatui::layout::Rect) { frame.render_widget(Paragraph::new(Line::from(Span::styled(expl.to_string(),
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
    frame.render_stateful_widget(List::new(items).highlight_style(Theme::sel_hover()), chunks[2], &mut ls);
}
pub fn render_export_popup(frame: &mut Frame, app: &App) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::EXPORT_PCT);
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
    frame.render_stateful_widget(List::new(items).block(Block::default().title(title).title_bottom(bottom).borders(Borders::ALL).border_style(Theme::border_active())).highlight_style(Theme::sel_hover()), area, &mut ls);
}
pub fn render_dir_picker(frame: &mut Frame, dir: &std::path::Path, items: &[(String, std::path::PathBuf)], cursor: usize) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::DIR_PICKER_PCT);
    let list: Vec<ListItem> = items.iter().map(|(n, _)| ListItem::new(Line::from(vec![Span::styled(" 📁 ", Theme::tree_dir()), Span::styled(n, Theme::tree_file())]))).collect();
    let mut ls = ListState::default();
    if !items.is_empty() {
        ls.select(Some(cursor));
    } let title = format!(" Dossier : {} — [→/Entrée] Ouvrir | [Espace] Choisir ici | [Esc] Annuler ", dir.display());
    frame.render_stateful_widget(List::new(list).block(crate::ui::modal_block(title, Theme::border_active(), false)).highlight_style(Theme::sel_hover()), area, &mut ls);
}
pub fn render_destroy_project_popup(frame: &mut Frame, app: &App, text: &str, cursor: usize) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::DESTROY_PCT);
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

pub fn render_new_project_popup(frame: &mut Frame, app: &App, text: &str, cursor: usize) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::DESTROY_PCT);
    let (b, cur_ch, a) = super::cursor_spans(text, cursor);
    let lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled("Créer un projet Cargo dans : ", Theme::tree_file()), Span::styled(app.projects_dir.display().to_string(), Theme::tree_dir())]),
        Line::from(""),
        Line::from(Span::styled("Nom du projet (lettres, chiffres, - et _) :", Theme::tree_file())),
        Line::from(""),
        Line::from(vec![Span::styled(" > ", Theme::border_active()), Span::styled(b, Theme::tree_file()), Span::styled(cur_ch, Theme::tree_selected()), Span::styled(a, Theme::tree_file())]),
        Line::from(""),
        Line::from(vec![Span::styled("[Entrée] Créer et ouvrir", Theme::border_active()), Span::styled("   |   ", Theme::line_number()), Span::styled("[Esc] Annuler", Theme::tree_dir())]),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" ✨ Nouveau projet ", Theme::border_active()), Theme::border_active(), true)), area);
}

pub fn render_makepkg_popup(frame: &mut Frame, cursor: usize, variants: &[(String, String, String, String, String)], workflow: &Option<(String, bool)>) {
    let r = frame.area();
    
    let area = crate::ui::centered_fixed(crate::ui::makepkg_size(variants), r);
    frame.render_widget(Clear, area);
    let opts = [("1", "Generic (x86-64)"), ("2", "v3 (AVX2)"), ("3", "Natif (CPU local)"), ("4", "SUPER (natif + LTO)"), ("5", "BOLT (SUPER + bolt)"), ("6", "Installer .desktop")];
    let block_w = opts.iter().map(|(_, l)| l.chars().count()).chain(variants.iter().map(|(n, _, _, _, _)| n.chars().count())).max().unwrap_or(0) + 9; let pad = ((area.width as usize).saturating_sub(block_w) / 2).max(2); let sel = format!("{}▶ ", " ".repeat(pad)); let unsel = " ".repeat(pad + 2);
    let fill = |label: &str| {
        let inner = (area.width as usize).saturating_sub(2);
        let txt = format!(" {label} ");
        let rem = inner.saturating_sub(txt.chars().count());
        let left = rem / 2;
        format!("{}{txt}{}", "─".repeat(left), "─".repeat(rem - left)) };
        let mut lines = vec![Line::from(Span::styled(fill("Builds de Sourcerer"), Theme::line_number())), Line::from("")];
    for (i, (k, l)) in opts.iter().enumerate() {
        let a = i == cursor;
        lines.push(Line::from(vec![Span::styled(format!("{}[{k}] ", if a { &sel } else { &unsel }), if a {
            Theme::sel_hover()
        } else {
            Theme::tree_dir()
        }), Span::styled(*l, if a {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        })]));
    }
    if !variants.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            fill("Build(s) du projet"), Theme::line_number())));
        lines.push(Line::from(""));
        for (i, (name, _, _, _, _)) in variants.iter().enumerate() {
            let idx = 6 + i;
            let a = idx == cursor;
            let sty = if a { Theme::sel_hover() }
                else { Theme::tree_dir() };
            let nsty = if a { Theme::sel_hover() }
                else { Theme::tree_file() };
            lines.push(Line::from(vec![
                Span::styled(format!("{}[{}] ",
                    if a { &sel } else { &unsel }, idx + 1), sty),
                Span::styled(name.clone(), nsty),
            ]));
        }
    }
    if let Some((label, _)) = workflow {
        let idx = 6 + variants.len();
        let a = idx == cursor;
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            fill("Workflows GitHub"), Theme::line_number())));
        lines.push(Line::from(""));
        let sty = if a { Theme::sel_hover() }
            else { Theme::tree_dir() };
        let nsty = if a { Theme::sel_hover() }
            else { Theme::tree_file() };
        lines.push(Line::from(vec![
            Span::styled(format!("{}[{}] ",
                if a { &sel } else { &unsel },
                if idx < 9 { idx + 1 } else { 0 }), sty),
            Span::styled(label.clone(), nsty),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(format!("  {}", "─".repeat((area.width as usize).saturating_sub(4))), Theme::line_number())));
    let info = if cursor < 6 {
        [
            "Paquet Arch genere par Sourcerer, x86-64 generique",
            "Paquet Arch genere, x86-64-v3 AVX2",
            "Paquet Arch genere, optimise pour ce CPU",
            "Paquet Arch genere, natif O3 et LTO",
            "Paquet Arch genere, SUPER plus optimisation BOLT",
            "Installe seulement le lanceur .desktop",
        ][cursor].to_string()
    } else if cursor == 6 + variants.len() {
        match workflow {
            Some((_, true)) =>
                "Déclenche le workflow GitHub release.yml".to_string(),
            _ => "Génère le workflow de base .github/workflows/release.yml"
                .to_string(),
        }
    } else if let Some((_, cmd, desc, wf, _)) = variants.get(cursor - 6) {
        let base = if desc.is_empty() { cmd.clone() } else { desc.clone() };
        if wf.is_empty() { base }
        else { format!("{base} · workflow {wf}") }
    } else {
        String::new()
    };
    lines.push(Line::from(Span::styled(format!("  {info}"), Theme::tree_md())));
    frame.render_widget(Paragraph::new(lines).block(crate::ui::modal_block(Span::styled(" 📦 Builds ", Theme::border_active()), Theme::border_active(), true)), area);
}
