use super::{config_cat_rows, cycle, edit_line_key};
use crate::git::GitTab;
use crate::app::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(super) fn handle_modal_key(app: &mut App, k: KeyEvent) -> bool {
    if let Some(cur) = app.startup_picker { match k.code { KeyCode::Esc => { let dir = app.root_dir.clone(); app.startup_picker = None; app.switch_project(dir); } KeyCode::Up => app.startup_picker = Some(cycle(cur, app.projects_cache.len(), -1)), KeyCode::Down => app.startup_picker = Some(cycle(cur, app.projects_cache.len(), 1)), KeyCode::Enter => { if let Some((_, dir)) = app.projects_cache.get(cur).cloned() { app.startup_picker = None; app.switch_project(dir); } } _ => {} } return true; }
    if let Some(c) = app.makepkg_modal { match k.code { KeyCode::Esc | KeyCode::Char('q'|'Q') => app.makepkg_modal = None, KeyCode::Up => app.makepkg_modal = Some(cycle(c, 4, -1)), KeyCode::Down => app.makepkg_modal = Some(cycle(c, 4, 1)), KeyCode::Char('1') => { app.makepkg_modal = None; app.run_makepkg_install(0); } KeyCode::Char('2') => { app.makepkg_modal = None; app.run_makepkg_install(1); } KeyCode::Char('3') => { app.makepkg_modal = None; app.run_makepkg_install(2); } KeyCode::Char('4') => { app.makepkg_modal = None; app.install_desktop_only(); } KeyCode::Enter => { app.makepkg_modal = None; if c == 3 { app.install_desktop_only(); } else { app.run_makepkg_install(c); } } _ => {} } return true; }
    if let Some((ref mut txt, ref mut cur)) = app.destroy_project_modal { match k.code { KeyCode::Esc => { app.destroy_project_modal = None; } KeyCode::Enter => { if txt.trim() == "YES" { app.execute_destroy_project(); } } _ => { edit_line_key(&k, txt, cur, false); } } return true; }
    if app.confirm_cancel_cargo { match k.code { KeyCode::Enter | KeyCode::Char('o' | 'O' | 'y' | 'Y') => app.cancel_cargo(), _ => { app.confirm_cancel_cargo = false; } } return true; }
    if let Some(m) = app.menu_open {
        let sep_idx = if m == 2 { Some(app.projects_cache.len().max(1)) } else { None };
        let len = if let Some(s) = sep_idx { s + 2 } else { App::menu_items(m).len() };
        match k.code { KeyCode::Esc => { app.menu_open = None; app.menu_search.clear(); } KeyCode::Backspace if m != 2 => app.menu_backspace(), KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::ALT) => match c.to_ascii_lowercase() as u32 { 116 => app.open_menu(0), 97 => app.open_menu(1), 112 => app.open_menu(2), 103 => app.open_git_dialog(), 99 => app.open_menu(4), _ => {} }, KeyCode::Char(c) if m != 2 && c.is_alphabetic() && !k.modifiers.contains(KeyModifiers::CONTROL) => app.menu_typeahead(c), KeyCode::Left => app.open_menu((m + 2) % 3), KeyCode::Right => app.open_menu((m + 1) % 3), KeyCode::Up => { app.menu_item = cycle(app.menu_item, len, -1); if Some(app.menu_item) == sep_idx { app.menu_item = cycle(app.menu_item, len, -1); } } KeyCode::Down => { app.menu_item = cycle(app.menu_item, len, 1); if Some(app.menu_item) == sep_idx { app.menu_item = cycle(app.menu_item, len, 1); } } KeyCode::Enter => app.execute_menu_item(), _ => {} }
        return true;
    }
    if let Some((dir, items, cur)) = app.dir_picker.clone() {
        match k.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => { app.dir_picker = None; }
            KeyCode::Up => { if let Some((_, _, ref mut c)) = app.dir_picker { *c = c.saturating_sub(1); } }
            KeyCode::Down => { if let Some((_, ref it, ref mut c)) = app.dir_picker { if *c + 1 < it.len() { *c += 1; } } }
            KeyCode::Left => { if let Some(p) = dir.parent() { app.load_dir_picker(p.to_path_buf()); } }
            KeyCode::Right | KeyCode::Enter => { if let Some((_, p)) = items.get(cur) { app.load_dir_picker(p.clone()); } }
            KeyCode::Char(' ') => { app.apply_dir_picker(dir.clone()); } _ => {}
        }
        return true;
    }
    if let Some((ref mut txt, ref mut cur)) = app.config_gh_edit {
        match k.code {
            KeyCode::Esc => { app.config_gh_edit = None; }
            KeyCode::Enter => { let u = txt.trim().to_string(); app.config_gh_edit = None; app.github_user = u.clone(); app.save_cfg(); if !u.is_empty() && crate::git::is_repo(&app.root_dir) { let url = format!("https://github.com/{u}/{}.git", app.project_bin_name()); let _ = crate::git::set_remote(&app.root_dir, &url); app.git_remote_cache = crate::git::remote_url(&app.root_dir); } app.status_message = format!("✓ Utilisateur GitHub : {}", app.github_user); }
            _ => { edit_line_key(&k, txt, cur, false); }
        }
        return true;
    }
    if let Some((mut cat, mut row)) = app.config_modal {
        let max_r = config_cat_rows(cat); let mut close = false;
        match k.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => { close = true; } KeyCode::Tab => { cat = (cat + 1) % 5; row = 0; }
            KeyCode::Up => row = cycle(row, max_r, -1), KeyCode::Down => row = cycle(row, max_r, 1),
            KeyCode::Enter | KeyCode::Char(' ') if cat == 0 => { app.set_sound_mode(row as u8); }
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if cat == 1 && row == 0 => { app.archive_fmt = if app.archive_fmt == "7z" { "zip".into() } else { "7z".into() }; app.save_cfg(); }
            KeyCode::Left if cat == 1 && row == 1 => { app.archive_lvl = if app.archive_lvl == 0 { 2 } else { app.archive_lvl - 1 }; app.save_cfg(); }
            KeyCode::Right | KeyCode::Char(' ') if cat == 1 && row == 1 => { app.archive_lvl = (app.archive_lvl + 1) % 3; app.save_cfg(); }
            KeyCode::Left if cat == 3 => { let i = row.min(3); app.cargo_verbose[i] = if app.cargo_verbose[i] == 0 { 2 } else { app.cargo_verbose[i] - 1 }; app.save_cfg(); }
            KeyCode::Right | KeyCode::Char(' ') if cat == 3 => { let i = row.min(3); app.cargo_verbose[i] = (app.cargo_verbose[i] + 1) % 3; app.save_cfg(); }
            KeyCode::Enter | KeyCode::Char(' ') if cat == 4 => { let l = app.github_user.chars().count(); app.config_gh_edit = Some((app.github_user.clone(), l)); }
            KeyCode::Enter | KeyCode::Char(' ') if cat == 2 => { app.dir_picker_target = row as u8; let d = match row { 0 => app.projects_dir.clone(), 1 => app.archive_dir.clone(), _ => app.export_dir.clone() }; app.load_dir_picker(d); } _ => {}
        }
        app.config_modal = if close { None } else { Some((cat, row)) }; return true;
    }
    if let Some((ref rows, cur, col)) = app.crates_modal.clone() {
        let (mut nc, mut ncol, mut close) = (cur, col, false);
        match k.code {
            KeyCode::Esc | KeyCode::F(4) | KeyCode::Char('q' | 'Q') => { close = true; }
            KeyCode::Up => { let (r2, c2) = crate::crates_upd::crates_move_row(rows, nc, ncol, -1); nc = r2; ncol = c2; }
            KeyCode::Down => { let (r2, c2) = crate::crates_upd::crates_move_row(rows, nc, ncol, 1); nc = r2; ncol = c2; }
            KeyCode::Left => { if let Some(r) = rows.get(nc) { ncol = crate::crates_upd::next_valid_col(r, ncol, -1); } }
            KeyCode::Right => { if let Some(r) = rows.get(nc) { ncol = crate::crates_upd::next_valid_col(r, ncol, 1); } }
            KeyCode::Enter | KeyCode::Char(' ') => { app.apply_crate_col(); return true; }
            KeyCode::Char('r' | 'R') => { app.open_crates_modal(); return true; } _ => {}
        }
        app.crates_modal = if close { None } else { Some((rows.clone(), nc, ncol)) }; return true;
    }
    if let Some((ref mut tab, ref mut ed, ref mut txt, ref mut cur)) = app.git_dialog {
        let is_repo = app.git_is_repo_cache;
        if *ed {
            match k.code {
                KeyCode::Esc => { *ed = false; txt.clear(); *cur = 0; if app.commit_cursor >= app.saved_commits.len() { app.commit_cursor = app.saved_commits.len().saturating_sub(1); } }
                KeyCode::Enter => { let t_val = txt.clone(); *ed = false; txt.clear(); *cur = 0; app.update_saved_commit(t_val); }
                _ => { edit_line_key(&k, txt, cur, true); }
            }
            return true;
        }
        match k.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => { app.git_hold = None; app.git_dialog = None; app.git_status_data = None; }
            KeyCode::Char('1') if *tab == GitTab::Status => app.sort_git_status(0),
            KeyCode::Char('2') if *tab == GitTab::Status => app.sort_git_status(1),
            KeyCode::Char('3') if *tab == GitTab::Status => app.sort_git_status(2),
            KeyCode::Char('4') if *tab == GitTab::Status => app.sort_git_status(3),
            KeyCode::Up if app.git_right_focus && *tab == GitTab::Status => { app.git_stage_cursor = app.git_stage_cursor.saturating_sub(1); if app.git_stage_cursor < app.git_status_scroll { app.git_status_scroll = app.git_stage_cursor; } }
            KeyCode::Down if app.git_right_focus && *tab == GitTab::Status => { if let Some((_, ref rows, _, _)) = app.git_status_data { if app.git_stage_cursor + 1 < rows.len() { app.git_stage_cursor += 1; } } }
            KeyCode::Char(' ') if *tab == GitTab::Status => app.toggle_git_stage_at(app.git_stage_cursor),
            KeyCode::Char('a' | 'A') if *tab == GitTab::Status => app.toggle_all_git_stage(),
            KeyCode::Right if app.git_right_focus && *tab == GitTab::Commit && !app.saved_commits.is_empty() => { app.commit_expanded = Some(app.commit_cursor); }
            KeyCode::Left if app.git_right_focus && *tab == GitTab::Commit && app.commit_expanded.is_some() => { app.commit_expanded = None; }
            KeyCode::Right => { app.git_right_focus = true; } KeyCode::Left => { app.git_right_focus = false; } KeyCode::Tab => { app.git_right_focus = !app.git_right_focus; }
            KeyCode::Up if app.git_right_focus && *tab == GitTab::Commit && !app.saved_commits.is_empty() => { app.commit_expanded = None; app.commit_cursor = cycle(app.commit_cursor, app.saved_commits.len(), 1); }
            KeyCode::Down if app.git_right_focus && *tab == GitTab::Commit && !app.saved_commits.is_empty() => { app.commit_expanded = None; app.commit_cursor = cycle(app.commit_cursor, app.saved_commits.len(), -1); }
            KeyCode::Up => { app.git_right_focus = false; *tab = tab.step(is_repo, -1); }
            KeyCode::Down => { app.git_right_focus = false; *tab = tab.step(is_repo, 1); }
            KeyCode::Delete | KeyCode::Backspace if *tab == GitTab::Commit && !app.saved_commits.is_empty() => { app.remove_saved_commit(); }
            KeyCode::Char('c' | 'C') if *tab == GitTab::Commit => { app.export_commits_to_ram(); return true; }
            KeyCode::Char('n' | 'N') if *tab == GitTab::Commit => { app.commit_expanded = None; app.commit_cursor = app.saved_commits.len(); *ed = true; txt.clear(); *cur = 0; }
            KeyCode::Char('e' | 'E') if *tab == GitTab::Commit && !app.saved_commits.is_empty() => { *txt = app.saved_commits.get(app.commit_cursor).cloned().unwrap_or_default(); *cur = txt.chars().count(); *ed = true; return true; }
            KeyCode::Char(' ') if *tab == GitTab::Commit && !app.saved_commits.is_empty() => { app.git_hold.get_or_insert_with(|| (GitTab::Commit, std::time::Instant::now())); return true; }
            KeyCode::Char(c) if c == char::from(32) && *tab == GitTab::Push => { app.git_hold.get_or_insert_with(|| (GitTab::Push, std::time::Instant::now())); }
            KeyCode::Enter => match *tab {
                GitTab::Commit if !app.saved_commits.is_empty() => { app.commit_expanded = if app.commit_expanded == Some(app.commit_cursor) { None } else { Some(app.commit_cursor) }; return true; }
                GitTab::Init => { app.git_dialog = None; match crate::git::init_repo(&app.root_dir) { Ok(m) => { app.git_is_repo_cache = true; app.rebuild_tree(); app.status_message = m; } Err(e) => app.status_message = format!("✗ {e}") } }
                GitTab::Push => { app.git_hold.get_or_insert_with(|| (GitTab::Push, std::time::Instant::now())); }
                GitTab::Pull => { app.run_git_preset(GitTab::Pull); }
                _ => {}
            },
            _ => {}
        }
        return true;
    }
    if let Some((_, _, ref mut suffix, ref mut cursor, _)) = app.archive_modal {
        let len = suffix.chars().count(); *cursor = (*cursor).min(len);
        match k.code {
            KeyCode::Esc => { app.restore_hold = None; app.archive_modal = None; } KeyCode::Enter => match app.archive_btn { 0 => { app.restore_hold = None; app.confirm_project_archive(); } 1 if !app.archive_list.is_empty() => { app.restore_hold.get_or_insert_with(std::time::Instant::now); } _ => { app.restore_hold = None; app.archive_modal = None; } }, KeyCode::Char('r' | 'R') if k.modifiers.contains(KeyModifiers::ALT) && !app.archive_list.is_empty() => { app.restore_hold.get_or_insert_with(std::time::Instant::now); }
            KeyCode::Left => { app.archive_btn = if app.archive_btn == 0 { 2 } else if app.archive_btn == 2 && app.archive_list.is_empty() { 0 } else { app.archive_btn - 1 }; } KeyCode::Right => { app.archive_btn = if app.archive_btn == 2 { 0 } else if app.archive_btn == 0 && app.archive_list.is_empty() { 2 } else { app.archive_btn + 1 }; }
            KeyCode::Up => { app.archive_cursor = app.archive_cursor.saturating_sub(1); } KeyCode::Down => { if app.archive_cursor + 1 < app.archive_list.len() { app.archive_cursor += 1; } }
            KeyCode::Delete if *cursor >= len => { app.delete_selected_archive(); } _ => { edit_line_key(&k, suffix, cursor, false); }
        }
        return true;
    }
    if let Some((is_new, ref mut txt, ref mut cur)) = app.todo_edit {
        match k.code { KeyCode::Esc => { app.todo_edit = None; } KeyCode::Enter => { let (nw, tv) = (is_new, txt.clone()); app.todo_edit = None; app.save_todo_edit(nw, tv); } _ => { edit_line_key(&k, txt, cur, true); } }
        return true;
    }
    if app.todo_viewer_open {
        let len = app.todo_items.len();
        match k.code {
            KeyCode::Esc | KeyCode::F(5) | KeyCode::Char('q' | 'Q') => { app.todo_viewer_open = false; app.todo_expanded = None; }
            KeyCode::Up => App::nav_expandable(&mut app.todo_cursor, app.todo_expanded, &mut app.todo_scroll, len, -1),
            KeyCode::Down => App::nav_expandable(&mut app.todo_cursor, app.todo_expanded, &mut app.todo_scroll, len, 1),
            KeyCode::Right if len > 0 => { app.todo_scroll = app.todo_cursor; app.todo_expanded = Some(app.todo_cursor); }
            KeyCode::Left => { app.todo_expanded = None; }
            KeyCode::Enter if len > 0 => { app.promote_todo_to_commit(); app.todo_expanded = None; }
            KeyCode::Char('n' | 'N') => { app.todo_edit = Some((true, String::new(), 0)); }
            KeyCode::Char('e' | 'E') if len > 0 => { let cur_t = app.todo_items[app.todo_cursor].clone(); let l = cur_t.chars().count(); app.todo_edit = Some((false, cur_t, l)); }
            KeyCode::Delete => { app.remove_todo(); app.todo_expanded = None; } _ => {}
        }
        return true;
    }
    if app.log_viewer_open {
        let len = app.cmd_logs.len();
        match k.code {
            KeyCode::Esc | KeyCode::F(3) | KeyCode::Char('q' | 'Q') => { app.log_viewer_open = false; app.log_expanded = None; app.log_scroll = 0; app.unseen_logs.clear(); }
            KeyCode::Up => App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, len, -1),
            KeyCode::Down => App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, len, 1),
            KeyCode::PageUp => App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, len, -12),
            KeyCode::PageDown => App::nav_expandable(&mut app.log_cursor, app.log_expanded, &mut app.log_scroll, len, 12),
            KeyCode::Right => app.toggle_log_expand(Some(true)), KeyCode::Left => app.toggle_log_expand(Some(false)), KeyCode::Enter | KeyCode::Char(' ') => app.toggle_log_expand(None),
            KeyCode::Char('a' | 'A') => app.autofix_selected_log(), KeyCode::Char('r' | 'R') => app.replay_selected_log(), KeyCode::Char('f' | 'F') => app.force_replay_selected_log(), KeyCode::Char('z' | 'Z') => app.revert_selected_log(),
            KeyCode::Char('c' | 'C') => app.copy_selected_log_error(),
            KeyCode::Delete => { app.delete_selected_log(); app.log_expanded = None; app.log_scroll = 0; } _ => {}
        }
        return true;
    }
    if app.clip_viewer.is_some() { match k.code { KeyCode::F(2) => app.toggle_clip_viewer(), KeyCode::Esc | KeyCode::Char('q' | 'Q') => app.clip_viewer = None, KeyCode::Up => app.clip_scroll = app.clip_scroll.saturating_sub(1), KeyCode::Down => app.clip_scroll += 1, KeyCode::PageUp => app.clip_scroll = app.clip_scroll.saturating_sub(15), KeyCode::PageDown => app.clip_scroll += 15, _ => {} } return true; }
    if app.export_modal_open { let sh = k.modifiers.contains(KeyModifiers::SHIFT); match k.code { KeyCode::Esc | KeyCode::Char('q' | 'Q') => app.export_modal_open = false, KeyCode::Up => app.export_move(-1, sh), KeyCode::Down => app.export_move(1, sh), KeyCode::Char(' ') => app.toggle_export_check(app.export_cursor), KeyCode::Char('d' | 'D') => app.include_directives = !app.include_directives, KeyCode::Char('a' | 'A') if k.modifiers.contains(KeyModifiers::CONTROL) => app.toggle_all_export(), KeyCode::Enter if k.modifiers.contains(KeyModifiers::CONTROL) => app.run_source_to_ram(), KeyCode::Char('c' | 'C') => app.run_source_to_ram(), KeyCode::Enter => app.run_source_to_text(), _ => {} } return true; }
    if app.cargo_modal_open {
        if app.cargo_output.is_some() {
            let ok = app.cargo_output.as_ref().map(|(_, ok, _)| *ok).unwrap_or(false) && app.cargo_running.is_none();
            match k.code {
                KeyCode::Esc | KeyCode::Char('q' | 'Q') => { if app.cargo_running.is_some() { app.confirm_cancel_cargo = true; } else { app.cancel_cargo(); } } KeyCode::Backspace => app.cargo_output = None,
                KeyCode::Up => app.cargo_scroll = app.cargo_scroll.saturating_sub(1), KeyCode::Down => app.cargo_scroll += 1, KeyCode::PageUp => app.cargo_scroll = app.cargo_scroll.saturating_sub(15), KeyCode::PageDown => app.cargo_scroll += 15,
                KeyCode::Char('c' | 'C') => app.copy_cargo_output(),
                KeyCode::Char('r' | 'R') if ok && app.cargo_output.as_ref().map(|(c, _, _)| c.starts_with("cargo build")).unwrap_or(false) => app.execute_built_binary(false),
                KeyCode::Char('a' | 'A') if !ok && app.cargo_running.is_none() => { app.try_autofix_cargo(); }
                KeyCode::Char('r' | 'R') if app.cargo_running.is_none() => { if let Some((c, _, _)) = app.cargo_output.clone() { app.launch_custom_cargo(c); } }
                KeyCode::Char('p' | 'P') if ok && app.cargo_output.as_ref().map(|(c, _, _)| c == "git commit").unwrap_or(false) => { app.cargo_output = None; app.cargo_modal_open = false; app.run_git_preset(crate::git::GitTab::Push); }
                KeyCode::Char('p' | 'P') if ok && app.cargo_output.as_ref().map(|(c, _, _)| c.starts_with("cargo build")).unwrap_or(false) => app.execute_built_binary(true),
                KeyCode::Char('b' | 'B') if ok && !app.cargo_output.as_ref().map(|(c, _, _)| c.starts_with("cargo build")).unwrap_or(false) => { app.cargo_cursor = 2; app.run_selected_cargo(); } _ => {}
            }
        } else {
            match k.code {
                KeyCode::Esc | KeyCode::Char('q' | 'Q') => app.cargo_modal_open = false,
                KeyCode::Up => app.cargo_cursor = cycle(app.cargo_cursor, 4, -1), KeyCode::Down => app.cargo_cursor = cycle(app.cargo_cursor, 4, 1),
                KeyCode::Enter => app.run_selected_cargo(),
                KeyCode::Char('k' | 'K') => { app.cargo_cursor = 0; app.run_selected_cargo(); } KeyCode::Char('y' | 'Y') => { app.cargo_cursor = 1; app.run_selected_cargo(); } KeyCode::Char('b' | 'B') => { app.cargo_cursor = 2; app.run_selected_cargo(); } KeyCode::Char('t' | 'T') => { app.cargo_cursor = 3; app.run_selected_cargo(); } _ => {}
            }
        }
        return true;
    }
    false
}
