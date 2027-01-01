//! Clics, survol et molette. La geometrie des modales vient des
//! constantes de ui.rs, ne jamais recopier les pourcentages ici.
//! Pieges : le picker de demarrage ignore la souris, clavier seul.
//! Une modale ouverte avale les clics destines a l'arriere-plan.
use super::{config_cat_rows, cycle, dropdown_bounds, in_box, list_modal_index, list_offset, frect, mrect_pct, paste_into, top_item_at};
use crate::app::{ActivePane, App};
use crate::git::GitTab;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn git_tab_click(app: &mut App, col: u16, x0: u16, ry: usize) -> bool { if col >= x0 + 23 { return false; }
    if let Some(&nt) = GitTab::ALL.get(ry) { app.git_select_tab(nt); } true }

pub fn handle_mouse(app: &mut App, me: MouseEvent, tw: u16, th: u16) {
    if app.startup_picker.is_some() { return; }
    if matches!(me.kind, MouseEventKind::Down(MouseButton::Left)) && app.splash_info.close_negative() { return; }
    match me.kind {
        MouseEventKind::Down(MouseButton::Left) => { app.preview_sel = None; app.preview_drag_dir = 0; handle_click(app, me.column, me.row, tw, th); }
        MouseEventKind::Drag(MouseButton::Left) => {
            let tree_w = app.tree_pane_width(tw);
            if app.menu_open.is_none() && !app.has_blocking_modal() && (me.column >= tree_w || app.preview_sel.is_some()) {
                let ph = th.saturating_sub(4) as usize;
                let max_s = app.preview_lines.len().saturating_sub(ph);
                app.preview_drag_dir = if me.row <= 2 { -1 } else if me.row + 3 >= th { 1 } else { 0 };
                if app.preview_drag_dir < 0 { app.preview_scroll = app.preview_scroll.saturating_sub(1); }
                else if app.preview_drag_dir > 0 && app.preview_scroll < max_s { app.preview_scroll += 1; }
                let vis_r = me.row.clamp(2, th.saturating_sub(3).max(2)) - 2;
                let idx = app.preview_scroll + vis_r as usize;
                app.preview_sel = Some(match app.preview_sel { Some((s, _)) => (s, idx), None => (idx, idx) });
            } else { app.preview_drag_dir = 0; }
        }
        MouseEventKind::Up(MouseButton::Left) => { app.restore_hold = None; app.git_hold = None; app.cancel_hold = None; app.preview_drag_dir = 0;
            if let Some((a, b)) = app.preview_sel {
                let (lo, hi) = (a.min(b), a.max(b));
                let cur_path = app.nodes.get(app.selected_index).map(|n| &n.path);
                let raw_lines: Vec<String> = if let Some(old_l) = cur_path.and_then(|cp| app.file_diffs.get(cp)) {
                    crate::ui::plain_diff_lines(old_l, &app.preview_lines)
                } else {
                    app.preview_lines.clone()
                };
                if lo < raw_lines.len() {
                    let end = hi.min(raw_lines.len().saturating_sub(1));
                    let snippet = raw_lines[lo..=end].join(std::str::from_utf8(&[10]).unwrap_or(""));
                    let nl = char::from(10);
                    let bt = "`".repeat(3);
                    let payload = format!("Extrait de `{}` (lignes {}-{}) :{nl}{bt}{nl}{snippet}{nl}{bt}", app.preview_title, lo + 1, end + 1);
                    app.copy(crate::clipboard::Dest::Primary, &payload, Some(format!("{} ligne(s) copiée(s) depuis {}", end - lo + 1, app.preview_title)));
                }
            }
        }
        MouseEventKind::Down(MouseButton::Middle) => { if let Some((_, true, ref mut txt, ref mut cur)) = app.git_dialog { paste_into(txt, cur); } }
        MouseEventKind::Moved => handle_move(app, me.column, me.row, tw, th),
        MouseEventKind::ScrollUp => {
            if let Some((ref mut tab, false, _, _)) = app.git_dialog {
                if !app.git_right_focus {
                    *tab = tab.step(app.git_is_repo_cache, -1);
                } else if *tab == GitTab::Status {
                    app.git_status_scroll = app.git_status_scroll.saturating_sub(1);
                } else if *tab == GitTab::Commit {
                    app.commit_scroll = app.commit_scroll.saturating_sub(1);
                } else if *tab == GitTab::Log {
                    app.git_log_scroll = app.git_log_scroll.saturating_sub(1);
                }
            }
            else if let Some((cat, ref mut row)) = app.config_modal { let max_r = config_cat_rows(cat); *row = cycle(*row, max_r, -1); }
            else if let Some((ref rows, cur, col)) = app.crates_modal.clone() { app.crates_modal = Some((rows.clone(), cur.saturating_sub(1), col)); }
            else if app.clip_viewer.is_some() { app.clip_scroll = app.clip_scroll.saturating_sub(2); }
            else if app.cargo_output.is_some() { app.cargo_scroll = app.cargo_scroll.saturating_sub(2); }
            else if let Some((_, _, ref mut c)) = app.dir_picker { *c = c.saturating_sub(1); }
            else if app.modal == Some(crate::app::Modal::Todo) { let d = -1; App::nav_expandable(&mut app.todo_cursor, None, &mut app.todo_scroll, app.todo_items.len(), d); }
            else if app.modal == Some(crate::app::Modal::Log) { let d = if app.log_expanded.is_some() { -2 } else { -1 }; App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, app.cmd_logs.len(), d); }
            else if app.archive_modal.is_some() { app.archive_cursor = app.archive_cursor.saturating_sub(1); }
            else if app.modal == Some(crate::app::Modal::Export) { app.export_move(-1, false); }
            else if me.column < app.tree_pane_width(tw) { app.move_up(); }
            else { app.preview_scroll = app.preview_scroll.saturating_sub(2); }
        }
        MouseEventKind::ScrollDown => {
            if let Some((ref mut tab, false, _, _)) = app.git_dialog {
                if !app.git_right_focus {
                    *tab = tab.step(app.git_is_repo_cache, 1);
                } else if *tab == GitTab::Status {
                    if let Some((_, ref rows, _, _)) = app.git_status_data {
                        let vis_h = (th * 52 / 100).saturating_sub(12) as usize;
                        if app.git_status_scroll + vis_h < rows.len() {
                            app.git_status_scroll += 1;
                        }
                    }
                } else if *tab == GitTab::Commit {
                    app.commit_scroll += 1;
                } else if *tab == GitTab::Log && app.git_log_scroll + 6 < app.git_log_cache.len() {
                    app.git_log_scroll += 1;
                }
            }
            else if let Some((cat, ref mut row)) = app.config_modal { let max_r = config_cat_rows(cat); *row = cycle(*row, max_r, 1); }
            else if let Some((ref rows, cur, col)) = app.crates_modal.clone() { app.crates_modal = Some((rows.clone(), (cur + 1).min(rows.len().saturating_sub(1)), col)); }
            else if app.clip_viewer.is_some() { app.clip_scroll += 2; }
            else if app.cargo_output.is_some() { app.cargo_scroll += 2; }
            else if let Some((_, ref it, ref mut c)) = app.dir_picker { if *c + 1 < it.len() { *c += 1; } }
            else if app.modal == Some(crate::app::Modal::Todo) { let d = 1; App::nav_expandable(&mut app.todo_cursor, None, &mut app.todo_scroll, app.todo_items.len(), d); }
            else if app.modal == Some(crate::app::Modal::Log) { let d = if app.log_expanded.is_some() { 2 } else { 1 }; App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, app.cmd_logs.len(), d); }
            else if app.archive_modal.is_some() { if app.archive_cursor + 1 < app.archive_list.len() { app.archive_cursor += 1; } }
            else if app.modal == Some(crate::app::Modal::Export) { app.export_move(1, false); }
            else if me.column < app.tree_pane_width(tw) { app.move_down(); }
            else { app.preview_scroll += 2; }
        }
        _ => {}
    }
}

fn handle_move(app: &mut App, col: u16, row: u16, tw: u16, th: u16) {
    if app.has_blocking_modal() { app.hovered_top = None; }
    else { app.hovered_top = if row == 0 { top_item_at(col) } else { None }; }
    if app.pending_cmd.is_some() || app.confirm_quit || app.confirm_cancel_cargo || app.confirm_delete.is_some() || app.modal == Some(crate::app::Modal::Help) { return; }
    if row == 0 {
        match app.hovered_top { Some(i @ 0..=2) if app.menu_open != Some(i) => app.open_menu(i), Some(3..=4) => { app.menu_open = None; app.menu_search.clear(); } _ => {} }
    } else if let Some(m_idx) = app.menu_open {
        let (x0, ilen, mw) = dropdown_bounds(app, m_idx);
        if row >= 2 && row < 2 + ilen as u16 && col >= x0 && col < x0 + mw {
            let idx = (row - 2) as usize;
            if !(m_idx == 2 && idx == ilen.saturating_sub(3)) {
            app.menu_item = idx;
            } } else if row > 4 + ilen as u16 || col + 3 < x0 || col > x0 + mw + 3 {
            app.menu_open = None;
            app.menu_search.clear();
            }
    } else if app.makepkg_modal.is_some() {
        let (x0, y0, mw, _mh) = frect(
            crate::ui::makepkg_size(&app.build_variants), tw, th);
        if col > x0 && col < x0 + mw.saturating_sub(1) {
            if row >= y0 + 3 && row < y0 + 9 {
                app.makepkg_modal = Some((row - (y0 + 3)) as usize);
            } else if row >= y0 + 12
                && ((row - (y0 + 12)) as usize) < app.build_variants.len() {
                app.makepkg_modal =
                    Some(6 + (row - (y0 + 12)) as usize);
            } else if row == y0 + 15 + app.build_variants.len() as u16 {
                app.makepkg_modal = Some(6 + app.build_variants.len());
            }
        }
    } else if app.modal == Some(crate::app::Modal::Cargo) && app.cargo_output.is_none() {
        let (x0, y0, mw, _mh) = frect(crate::ui::CARGO_SIZE, tw, th);
        if col > x0 && col < x0 + mw.saturating_sub(1) && row >= y0 + 2 && row < y0 + 6 { app.cargo_cursor = (row - (y0 + 2)) as usize; }
    } else if let Some((ref mut cat, ref mut sel_row)) = app.config_modal {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::CONFIG_PCT, tw, th);
        if in_box(col, row, (x0, y0, mw, mh)) {
            let ry = row.saturating_sub(y0 + 1);
            if col < x0 + 18 && row > y0 && ry <= 4 { *cat = ry as usize; *sel_row = 0; }
            else if col >= x0 + 18 && ry >= 1 && (ry as usize) <= config_cat_rows(*cat) { *sel_row = (ry - 1) as usize; }
        }
    } else if let Some((ref rows, _, _)) = app.crates_modal.clone() {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::CRATES_PCT, tw, th);
        if in_box(col, row, (x0, y0, mw, mh)) && row >= y0 + 3 {
            let idx = (row - (y0 + 3)) as usize;
            let c_start = x0 + mw * 28 / 100; let c_w = (mw * 24 / 100).max(1);
            let c_col = if col < c_start { 0 } else { ((col - c_start) / c_w).min(2) as usize };
            if idx < rows.len() && (c_col == 0 || (c_col == 1 && rows[idx].minor_upd.is_some()) || (c_col == 2 && rows[idx].major_bump.is_some())) {
                app.crates_modal = Some((rows.clone(), idx, c_col));
            }
        }
    } else if app.archive_modal.is_some() {
        let (x0, y0, mw, mh, lh) = crate::modals::archive_popup_box(app, tw, th);
        if in_box(col, row, (x0, y0, mw, mh)) {
            if row == y0 + 6 { app.archive_btn = if col < x0 + mw / 3 { 0 } else if col < x0 + mw * 2 / 3 && !app.archive_list.is_empty() { 1 } else { 2 }; }
            else if !app.archive_list.is_empty() && row >= y0 + 8 && row < y0 + 8 + lh {
                let skip = app.archive_cursor.saturating_sub((lh as usize).saturating_sub(1));
                let idx = skip + (row - (y0 + 8)) as usize;
                if idx < app.archive_list.len() { app.archive_cursor = idx; }
            }
        }
    } else if let Some((tab, false, _, _)) = app.git_dialog {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::GIT_PCT, tw, th);
        if in_box(col, row, (x0, y0, mw, mh)) {
            app.git_right_focus = col >= x0 + 23;
            let ry = row.saturating_sub(y0 + 1) as usize;
            if git_tab_click(app, col, x0, ry) {}
            else if tab == GitTab::Workflows && col >= x0 + 23 && row >= y0 + 5 {
                let (possible, present) = app.wf_lists();
                let cw = (((mw.saturating_sub(23)) as usize).saturating_sub(6) / 3).max(14) as u16;
                let wcol = ((col.saturating_sub(x0 + 25)) / cw).min(2);
                let idx = (row - (y0 + 5)) as usize;
                if idx < match wcol {
                0 => possible.len(), 1 => present.len(), _ => 3 } {
                app.wf_col = wcol as u8;
                app.wf_cursor = idx;
                } }
            else if tab == GitTab::Status && row >= y0 + 3 {
                if let Some((_, ref rows, _, _)) = app.git_status_data { let idx = app.git_status_scroll + (row - (y0 + 3)) as usize; if idx < rows.len() { app.git_stage_cursor = idx; } }
            }
        }
    } else if app.startup_picker.is_some() {
        let (x0, y0, mw, mh) = crate::modals::startup_picker_box(app, tw, th); if col > x0 && col + 1 < x0 + mw && row >= y0 + 8 && row + 1 < y0 + mh { let idx = (row - y0 - 8) as usize; if idx < app.projects_cache.len() { app.startup_picker = Some(idx); } }
    } else if let Some((_, ref items, ref mut cur)) = app.dir_picker {
        if let Some(idx) = list_modal_index(col, row, tw, th, (crate::ui::DIR_PICKER_PCT, items.len(), *cur, 1)) { *cur = idx; }
    } else if app.modal == Some(crate::app::Modal::Export) {
        if let Some(idx) = list_modal_index(col, row, tw, th, (crate::ui::EXPORT_PCT, app.nodes.len(), app.export_cursor, 1)) { app.export_cursor = idx; }
    } else if app.modal == Some(crate::app::Modal::Todo) {
        if let Some(idx) = list_modal_index(col, row, tw, th, (crate::ui::TODO_PCT, app.todo_items.len(), app.todo_cursor, 3)) { app.todo_cursor = idx; }
    } else if app.modal == Some(crate::app::Modal::Log) && app.log_expanded.is_none() {
        if let Some(idx) = list_modal_index(col, row, tw, th, (crate::ui::LOG_PCT, app.cmd_logs.len(), app.log_cursor, 3)) { app.log_cursor = idx; }
    } else if !app.has_blocking_modal() && app.menu_open.is_none() && row >= 1 && row + 1 < th {
        if col < app.tree_pane_width(tw) {
            app.active_pane = ActivePane::Tree;
            let ti = list_offset(app.selected_index, th.saturating_sub(4) as usize, 1) + row.saturating_sub(2) as usize; app.tree_hover = if row >= 2 && row + 2 < th && ti < app.nodes.len() { Some(ti) } else { None };
        } else { app.active_pane = ActivePane::Preview; app.tree_hover = None; }
    } else { app.tree_hover = None; }
}

fn handle_click(app: &mut App, col: u16, row: u16, w: u16, h: u16) {
    if click_confirm_cancel(app, col, row, w, h) { return; }
    if click_confirm_quit(app, col, row, w, h) { return; }
    if click_confirm_delete(app, col, row, w, h) { return; }
    if click_makepkg(app, col, row, w, h) { return; }
    if click_destroy(app, col, row, w, h) { return; }
    if click_help(app, col, row, w, h) { return; }
    if click_pending(app, col, row, w, h) { return; }
    if click_crates(app, col, row, w, h) { return; }
    if click_menu(app, col, row, w, h) { return; }
    if click_dir_picker(app, col, row, w, h) { return; }
    if click_config(app, col, row, w, h) { return; }
    if click_git(app, col, row, w, h) { return; }
    if click_archive(app, col, row, w, h) { return; }
    if click_export(app, col, row, w, h) { return; }
    if click_log(app, col, row, w, h) { return; }
    if click_cargo(app, col, row, w, h) { return; }
    if click_todo(app, col, row, w, h) { return; }
    if click_clip(app, col, row, w, h) { return; }
    if row == 0 {
        if col >= w.saturating_sub(12) { app.auto_send = !app.auto_send; app.save_cfg(); app.status_message = if app.auto_send { "🤖 Auto-envoi retour : ON" } else { "🤖 Auto-envoi retour : OFF" }.into(); return; }
        app.menu_open = None;
        match top_item_at(col) { Some(0) => app.open_menu(0), Some(1) => app.open_menu(1), Some(2) => app.open_menu(2), Some(3) => { app.config_modal = Some((0, 0)); } Some(4) => { app.confirm_quit = true; } _ => {} }
        return;
    }
    if col < app.tree_pane_width(w) { app.active_pane = ActivePane::Tree; let idx = list_offset(app.selected_index, h.saturating_sub(4) as usize, 1) + row.saturating_sub(2) as usize; if row >= 2 && row + 2 < h && idx < app.nodes.len() {
        if app.selected_index == idx { if app.open_selected_in_editor() { app.open_tui_editor = true; } } else { app.selected_index = idx; app.load_selected_preview(); } } }
    else {
        app.active_pane = ActivePane::Preview;
        let tree_w = app.tree_pane_width(w);
        if col > tree_w && row >= 2 && row + 2 < h {
            let idx = app.preview_scroll + (row - 2) as usize;
            app.preview_sel = Some((idx, idx));
        }
    }
}


fn click_confirm_cancel(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.confirm_cancel_cargo {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::CANCEL_CARGO_PCT, w, h);
        if in_box(col, row, (x0, y0, mw, mh)) && col < x0 + mw / 2 {
        app.cancel_hold.get_or_insert_with(std::time::Instant::now);
        } else {
        app.confirm_cancel_cargo = false;
        app.cancel_hold = None;
        } return true;
        }
    false
}

fn click_confirm_quit(app: &mut App, _col: u16, _row: u16, _w: u16, _h: u16) -> bool {
    if app.confirm_quit { app.confirm_quit = false; return true; }
    false
}

fn click_confirm_delete(app: &mut App, _col: u16, _row: u16, _w: u16, _h: u16) -> bool {
    if app.confirm_delete.is_some() { app.confirm_delete = None; return true; }
    false
}

fn click_makepkg(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.makepkg_modal.is_some() {
        let (x0, y0, mw, mh) = frect(crate::ui::makepkg_size(&app.build_variants), w, h);
        let idx_opt = if row >= y0 + 3 && row < y0 + 9 {
            Some((row - (y0 + 3)) as usize) } else if row >= y0 + 12 && ((row - (y0 + 12)) as usize) < app.build_variants.len() {
            Some(6 + (row - (y0 + 12)) as usize) } else if row == y0 + 15 + app.build_variants.len() as u16 {
            Some(6 + app.build_variants.len()) } else {
            None };
        if col > x0 && col < x0 + mw.saturating_sub(1) {
            if let Some(idx) = idx_opt {
            app.makepkg_modal = None;
            if idx == 5 {
                app.install_desktop_only();
            } else {
                app.run_makepkg_install(idx);
            }
            }
        } else if !in_box(col, row, (x0, y0, mw, mh)) {
            app.makepkg_modal = None;
        } return true;
    }
    false
}

fn click_destroy(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.destroy_project_modal.is_some() { if !in_box(col, row, mrect_pct(crate::ui::DESTROY_PCT, w, h)) { app.destroy_project_modal = None; } return true; }
    if app.new_project_modal.is_some() { if !in_box(col, row, mrect_pct(crate::ui::DESTROY_PCT, w, h)) { app.new_project_modal = None; } return true; }
    false
}

fn click_help(app: &mut App, _col: u16, _row: u16, _w: u16, _h: u16) -> bool {
    if app.modal == Some(crate::app::Modal::Help) { app.modal = None; return true; }
    false
}

fn click_pending(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.pending_cmd.is_some() {
        let (x0, y0, mw, mh) = crate::modals::init_cmd_box(w, h);
        if in_box(col, row, (x0, y0, mw, mh)) { if col < x0 + mw / 2 { app.apply_pending_cmd(); } else { app.dismiss_pending_cmd(); } }
        else { app.dismiss_pending_cmd(); }
        return true;
    }
    false
}

fn click_crates(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if let Some((rows, _, _)) = app.crates_modal.clone() {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::CRATES_PCT, w, h);
        if !in_box(col, row, (x0, y0, mw, mh)) { app.crates_modal = None; return true; }
        if row >= y0 + 3 {
            let idx = (row - (y0 + 3)) as usize;
            if idx < rows.len() {
                let mut rows2 = rows.clone();
                if col < x0 + mw * 34 / 100 {
                    if rows2[idx].target().is_some() { rows2[idx].checked = !rows2[idx].checked; }
                } else { rows2[idx].cycle_choice(1); }
                app.crates_modal = Some((rows2, idx, 0));
            }
        }
        return true;
    }
    false
}

fn click_menu(app: &mut App, col: u16, row: u16, _w: u16, _h: u16) -> bool {
    if let Some(m_idx) = app.menu_open {
        let (x0, ilen, mw) = dropdown_bounds(app, m_idx);
        if row >= 2 && row < 2 + ilen as u16 && col >= x0 && col < x0 + mw { let idx = (row - 2) as usize; if !(m_idx == 2 && idx == ilen.saturating_sub(3)) { app.menu_item = idx; app.execute_menu_item(); } }
        else { app.menu_open = None; }
        return true;
    }
    false
}


fn click_dir_picker(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if let Some((_, ref items, ref mut cur)) = app.dir_picker {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::DIR_PICKER_PCT, w, h);
        if !in_box(col, row, (x0, y0, mw, mh)) { app.dir_picker = None; return true; }
        if row > y0 && row + 1 < y0 + mh { let idx = (row - y0 - 1) as usize; if let Some((_, next_p)) = items.get(idx).cloned() { *cur = idx; app.load_dir_picker(next_p); } }
        return true;
    }
    false
}

fn click_config(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if let Some((ref mut cat, ref mut sel_row)) = app.config_modal {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::CONFIG_PCT, w, h);
        if !in_box(col, row, (x0, y0, mw, mh)) { app.config_modal = None; return true; }
        let ry = row.saturating_sub(y0 + 1);
        if col < x0 + 18 { if row > y0 && ry <= 4 { *cat = ry as usize; *sel_row = 0; } }
        else if *cat == 0 && (1..=2).contains(&ry) { *sel_row = (ry - 1) as usize; if ry == 1 { app.archive_fmt = if app.archive_fmt == "7z" { "zip".into() } else { "7z".into() }; } else { app.archive_lvl = (app.archive_lvl + 1) % 3; } app.save_cfg(); }
        else if *cat == 2 && (1..=4).contains(&ry) { let idx = (ry - 1) as usize; *sel_row = idx; app.cargo_verbose[idx] = (app.cargo_verbose[idx] + 1) % 3; app.save_cfg(); }
        else if *cat == 4 && ry == 1 { *sel_row = 0; app.auto_send = !app.auto_send; app.save_cfg(); app.status_message = if app.auto_send { "🤖 Auto-envoi retour : ON" } else { "🤖 Auto-envoi retour : OFF" }.into(); if app.auto_send { app.splash_info.positive("Auto-envoi retour ON"); } else { app.splash_info.negative("Auto-envoi retour OFF"); } }
        else if *cat == 3 && ry == 1 { let l = app.github_user.chars().count(); app.config_gh_edit = Some((app.github_user.clone(), l)); }
        else if *cat == 1 && (1..=3).contains(&ry) { *sel_row = (ry - 1) as usize; app.dir_picker_target = (ry - 1) as u8; let d = match ry { 1 => app.projects_dir.clone(), 2 => app.archive_dir.clone(), _ => app.export_dir.clone() }; app.load_dir_picker(d); }
        return true;
    }
    false
}

fn click_git(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if let Some((tab, ed, _, _)) = app.git_dialog.clone() {
        if ed && tab == GitTab::Commit { let (ex0, ey0, emw, emh) = mrect_pct(crate::ui::EDITOR_PCT, w, h); if !in_box(col, row, (ex0, ey0, emw,
            emh)) { if app.commit_cursor >= app.saved_commits.len() { app.commit_cursor = app.saved_commits.len().saturating_sub(1); } app.git_dialog = Some((GitTab::Commit, false, String::new(), 0));
            } return true; }
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::GIT_PCT, w, h); if !in_box(col, row, (x0, y0, mw, mh)) { app.save_workflow_if_changed(); app.git_dialog = None; return true; }
        let ry = row.saturating_sub(y0 + 1) as usize;
        if git_tab_click(app, col, x0, ry) {}
        else if !ed {
            match tab {
                GitTab::Init => { app.git_init_action(); }
                GitTab::Status => {
                    app.git_right_focus = true;
                    if row == y0 + 1 && col > x0 + 23 && col < x0 + mw.saturating_sub(1) {
                        let rx_w = mw.saturating_sub(25).max(1);
                        let rel = col - (x0 + 24);
                        let c_idx = if rel < rx_w * 12 / 100 {
                            0
                        } else if rel < rx_w * 60 / 100 {
                            1
                        } else if rel < rx_w * 74 / 100 {
                            2
                        } else {
                            3
                        };
                        app.sort_git_status(c_idx);
                    } else if row >= y0 + 3 {
                        let idx = app.git_status_scroll + (row - (y0 + 3)) as usize;
                        app.toggle_git_stage_at(idx);
                    }
                }
                GitTab::Push => { app.git_hold_start(GitTab::Push); }
                GitTab::Pull => app.run_git_preset(tab),
                GitTab::Commit => {
                    app.git_right_focus = true;
                    let pane_h = mh.saturating_sub(6).max(8);
                    let cv = crate::modals::build_commit_view(app, mw.saturating_sub(23), pane_h);
                    if !app.saved_commits.is_empty() && row == y0 + cv.btn_y_offset {
                        let rx_mid = x0 + 23 + mw.saturating_sub(23) / 2;
                        if col < rx_mid { app.export_commits_to_ram(); }
                        else { app.git_hold_start(GitTab::Commit); }
                        return true;
                    } else if row > y0 && col >= x0 + mw.saturating_sub(6) {
                        if let Some(&(idx, true)) = cv.row_map.get((row - (y0 + 1)) as usize) {
                            app.commit_cursor = idx;
                            app.remove_saved_commit();
                            return true;
                        }
                    }
                }
                GitTab::Workflows => {
                    app.git_right_focus = true;
                    if col >= x0 + 23 && row >= y0 + 5 {
                        let (possible, present) = app.wf_lists();
                        let cw = (((mw.saturating_sub(23)) as usize)
                            .saturating_sub(6) / 3).max(14) as u16;
                        let wcol = ((col.saturating_sub(x0 + 25)) / cw).min(2);
                        let idx = (row - (y0 + 5)) as usize;
                        app.wf_col = wcol as u8;
                        app.wf_cursor = idx.min(match wcol { 2 => 2, 1 => present.len().saturating_sub(1), _ => possible.len().saturating_sub(1) });
                        if wcol == 2 {
                            let fmts = ["zip", "tar", "arch"];
                            if let Some(f) = fmts.get(idx) {
                                let n = f.to_string();
                                if !app.wf_formats.remove(&n) {
                                    app.wf_formats.insert(n);
                                }
                            }
                        } else if let Some((n, _, _, _, _)) =
                            (if wcol == 1 { &present } else { &possible })
                                .get(idx).cloned() {
                            if !app.wf_checked.remove(&n) {
                                app.wf_checked.insert(n);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        return true;
    }
    false
}

fn click_archive(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.archive_modal.is_some() {
        let (x0, y0, mw, mh, lh) = crate::modals::archive_popup_box(app, w, h);
        if !in_box(col, row, (x0, y0, mw, mh)) { app.archive_modal = None; }
        else if row == y0 + 6 { if col < x0 + mw / 3 { app.restore_hold = None; app.confirm_project_archive(); } else if col < x0 + mw * 2 / 3 && !app.archive_list.is_empty() { app.archive_btn = 1;
            app.restore_hold = Some(std::time::Instant::now()); } else { app.restore_hold = None; app.archive_modal = None; } }
        else if !app.archive_list.is_empty() && row >= y0 + 8 && row < y0 + 8 + lh { let skip = app.archive_cursor.saturating_sub((lh as usize).saturating_sub(1));
            let idx = skip + (row - (y0 + 8)) as usize; if idx < app.archive_list.len() { app.archive_cursor = idx; if col >= x0 + mw.saturating_sub(7) { app.delete_selected_archive(); } } }
        return true;
    }
    false
}

fn click_export(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.modal == Some(crate::app::Modal::Export) {
        let (x0, y0, mw, mh) = mrect_pct(crate::ui::EXPORT_PCT, w, h);
        if row + 1 == y0 + mh && col >= x0 && col < x0 + mw {
            app.include_directives = !app.include_directives;
        } else if let Some(idx) = list_modal_index(col, row, w, h, (crate::ui::EXPORT_PCT, app.nodes.len(), app.export_cursor, 1)) {
            app.export_cursor = idx;
            app.toggle_export_check(idx);
        } else if !in_box(col, row, (x0, y0, mw, mh)) {
            app.modal = None;
        } return true;
    }
    false
}

fn click_log(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.modal == Some(crate::app::Modal::Log) { if let Some(idx) = list_modal_index(col, row, w, h, (crate::ui::LOG_PCT, app.cmd_logs.len(), app.log_cursor, 3)) { app.log_cursor = idx; app.toggle_log_expand(None);
        } else if !in_box(col, row, mrect_pct(crate::ui::LOG_PCT, w, h)) { app.modal = None; app.log_expanded = None; app.log_scroll = 0; app.unseen_logs.clear(); } return true; }
    false
}

fn click_cargo(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.modal == Some(crate::app::Modal::Cargo) {
        if app.cargo_output.is_some() {
            let (x0, y0, mw, mh) = mrect_pct(crate::ui::CARGO_OUT_PCT, w, h); let ok = app.cargo_output.as_ref().map(|(_, ok, _)| *ok).unwrap_or(false) && app.cargo_running.is_none();
            if app.cargo_running.is_none() && row + 1 == y0 + mh && col >= x0 && col < x0 + mw {
                if let Some((c, _, out)) = app.cargo_output.clone() {
                    let can_fix = !ok && crate::autofix::repair_cargo_error(&out, &c).is_some();
                    let items = crate::modals::cargo_bottom_buttons(&c, ok, can_fix);
                    let tw_b: usize = items.iter().map(|(_, l)| l.chars().count()).sum::<usize>() + items.len().saturating_sub(1) * 3;
                    let mut cx = x0 + (mw.saturating_sub(tw_b as u16)) / 2;
                    for (i, (act, lbl)) in items.iter().enumerate() {
                        if i > 0 {
                            cx += 3;
                        } let bw = lbl.chars().count() as u16;
                        if col >= cx && col < cx + bw {
                            match act {
                                'c' => app.copy_cargo_output(), 'g' if ok => { app.cargo_output = None; app.modal = None; app.run_git_preset(crate::git::GitTab::Push); } 'b' => {
                                    app.cargo_output = None;
                                } 'r' if ok => app.execute_built_binary(false), 'p' if ok => app.execute_built_binary(true), 'u' if ok => {
                                    app.cargo_cursor = 2;
                                    app.run_selected_cargo();
                                } 'm' if ok => {
                                    app.cargo_output = None;
                                    app.open_makepkg_modal();
                                } 'r' => app.launch_custom_cargo(c), 'a' => {
                                    app.try_autofix_cargo();
                                } _ => {
                                }
                            } break;
                        } cx += bw;
                    }
                }
            } else if !in_box(col, row, (x0, y0, mw, mh)) {
                if app.cargo_running.is_some() {
                    app.confirm_cancel_cargo = true;
                } else {
                    app.cancel_cargo();
                }
            }
            
        } else {
            let (x0, y0, mw, mh) = frect(crate::ui::CARGO_SIZE, w, h);
            if col > x0 && col < x0 + mw.saturating_sub(1) && row >= y0 + 2 && row < y0 + 6 { app.cargo_cursor = (row - (y0 + 2)) as usize; app.run_selected_cargo(); }
            else if !in_box(col, row, (x0, y0, mw, mh)) { app.modal = None; }
        }
        return true;
    }
    false
}

fn click_todo(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.modal == Some(crate::app::Modal::Todo) { if let Some(idx) = list_modal_index(col, row, w, h, (crate::ui::TODO_PCT, app.todo_items.len(), app.todo_cursor, 3)) { app.todo_cursor = idx; } else if !in_box(col, row, mrect_pct(crate::ui::TODO_PCT, w, h)) { app.modal = None; } return true; }
    false
}

fn click_clip(app: &mut App, col: u16, row: u16, w: u16, h: u16) -> bool {
    if app.clip_viewer.is_some() { let (x0, y0, mw, mh) = mrect_pct(crate::ui::CLIP_PCT, w, h); if !in_box(col, row, (x0, y0, mw, mh)) { app.clip_viewer = None; } return true; }
    false
}
