mod dev_tools;
mod project_ops;
pub use dev_tools::*;
pub use project_ops::*;

use crate::theme::Theme;
use crate::ui::centered_rect;
use ratatui::layout::Alignment;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

pub(super) const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub(super) fn render_text_editor_popup(frame: &mut Frame, title: String, text: &str, cursor: usize) {
    let ed_area = centered_rect(72, 44, frame.area()); frame.render_widget(Clear, ed_area);
    let chars: Vec<char> = text.chars().collect(); let pos = cursor.min(chars.len());
    let b: String = chars[..pos].iter().collect(); let cur_ch = chars.get(pos).map(|c| c.to_string()).unwrap_or_else(|| " ".into()); let a: String = if pos < chars.len() { chars[pos + 1..].iter().collect() } else { String::new() };
    let body = vec![Line::from(""), Line::from(vec![Span::raw("  "), Span::styled(b, Theme::tree_file()), Span::styled(cur_ch, Theme::tree_selected()), Span::styled(a, Theme::tree_file())]), Line::from(""), Line::from(Span::styled("  ────────────────────────────────────────────────────────────", Theme::border_inactive())), Line::from(Span::styled("  [←/→/Début/Fin] Curseur • [Ctrl+V] Coller • [Entrée] Valider • [Esc] Annuler", Theme::line_number()))];
    frame.render_widget(Paragraph::new(body).wrap(ratatui::widgets::Wrap { trim: false }).block(Block::default().title(Span::styled(title, Theme::border_active())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active())), ed_area);
}

pub fn render_cancel_cargo_popup(frame: &mut Frame, cmd: &str) {
    let area = centered_rect(58, 36, frame.area()); frame.render_widget(Clear, area);
    let clean = cmd.replace(" --color never", "");
    let lines = vec![Line::from(""), Line::from(vec![Span::styled("Interrompre la commande : ", Theme::tree_file()), Span::styled(clean, Theme::warn())]), Line::from(""), Line::from(vec![Span::styled("[Entrée / O]", Theme::tree_selected()), Span::styled(" - Arrêter et fermer    ", Theme::tree_file()), Span::styled("[Esc]", Theme::tree_dir()), Span::styled(" - Continuer", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(Block::default().title(Span::styled(" ⚠ Commande en cours ", Theme::warn())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::warn())), area);
}

pub fn render_quit_popup(frame: &mut Frame) {
    let area = centered_rect(50, 34, frame.area()); frame.render_widget(Clear, area);
    let lines = vec![Line::from(""), Line::from(Span::styled("Voulez-vous vraiment quitter Sourcerer ?", Theme::tree_file())), Line::from(""), Line::from(vec![Span::styled("[Q]", Theme::tree_selected()), Span::styled(" - Quitter", Theme::tree_file())]), Line::from(vec![Span::styled("[Esc]", Theme::tree_dir()), Span::styled(" - Annuler", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(Block::default().title(Span::styled(" ⏻ Confirmation ", Theme::border_active())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active())), area);
}

pub fn render_delete_popup(frame: &mut Frame, path: &std::path::Path) {
    let area = centered_rect(56, 38, frame.area()); frame.render_widget(Clear, area);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
    let lines = vec![Line::from(""), Line::from(vec![Span::styled("Supprimer définitivement : ", Theme::tree_file()), Span::styled(name, Theme::tree_dir())]), Line::from(""), Line::from(Span::styled("──────────────────────────────", Theme::border_inactive())), Line::from(""), Line::from(vec![Span::styled("  [ Suppr / Entrée ]  ", Theme::tree_selected()), Span::styled("│ Confirmer", Theme::tree_file())]), Line::from(vec![Span::styled("  [  Autre touche  ]  ", Theme::tree_dir()), Span::styled("│ Annuler", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(Block::default().title(Span::styled(" 🗑 Suppression ", Theme::border_active())).borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Theme::border_active())), area);
}

pub fn render_help_popup(frame: &mut Frame) {
    let area = centered_rect(72, 68, frame.area()); frame.render_widget(Clear, area);
    let sec = |lbl: &'static str| Line::from(Span::styled(format!("  ── {lbl} ──────────────────────────────────────"), Theme::border_active()));
    let row = |k: &'static str, d: &'static str| Line::from(vec![Span::styled(format!("  {k:<22}"), Theme::tree_dir()), Span::styled(d, Theme::tree_file())]);
    let shortcuts = vec![
        Line::from(""),
        sec("Navigation & Édition"),
        row("↑ / ↓ / PgUp / PgDn", "Naviguer ou défiler rapidement (15 lignes)"),
        row("Tab", "Basculer entre l'arborescence et l'aperçu"),
        row("Entrée / e", "Ouvrir le fichier dans l'éditeur externe"),
        row("→ / ←", "Déplier / replier une entrée (Journal, Todo)"),
        row("Suppr", "Supprimer l'élément sélectionné"),
        Line::from(""),
        sec("Fenêtres & Outils"),
        row("Alt + T / A / P / G / C", "Tools, Affichage, Projets, GitHub, Config"),
        row("F2 / F3 / F4 / F5", "Presse-papiers, Journal, Crates, Todo List"),
        row("c / C", "Menu Cargo (Check, Clippy, Build, Test)"),
        Line::from(""),
        sec("Export, Diff & Système"),
        row("Ctrl+E / Ctrl+D / F8", "Exporter source.txt, Copier diff session, Archive"),
        row("r", "Rafraîchir l'arborescence du projet"),
        row("Esc / q / Ctrl+X", "Fermer fenêtre / Quitter / Quitter en force"),
    ];
    frame.render_widget(Paragraph::new(shortcuts).block(Block::default().title(" 📖 Aide — Raccourcis clavier ").borders(Borders::ALL).border_style(Theme::border_active())), area);
}

