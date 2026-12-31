//! Rendu log, todo, presse-papiers et sortie cargo.
//! Piege : cargo_bottom_buttons doit rester aligne sur les
//! touches de key_cargo et les clics de mouse.rs.
use super::{render_text_editor_popup, SPINNER};
use crate::app::{App, ClipTab};
use crate::theme::Theme;
use crate::ui::{centered_rect, clean_display_line, wrap_code_lines, SyntaxKind};

fn row_bg(sel: bool) -> Style { if sel { Theme::tree_selected() } else { Style::default() } }
fn avail(w: usize, head: &str) -> usize { w.saturating_sub(head.chars().count() + 3).max(16) }

fn render_expandable_list(frame: &mut Frame, title: &str, entries: Vec<(Span<'static>, Span<'static>, Vec<String>)>, nav: (usize, Option<usize>, usize), empty_msg: &str, border_st: Style, size: (u16, u16)) {
    let (cursor, expanded, scroll) = nav;
    let area = centered_rect(size.0, size.1, frame.area()); frame.render_widget(Clear, area);
    let mut lines: Vec<Line> = Vec::new();
    let max_w = area.width.saturating_sub(10).max(12) as usize;
    for (idx, (head, prev, details)) in entries.into_iter().enumerate() {
        lines.push(Line::from(vec![head, prev]));
        if expanded == Some(idx) {
            for raw_l in details {
                let chars: Vec<char> = clean_display_line(&raw_l).chars().collect();
                if chars.is_empty() { lines.push(Line::from(Span::styled("      │ ", Theme::border_active()))); }
                else { for chunk in chars.chunks(max_w) { lines.push(Line::from(vec![Span::styled("      │ ", Theme::border_active()), Span::styled(chunk.iter().collect::<String>(), Theme::code_text())])); } }
            }
            lines.push(Line::from(Span::styled("      └────────────────────────────────────────────────────", Theme::border_inactive())));
        }
    }
    if lines.is_empty() { lines.push(Line::from(Span::styled(empty_msg.to_string(), Theme::line_number()))); }
    let view_h = area.height.saturating_sub(2) as usize;
    let skip = if expanded.is_some() { scroll.min(lines.len().saturating_sub(view_h)) } else { cursor.saturating_sub(view_h.saturating_sub(3)) };
    let visible: Vec<Line> = lines.into_iter().skip(skip).take(view_h).collect();
    frame.render_widget(Paragraph::new(visible).block(crate::ui::modal_block(title, border_st, false)), area);
}
use ratatui::layout::Alignment;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

pub fn render_clip_popup(frame: &mut Frame, app: &App, tab: ClipTab) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::CLIP_PCT);
    let raw = match tab { ClipTab::Clipboard => &app.clip_contents.0, ClipTab::Primary => &app.clip_contents.1 };
    let clean: Vec<String> = raw.lines().map(clean_display_line).collect();
    let wrapped = wrap_code_lines(&clean, area.width.saturating_sub(2) as usize, SyntaxKind::Rust);
    let total = wrapped.len().max(1);
    let ch = area.height.saturating_sub(2) as usize; let c_skip = app.clip_scroll.min(wrapped.len().saturating_sub(ch)); let mut visible: Vec<Line> = wrapped.into_iter().skip(c_skip).take(ch).collect();
    if visible.is_empty() { visible.push(Line::from(Span::styled("(Vide)", Theme::line_number()))); }
    let title = match tab {
        ClipTab::Clipboard => format!(" Presse-papiers [1/2 : CLIPBOARD] — {}/{} — [F2] PRIMARY | [Esc] Fermer ", (app.clip_scroll + 1).min(total), total),
        ClipTab::Primary => format!(" Presse-papiers [2/2 : PRIMARY] — {}/{} — [F2] CLIPBOARD | [Esc] Fermer ", (app.clip_scroll + 1).min(total), total),
    };
    frame.render_widget(Paragraph::new(visible).block(crate::ui::modal_block(title, Theme::border_active(), false)), area);
}

pub fn init_cmd_box(tw: u16, th: u16) -> (u16, u16, u16, u16) { let (w, h) = (54u16.min(tw.saturating_sub(4)), 8u16.min(th.saturating_sub(2))); ((tw.saturating_sub(w)) / 2, (th.saturating_sub(h)) / 2, w, h) }
pub fn render_init_cmd_popup(frame: &mut Frame, cmd: &str) {
    let r = frame.area(); let (x, y, w, h) = init_cmd_box(r.width, r.height); let area = ratatui::layout::Rect::new(r.x + x, r.y + y, w, h); frame.render_widget(Clear, area);
    let label = App::contains_cargo_cmd(cmd).unwrap_or_else(|| cmd.chars().filter(|c| !c.is_control()).take(60).collect());
        let lines = vec![Line::from(""),
        Line::from(Span::styled("Commande Cargo détectée :", Theme::tree_file())),
        Line::from(""),
        Line::from(Span::styled(format!("  {label}  "), Theme::tree_selected())),
        Line::from(""),
    Line::from(vec![Span::styled("[Entrée]", Theme::tree_dir()), Span::styled(" - OK    ", Theme::tree_file()), Span::styled("[Esc]", Theme::tree_dir()), Span::styled(" - Annuler", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" ⚙ Confirmation Cargo ", Theme::border_active()), Theme::border_active(), true)), area);
}

pub fn render_log_popup(frame: &mut Frame, app: &App) {
    let w = centered_rect(crate::ui::LOG_PCT.0, crate::ui::LOG_PCT.1, frame.area()).width as usize;
    let white = Style::default().fg(Color::Rgb(255, 255, 255));
    let entries = app.cmd_logs.iter().enumerate().map(|(idx, log)| {
        let sel = idx == app.log_cursor;
        let row_bg = row_bg(sel);
        let arrow = if app.log_expanded == Some(idx) { "▾" } else { "▸" };
        let (tag, tag_st) = if log.duplicate { ("[DOUBLON] ", Theme::info()) } else if log.restored { ("[RESTAURÉ]", Theme::restored()) }
            else if !log.ok { ("[ERREUR] ", Theme::err()) } else if log.sanitized { ("[CORRIGÉ]", Theme::warn()) } else { ("[OK]     ", Theme::ok()) };
        let rev_badge = "  ";
        let gem = if app.unseen_logs.contains(&log.id) { "◆ " } else { "  " };
        let head = format!("  {arrow} #{:03} {rev_badge}{tag} {gem}", log.id);
        let avail = avail(w, &head);
        let p_st = if sel { row_bg } else { white };
        let details = log.error_output.lines().filter(|l| !l.trim_start().starts_with("Fresh ")).map(String::from).collect();
        (Span::styled(head, if sel { row_bg } else { tag_st }), Span::styled(log.preview.chars().take(avail).collect::<String>(), p_st), details)
    }).collect();
    let title = " Journal — [A] Autofix | [R] Relancer | [F] Forcer | [c] Copier | [d] Effacer ";
    render_expandable_list(frame, title, entries, (app.log_cursor, app.log_expanded, app.log_scroll), "  Aucune commande exécutée.", match app.cmd_logs.first() {
        Some(l) if app.unseen_logs.contains(&l.id) => if l.duplicate { Theme::info() } else if l.restored { Theme::restored() } else if !l.ok { Theme::err() } else if l.sanitized { Theme::warn() } else { Theme::ok() },
        _ => Theme::border_active(),
    }, crate::ui::LOG_PCT);
}

pub fn cargo_bottom_buttons(cmd: &str, ok: bool, can_fix: bool) -> Vec<(char, &str)> {
    let mut out = vec![('c', " [c] Copier "), ('b', " [Retour] Menu ")];
    if ok {
        if cmd.starts_with("cargo build") { out.extend([('r', " [R] Run "), ('p', " [P] Pkill & Run ")]); }
        else if cmd == "git commit" { out.push(('g', " [P] Push GitHub ")); }
        else if cmd.contains("push") { out.push(('m', " [M] Makepkg install ")); }
        else { out.push(('u', " [B] Cargo Build ")); }
    } else {
        out.push(('r', " [R] Relancer "));
        if can_fix { out.push(('a', " [A] Autofix ")); }
    }
    out
}

pub fn render_cargo_popup(frame: &mut Frame, app: &App) {
    if let Some((ref cmd, ok, ref out)) = app.cargo_output {
        let area = crate::ui::modal_area_pct(frame, crate::ui::CARGO_OUT_PCT);
        let clean: Vec<String> = if out.is_empty() { vec!["En attente de sortie...".into()] } else { out.lines().map(clean_display_line).collect() };
        let wrapped = wrap_code_lines(&clean, area.width.saturating_sub(2) as usize, SyntaxKind::Cargo);
        let total = wrapped.len().max(1);
        let h = area.height.saturating_sub(2) as usize;
        let scroll = if app.cargo_running.is_some() { total.saturating_sub(h) } else { app.cargo_scroll.min(total.saturating_sub(h)) };
        let visible: Vec<Line> = wrapped.into_iter().skip(scroll).take(h).collect();
        let elapsed = app.cargo_started.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        let link_el = app.cargo_link_started.map(|t| t.elapsed().as_secs_f64()); let (_, gauge) = crate::estimation::progress_bar_cached(app.cargo_est_cache, elapsed, app.cargo_units, link_el, app.cargo_running.is_none());
        let state = if app.cargo_running.is_some() { format!("{} En cours", SPINNER[app.tick % SPINNER.len()]) } else if ok { "OK".into() } else { "ERREUR".into() };
        let clean_cmd = cmd.replace(" --color never", "");
        let title = format!(" {clean_cmd} [{state}] ");
        let b_sty = if app.cargo_running.is_some() { Theme::border_active() } else if ok { Theme::ok() } else { Theme::err() }; let mut block = crate::ui::modal_block(title, b_sty, false);
        if app.cargo_running.is_some() {
            let full_gauge = format!("{}• Ligne {}/{total} ", gauge.trim_end(), (scroll + 1).min(total));
            block = block.title_bottom(Line::from(Span::styled(full_gauge, Theme::ok())).alignment(Alignment::Center));
        } else {
            let can_fix = !ok && crate::autofix::repair_cargo_error(out, cmd).is_some();
            let items = cargo_bottom_buttons(cmd, ok, can_fix);
            let mut btns = Vec::new();
            for (i, (_, lbl)) in items.iter().enumerate() {
                if i > 0 { btns.push(Span::styled(" • ", Theme::line_number())); }
                btns.push(Span::styled(*lbl, Theme::tree_selected()));
            }
            block = block.title_bottom(Line::from(btns).alignment(Alignment::Center));
        }
        frame.render_widget(Paragraph::new(visible).block(block), area);
        return;
    }
    let r = frame.area();
    let area = crate::ui::centered_fixed(crate::ui::CARGO_SIZE, r); frame.render_widget(Clear, area);
    let panes = ratatui::layout::Layout::default().direction(ratatui::layout::Direction::Vertical).constraints([ratatui::layout::Constraint::Length(8), ratatui::layout::Constraint::Min(4)]).split(area);
    let est_lbl = crate::estimation::estimated_secs(&app.root_dir, &app.project_bin_name()).map(|v| format!(" (~{v:.1}s)")).unwrap_or_else(|| " (non calibré)".into());
    let rows = [("K", "Check ".to_string()), ("Y", "Clippy".to_string()), ("B", format!("Build{est_lbl}")), ("T", "Test  ".to_string())];
    let max_n = rows.iter().map(|(_, n)| n.chars().count()).max().unwrap_or(16);
    let mut lines = vec![Line::from("")];
    for (idx, (key, name)) in rows.iter().enumerate() {
        let active = idx == app.cargo_cursor;
        lines.push(Line::from(vec![Span::styled(format!("{}[{key}]", if active { "▶ " } else { "  " }), if active { Theme::tree_selected() } else { Theme::tree_dir() }), Span::styled(format!(" - {:<w$}", name, w = max_n), if active { Theme::tree_selected() } else { Theme::tree_file() })]));
    }
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" ⚙ Cargo ", Theme::border_active()), Theme::border_active(), true)), panes[0]);
    let desc = match app.cargo_cursor {
        0 => "Vérifie rapidement la syntaxe et les types sans générer de binaire.",
        1 => "Analyse le code et suggère des améliorations de qualité (linter).",
        2 => "Compile le projet et génère le binaire exécutable dans target/debug/.",
        _ => "Compile et exécute tous les tests unitaires et d'intégration du projet.",
    };
    frame.render_widget(Paragraph::new(Line::from(Span::styled(desc, Theme::code_text()))).alignment(Alignment::Center).wrap(ratatui::widgets::Wrap { trim: true }).block(crate::ui::modal_block(Span::styled(" Description ", Theme::border_inactive()), Theme::border_inactive(), true)), panes[1]);
}


pub fn render_todo_popup(frame: &mut Frame, app: &App) {
    if let Some((is_new, ref text, cursor)) = app.todo_edit {
        let ttl = if is_new { " ✏ Nouveau TODO ".into() } else { format!(" ✏ Éditeur de TODO (#{}) ", app.todo_cursor + 1) };
        render_text_editor_popup(frame, ttl, text, cursor);
        return;
    }
    let w = centered_rect(crate::ui::TODO_PCT.0, crate::ui::TODO_PCT.1, frame.area()).width as usize;
    let entries = app.todo_items.iter().enumerate().map(|(idx, item)| {
        let sel = idx == app.todo_cursor;
        let row_bg = row_bg(sel);
        let r_st = if sel { row_bg } else { Theme::border_active().add_modifier(Modifier::BOLD) };
        let head = format!("  {:02}  ", app.todo_items.len() - idx);
        let avail = avail(w, &head);
        (Span::styled(head, r_st), Span::styled(item.chars().take(avail).collect::<String>(), if sel { row_bg } else { Theme::tree_file() }), vec![])
    }).collect();
    let title = " TODO — [Entrée] Git Commit | [e] Éditer | [n] Nouveau | [Esc] Fermer ";
    render_expandable_list(frame, title, entries, (app.todo_cursor, None, app.todo_scroll), "  Aucune entrée TODO — [n] pour créer ou balise TODO:", Theme::border_active(), crate::ui::TODO_PCT);
}
