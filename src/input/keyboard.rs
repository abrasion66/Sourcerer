//! Point d'entree clavier. Ordre de priorite strict :
//! commande en attente, puis modales, puis interface principale.
//! Piege : une branche ajoutee trop haut avale toutes les touches.
use super::key_modals::handle_modal_key;
use crate::app::App;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, ModifierKeyCode};

pub fn handle_key(app: &mut App, k: KeyEvent) {
    if let KeyCode::Modifier(m @ (ModifierKeyCode::LeftControl | ModifierKeyCode::RightControl)) = k.code {
        let slot = if m == ModifierKeyCode::LeftControl { &mut app.ctrl_held.0 } else { &mut app.ctrl_held.1 };
        match k.kind { KeyEventKind::Press => *slot = true, KeyEventKind::Release => *slot = false, _ => {} }
        if k.kind == KeyEventKind::Press && app.ctrl_held == (true, true) && !app.has_blocking_modal() && app.menu_open.is_none() { app.export_all_to_ram(); }
        return;
    }
    if k.kind == KeyEventKind::Release { return; }
    if k.kind == KeyEventKind::Repeat && !(matches!(k.code,
        KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown) || ((app.modal == Some(crate::app::Modal::Log) || app.modal == Some(crate::app::Modal::Todo)) && matches!(k.code,
        KeyCode::Delete | KeyCode::Char('d' | 'D'))) || (app.modal == Some(crate::app::Modal::Log) && matches!(k.code, KeyCode::Left | KeyCode::Right))) { return; }
    if matches!(k.code, KeyCode::Char('x' | 'X')) && k.modifiers.contains(KeyModifiers::CONTROL) { if app.cargo_running.is_some() || app.archive_rx.is_some() || app.restore_rx.is_some() || app.git_rx.is_some() { app.splash_info.negative("Tâche en cours : quitter refusé"); } else { app.should_quit = true; } return; }
    if app.confirm_delete.is_some() { if matches!(k.code, KeyCode::Delete | KeyCode::Enter) { app.execute_delete_node(); } else { app.confirm_delete = None; } return; }
    if app.confirm_quit { if matches!(k.code, KeyCode::Char('q' | 'Q')) { if app.cargo_running.is_some() || app.archive_rx.is_some() || app.restore_rx.is_some() || app.git_rx.is_some() { app.splash_info.negative("Tâche en cours : quitter refusé"); } else { app.should_quit = true; } } app.confirm_quit = false; return; }
    if app.pending_cmd.is_some() { match k.code { KeyCode::Enter => app.apply_pending_cmd(), KeyCode::Esc | KeyCode::Char('q' | 'Q') => app.dismiss_pending_cmd(), _ => {} } return; }
    if app.patch_plan.is_some() && matches!(k.code, KeyCode::Esc | KeyCode::Char(' ')) { match k.code { KeyCode::Esc => app.cancel_patch(), KeyCode::Char(' ') => { if app.patch_hold.is_none() { app.patch_hold = Some(std::time::Instant::now()); } } KeyCode::Up => app.preview_scroll = app.preview_scroll.saturating_sub(1), KeyCode::Down => app.preview_scroll = (app.preview_scroll + 1).min(app.preview_lines.len().saturating_sub(1)), KeyCode::PageUp => app.preview_scroll = app.preview_scroll.saturating_sub(15), KeyCode::PageDown => app.preview_scroll = (app.preview_scroll + 15).min(app.preview_lines.len().saturating_sub(1)), _ => {} } return; }
    if handle_modal_key(app, k) { return; }
    if app.modal == Some(crate::app::Modal::Help) { if matches!(k.code, KeyCode::F(1) | KeyCode::Esc |  KeyCode::Enter | KeyCode::Char('q' | 'Q')) { app.modal = None; } return; }
    match k.code {
        KeyCode::Char('t' | 'T') if k.modifiers.contains(KeyModifiers::ALT) => app.open_menu(0), KeyCode::Char('a' | 'A') if k.modifiers.contains(KeyModifiers::ALT) => app.open_menu(1),
        KeyCode::Char('p' | 'P') if k.modifiers.contains(KeyModifiers::ALT) => app.open_menu(2), KeyCode::Char('g' | 'G') if k.modifiers.contains(KeyModifiers::ALT) => app.open_git_dialog(),
        KeyCode::Char('c' | 'C') if k.modifiers.contains(KeyModifiers::ALT) => app.open_menu(4),
        KeyCode::F(1) => app.modal = Some(crate::app::Modal::Help), KeyCode::F(4) => app.open_crates_modal(), KeyCode::F(8) if k.modifiers.contains(KeyModifiers::CONTROL) => app.purge_old_archives(), KeyCode::F(8) => app.archive_with_suffix(""), KeyCode::F(9) => app.start_patch_archive(None),
        KeyCode::Char('e' | 'E') if k.modifiers.contains(KeyModifiers::CONTROL) => app.open_export_modal(),
        KeyCode::Char('d' | 'D') if k.modifiers.contains(KeyModifiers::CONTROL) => app.copy_session_diff(),
        KeyCode::F(2) => app.toggle_clip_viewer(), KeyCode::F(3) => { app.close_all_modals(); app.modal = Some(crate::app::Modal::Log); app.log_cursor = 0; }
        KeyCode::F(5) => { let was = app.modal == Some(crate::app::Modal::Todo); app.close_all_modals(); if !was { app.modal = Some(crate::app::Modal::Todo); } app.todo_scroll = 0; }
        KeyCode::Char('c' | 'C') => app.open_cargo_modal(), KeyCode::Char('q' | 'Q') => app.confirm_quit = true,
        KeyCode::Up => app.move_up(), KeyCode::Down => app.move_down(), KeyCode::PageUp => app.page_up(), KeyCode::PageDown => app.page_down(), KeyCode::Home => app.tree_home(), KeyCode::End => app.tree_end(),
        KeyCode::Char(' ') if app.active_pane == crate::app::ActivePane::Tree && app.nodes.get(app.selected_index).map(|n| crate::app::archive_patch::is_tar_name(&n.name)).unwrap_or(false) => { app.start_patch_archive(app.nodes.get(app.selected_index).map(|n| n.path.clone())); if app.patch_plan.is_some() { app.patch_hold = Some(std::time::Instant::now()); } },
        KeyCode::Enter if app.active_pane == crate::app::ActivePane::Tree && app.nodes.get(app.selected_index).map(|n| crate::app::archive_patch::is_tar_name(&n.name)).unwrap_or(false) => app.start_patch_archive(app.nodes.get(app.selected_index).map(|n| n.path.clone())),
        KeyCode::Enter | KeyCode::Char('e' | 'E') if app.active_pane == crate::app::ActivePane::Tree => { if app.open_selected_in_editor() { app.open_tui_editor = true;
            } } KeyCode::Tab => app.toggle_pane(), KeyCode::Delete => app.ask_delete_selected_node(), KeyCode::Char('r') => { app.refresh_view(); app.status_message = "Rafraîchi".into(); } _ => {}
    }
}
