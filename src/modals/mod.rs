//! Petites modales : editeur, annulation, quitter, supprimer, aide.
//! Quit, delete et help se ferment au clic partout, pas de
//! geometrie a synchroniser avec mouse.rs pour celles-la.
mod dev_tools;
mod archive_popup;
mod config_popup;
mod git_dialog;
mod project_ops;
pub use dev_tools::*;
pub use archive_popup::*;
pub use config_popup::*;
pub use git_dialog::*;
pub use project_ops::*;

use crate::theme::Theme;
use ratatui::layout::Alignment;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub(super) const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub(super) fn cursor_spans(text: &str, cursor: usize) -> (String, String, String) { let chars: Vec<char> = text.chars().collect(); let pos = cursor.min(chars.len()); (chars[..pos].iter().collect(),
    chars.get(pos).map(|c| c.to_string()).unwrap_or_else(|| " ".into()), if pos < chars.len() { chars[pos + 1..].iter().collect() } else { String::new() }) }

pub(super) fn render_text_editor_popup(frame: &mut Frame, title: String, text: &str, cursor: usize) {
    let ed_area = crate::ui::modal_area_pct(frame, crate::ui::EDITOR_PCT);
    let (b, cur_ch, a) = cursor_spans(text, cursor);
        let body = vec![Line::from(""),
        Line::from(vec![Span::raw("  "), Span::styled(b, Theme::tree_file()), Span::styled(cur_ch, Theme::tree_selected()), Span::styled(a, Theme::tree_file())]),
        Line::from(""),
        Line::from(Span::styled("  ────────────────────────────────────────────────────────────", Theme::border_inactive())),
    Line::from(Span::styled("  [←/→/Début/Fin] Curseur • [Ctrl+V] Coller • [Entrée] Valider • [Esc] Annuler", Theme::line_number()))];
    frame.render_widget(Paragraph::new(body).wrap(ratatui::widgets::Wrap { trim: false }).block(crate::ui::modal_block(Span::styled(title, Theme::border_active()), Theme::border_active(), true)), ed_area);
}

pub fn render_cancel_cargo_popup(frame: &mut Frame, cmd: &str, hold: Option<std::time::Instant>) {
    let area = crate::ui::modal_area_pct(frame, crate::ui::CANCEL_CARGO_PCT);
    let clean = cmd.replace(" --color never", "");
    let lines = vec![Line::from(""), Line::from(vec![Span::styled("Interrompre la commande : ", Theme::tree_file()), Span::styled(clean, Theme::warn())]), Line::from(""),
        Line::from(vec![Span::styled(if hold.is_some() { "[ Maintien en cours... ]" } else { "[ Maintenir Espace/Clic 2s : Arrêter ]" }, Theme::warn()), Span::styled("    ", Theme::tree_file()), Span::styled("[Esc]", Theme::tree_dir()), Span::styled(" - Continuer", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" ⚠ Commande en cours ", Theme::warn()), Theme::warn(), true)), area);
}

pub fn render_quit_popup(frame: &mut Frame) {
    let area = crate::ui::modal_area(frame, 50, 34);
    let lines = vec![Line::from(""), Line::from(Span::styled("Voulez-vous vraiment quitter Sourcerer ?", Theme::tree_file())), Line::from(""), Line::from(vec![Span::styled("[Q]",
        Theme::tree_selected()), Span::styled(" - Quitter", Theme::tree_file())]), Line::from(vec![Span::styled("[Esc]", Theme::tree_dir()), Span::styled(" - Annuler", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" ⏻ Confirmation ", Theme::border_active()), Theme::border_active(), true)), area);
}

pub fn render_delete_popup(frame: &mut Frame, path: &std::path::Path) {
    let area = crate::ui::modal_area(frame, 56, 38);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        let lines = vec![Line::from(""),
        Line::from(vec![Span::styled("Supprimer définitivement : ", Theme::tree_file()), Span::styled(name, Theme::tree_dir())]),
        Line::from(""),
        Line::from(Span::styled("──────────────────────────────", Theme::border_inactive())),
        Line::from(""),
        Line::from(vec![Span::styled("  [ Suppr / Entrée ]  ", Theme::tree_selected()), Span::styled("│ Confirmer", Theme::tree_file())]),
    Line::from(vec![Span::styled("  [  Autre touche  ]  ", Theme::tree_dir()), Span::styled("│ Annuler", Theme::line_number())])];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(crate::ui::modal_block(Span::styled(" 🗑 Suppression ", Theme::border_active()), Theme::border_active(), true)), area);
}

pub fn render_help_popup(frame: &mut Frame) {
    let area = crate::ui::modal_area(frame, 72, 68);
    let sec = |lbl: &'static str| Line::from(Span::styled(format!("  ── {lbl} ──────────────────────────────────────"), Theme::border_active()));
    let row = |k: &'static str, d: &'static str| Line::from(vec![Span::styled(format!("  {k:<22}"), Theme::tree_dir()), Span::styled(d, Theme::tree_file())]);
    let shortcuts = vec![
        Line::from(""),
        sec("Navigation & Édition"),
        row("↑ / ↓ / PgUp / PgDn", "Naviguer ou défiler rapidement (15 lignes)"),
        row("Tab", "Basculer entre l'arborescence et l'aperçu"),
        row("Entrée / e", "Ouvrir le fichier dans l'éditeur externe"),
        row("→ / ←", "Déplier / replier une entrée (Journal)"),
        row("Suppr", "Supprimer l'élément sélectionné"),
        Line::from(""),
        sec("Fenêtres & Outils"),
        row("Alt + T / A / P / G / C", "Tools, Affichage, Projets, GitHub, Config"),
        row("F2 / F3 / F4 / F5", "Presse-papiers, Journal, Crates, TODO List"),
        row("Menu Projets", "Nouveau projet (cargo init), Détruire projet (YES au Shift)"),
        row("Retour IA", "Auto-envoi du retour dans le chat (config Retour IA)"),
        row("c / C", "Menu Cargo (Check, Clippy, Build, Test)"),
        row("F1", "Cette aide"),
        Line::from(""),
        sec("Export, Diff & Système"),
        row("Ctrl+E / Ctrl+D / F8", "Exporter, Diff session, Archive (Ctrl+F8 : purge, garde 3)"),
        row("Préfixe vert/jaune/rouge", "Modifié ok / Bouclier RAM / Modifié en échec (diff)"),
        row("Ctrl+D", "Diff de session pour débuggage, sans git"),
        row("Esc / q / Ctrl+X", "Fermer fenêtre / Quitter (refusé si tâche en cours)"),
        Line::from(""),
        sec("Sécurité & RAM"),
        row("Maintenir 2s", "Bouton sécurisé : restaurer, commit, push, arrêter"),
        row("Compilation", "Target en RAM (/dev/shm), disque épargné"),
        row("Archive F8", "Compressée en RAM, copiée une fois finie"),
        Line::from(""),
        sec("Archives"),
        row("F9 / Espace maintenu", "Patch archive : récap avant application"),
        row("Formats lus", "zip, 7z par 7z ; tar.gz, tar.zst par tar"),
        row("7zip absent", "Archivage grisé, F8 désactivé, restauration libre"),
    ];
    frame.render_widget(Paragraph::new(shortcuts).block(crate::ui::modal_block(" 📖 Aide — Raccourcis clavier ", Theme::border_active(), false)), area);
}

