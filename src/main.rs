//! Boucle principale, evenements, commandes du presse-papiers.
//! Pieges : deduplication par hash, une commande deja lancee ne
//! repart pas seule, balise de relance prevue. Une seule instance.
mod app; mod package; mod autofix; mod crates_upd; mod git; mod clipboard; mod estimation; mod input; mod modals; mod theme; mod ui; mod splash_info;
mod toplevel;
mod atspi_focus;
use app::{App, CargoMsg};
use clipboard::ClipEvent;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::execute;
use std::os::unix::process::CommandExt;
use std::{env, io::{self, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};

fn init_terminal() -> ratatui::DefaultTerminal {
    let term = ratatui::init();
    let _ = execute!(io::stdout(), EnableMouseCapture);
    let _ = execute!(io::stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES));
    let _ = write!(io::stdout(), "\u{1b}[?1004h\u{1b}[?1003h\u{1b}[?1006h");
    let _ = io::stdout().flush();
    term
}

fn restore_terminal() {
    let _ = write!(io::stdout(), "\u{1b}[?1003l\u{1b}[?1006l\u{1b}[?1004l\u{1b}[?2004l\u{1b}[<u\u{1b}[=0;1u");
    let _ = io::stdout().flush();
    let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags); let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
}

fn lock_path() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(env::temp_dir).join("sourcerer.lock")
}

fn acquire_single_instance() -> bool {
    let lp = lock_path();
    if let Ok(pid_s) = std::fs::read_to_string(&lp) {
        let pid = pid_s.trim();
        let alive = !pid.is_empty() && std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim() == "sourcerer").unwrap_or(false);
        if alive { return false; }
        let _ = std::fs::remove_file(&lp);
    }
    std::fs::OpenOptions::new().write(true).create_new(true).open(&lp)
        .and_then(|mut f| write!(f, "{}", std::process::id())).is_ok()
}

fn self_exec_sourcerer(root_dir: &Path) {
    let _ = std::fs::remove_file(lock_path());
    let dbg = clipboard::target_dir("sourcerer").join("debug/sourcerer"); let rel = clipboard::target_dir("sourcerer").join("release/sourcerer");
    let bin = [dbg, rel].into_iter().filter(|p| p.is_file()).max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).or_else(|| env::current_exe().ok().filter(|p| p.is_file()));
    if let Some(bin) = bin {
        restore_terminal();
        let err = Command::new(&bin).current_dir(root_dir).exec();
        eprintln!("Erreur relance : {err}");
    }
}

fn ensure_terminal() {
    use std::io::IsTerminal;
    if io::stdin().is_terminal() && io::stdout().is_terminal() { return; }
    let Ok(exe) = env::current_exe() else { return; };
    let args: Vec<String> = env::args().skip(1).collect();
    let exe_s = exe.display().to_string();
    let env_term = env::var("TERMINAL").unwrap_or_default();
    let class_args: &[&str] = if env_term.ends_with("kitty") || env_term.ends_with("alacritty") { &["--class", "sourcerer"] } else if env_term.ends_with("foot") { &["--app-id", "sourcerer"] } else { &[] };
    if !env_term.is_empty() && Command::new(&env_term).args(class_args).arg(&exe_s).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() { std::process::exit(0); }
    let terms: &[(&str, &[&str])] = &[("foot", &[]), ("kitty", &["--class", "sourcerer"]), ("alacritty", &["-e"]), ("wezterm", &["start", "--"]), ("ghostty", &["-e"]), ("ptyxis", &["--"]), ("gnome-terminal", &["--"]), ("konsole", &["-e"]), ("xterm", &["-e"])];
    for (term, pre) in terms {
        let mut cmd_args: Vec<&str> = pre.to_vec();
        cmd_args.push(&exe_s);
        cmd_args.extend(args.iter().map(String::as_str));
        if Command::new(term).args(&cmd_args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
            std::process::exit(0);
        }
    }
}

fn cleanup_ram_leftovers() -> usize {
    let running = Command::new("pgrep").args(["-f", "makepkg_"]).stdout(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(clipboard::ram_dir()) {
    for e in rd.flatten() {
    let name = e.file_name().to_string_lossy().into_owned();
    let stale = name.starts_with("sourcerer_restore_") || name.starts_with("sourcerer_patch_") || (name.starts_with("makepkg_") && !running);
    if stale && std::fs::remove_dir_all(e.path()).is_ok() {
    n += 1;
    } } } n }

fn main() -> io::Result<()> {
    ensure_terminal();
    if !acquire_single_instance() {
        eprintln!("Sourcerer est déjà en cours d'exécution.");
        return Ok(());
    }
    let cleaned = cleanup_ram_leftovers(); let mut app = App::new(env::current_dir().unwrap_or_else(|_| PathBuf::from("."))); if cleaned > 0 { app.status_message = format!("Résidus RAM nettoyés : {cleaned} dossier(s)"); app.splash_info.positive(format!("Résidus RAM nettoyés : {cleaned}")); }
    clipboard::clear();
    let clip_rx = clipboard::spawn_watcher();
    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        orig_hook(info);
    }));
    let mut term = init_terminal();
    let res = run(&mut term, &mut app, clip_rx);
    app.save_cfg();
    restore_terminal();
    let _ = std::fs::remove_file(lock_path());
    res
}

fn hold_progress(app: &mut App, label: &str, t0: std::time::Instant) -> bool {
    let e = t0.elapsed().as_secs_f64();
    if e >= 2.0 {
    app.splash_info.close_negative();
    true } else {
    let n = ((e / 2.0) * 20.0) as usize;
    app.splash_info.progress(format!("{label} [{}{}] {}%", "█".repeat(n), "░".repeat(20 - n), (e / 2.0 * 100.0) as u32));
    false } }
fn poll_git(app: &mut App) {
    if let Some(ref rx) = app.git_rx {
        if let Ok((ok, lbl, out)) = rx.try_recv() {
            app.git_rx = None;
            app.modal = Some(crate::app::Modal::Cargo); app.cargo_scroll = 0;
            if ok { app.refresh_git_caches(true); if lbl.contains("push") { app.archive_with_suffix("PUSH"); }
            if lbl.contains("commit") { app.saved_commits.clear(); crate::clipboard::save_lines("commits", &app.project_bin_name(), &app.saved_commits); let _ = std::fs::remove_file(app.commit_txt_path()); } }
            app.status_message = if ok { format!("✓ {lbl} terminé") } else { format!("✗ {lbl} en erreur") };
            app.cargo_output = Some((lbl, ok, out));
           
        }
    }
}

fn poll_crates(app: &mut App) {
    if let Some(ref rx) = app.crates_info_rx {
        if let Ok((title, body)) = rx.try_recv() { app.crates_info_rx = None; if app.crates_modal.is_some() { app.crates_info = Some((title, body, 0)); } }
    }
    if let Some(ref rx) = app.crates_rx {
        if let Ok(rows) = rx.try_recv() {
            app.crates_rx = None;
            let (cur, col) = app.crates_modal.as_ref().map(|(_, c, cl)| (*c, *cl)).unwrap_or((0, 0));
            let max_idx = rows.len().saturating_sub(1);
            let idx=cur.min(max_idx); let col=if col==0 { rows.get(idx).map(|r| if r.minor_upd.is_some() {1} else if r.major_bump.is_some() {2} else {0}).unwrap_or(0) } else {col}; if app.crates_modal.is_some() { app.crates_modal = Some((rows, idx, col)); }
        }
    }
}

fn poll_preview_archive(app: &mut App) {
    if let Some(ref rx) = app.preview_archive_rx {
        if let Ok((path, lines)) = rx.try_recv() {
            app.preview_archive_rx = None;
            if app.nodes.get(app.selected_index).map(|n| &n.path) == Some(&path) { app.preview_lines = lines; }
        }
    }
}

fn poll_patch(app: &mut App) {
    if let Some(ref rx) = app.patch_rx {
        if let Ok(res) = rx.try_recv() {
            app.patch_rx = None; let pending = app.patch_pending.take();
            match res {
                Ok((plan, lines)) if app.nodes.get(app.selected_index).map(|n| &n.path) == pending.as_ref() => {
                    app.preview_title = format!("Patch {}", plan.name);
                    app.preview_lines = lines;
                    app.preview_scroll = 0;
                    app.status_message = format!("Patch {} : maintenir Espace 2s, Echap annule", plan.name);
                    app.patch_plan = Some(plan);
                    }
                Ok((plan, _)) => { let _ = std::fs::remove_dir_all(&plan.tmp); }
                Err(e) => { app.splash_info.negative(e.clone()); app.status_message = e; }
            }
        }
    }
}

fn poll_git_open(app: &mut App) {
    if let Some(ref rx) = app.git_open_rx {
        if let Ok((log, status, remote)) = rx.try_recv() {
            app.git_open_rx = None; if let Some(log) = log { app.git_log_cache = log; } app.git_status_data = status; if let Some(remote) = remote { app.git_remote_cache = remote; }
            app.git_staged_set = app.git_status_data.as_ref().map(|(_, r, _, _)| r.iter().filter(|x| !x.5 && x.0 < 5).map(|x| x.4.clone()).collect()).unwrap_or_default();
        }
    }
}

fn poll_restore(app: &mut App) {
    if let Some(ref rx) = app.restore_rx {
        if let Ok((ok, name)) = rx.try_recv() {
            app.restore_rx = None;
            if ok { app.modified_files.clear(); app.sync_mtimes(); app.file_diffs.clear(); app.rebuild_tree(); app.load_selected_preview(); app.status_message = format!("✓ Archive restaurée : {name}"); }
            else { app.status_message = format!("✗ Échec restauration : {name}"); }
           
        }
    }
}

fn poll_archive(app: &mut App) {
    if let Some(ref rx) = app.archive_rx {
        if let Ok((ok, fname, sz)) = rx.try_recv() {
            app.archive_rx = None;
            app.archive_modal = None;
            if ok { app.splash_info.positive("Archive créée"); if app.cargo_output.is_none() { app.status_message = format!("✓ Archive : {fname} ({})", App::fmt_size(sz)); } app.refresh_last_archive(); }
            else { app.status_message = "✗ Échec création archive (7z/zip)".into(); }
           
        }
    }
}

fn poll_cargo(app: &mut App, term: &mut ratatui::DefaultTerminal) {
    if let Some(ref rx) = app.cargo_rx {
        let mut finished = None;
        while let Ok(msg) = rx.try_recv() {
            match msg {
                CargoMsg::Unit => { app.cargo_units += 1; } CargoMsg::FinalPhase => { app.cargo_link_started.get_or_insert_with(std::time::Instant::now); }
                CargoMsg::Line(l) => { if let Some((_, _, ref mut out)) = app.cargo_output { if !out.is_empty() { out.push(char::from(10)); } out.push_str(&l); if out.len() > 262144 { let cut = out.len() / 2; let cut = out[cut..].find(char::from(10)).map(|i| cut + i + 1).unwrap_or(cut); out.drain(..cut); } } }
                CargoMsg::Done(ok) => { finished = Some(ok); }
            }
        }
        if let Some(ok) = finished {
            let elapsed = app.cargo_started.take().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0); let link_elapsed = app.cargo_link_started.take().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
            app.confirm_cancel_cargo = false;
            if let Some(cmd) = app.cargo_running.take() {
                if ok && (cmd.starts_with("cargo build") || cmd.starts_with("cargo run")) { app.modified_files.clear(); app.sync_mtimes(); app.file_diffs.clear(); }
                if ok && cmd.starts_with("cargo build") && elapsed > 0.05 {
                    let (_, loc) = estimation::count_rust_stats(&app.root_dir.join("src"));
                    estimation::save_build_stat(&app.project_bin_name(), elapsed, loc, app.cargo_units, link_elapsed);
                }
                app.status_message = if ok { format!("✓ {cmd} terminé ({elapsed:.2}s)") } else { format!("✗ {cmd} en erreur") };
                if app.crates_backup.is_some() {
                    if !ok && cmd.starts_with("cargo update") { app.rollback_crates(); app.status_message = "✗ Update refusée, Cargo.toml restauré".into(); }
                    else if ok && cmd.starts_with("cargo update") { app.crates_check_pending = true; app.status_message = "✓ Update OK, check de compatibilité...".into(); }
                    else if ok && cmd.starts_with("cargo check") { app.crates_backup = None; app.status_message = "✓ Update compatible, check propre".into(); }
                    else if !ok && cmd.starts_with("cargo check") { app.status_message = "✗ Check KO après update : [B] rollback ou corrige le code".into(); }
                }
               
                if app.cargo_return_pending {
                    app.cargo_return_pending = false;
                    let out_txt = app.cargo_output.as_ref().map(|(_, _, o)| o.clone()).unwrap_or_default();
                    let nl = char::from(10);
                    app.copy(crate::clipboard::Dest::Both, &format!("Retour de {cmd} dans Sourcerer :{nl}{nl}{out_txt}"), None);
                    app.status_message = format!("{cmd} → copié, Ctrl+V dans le chat"); app.splash_info.rainbow("copié, Ctrl+V dans le chat"); app.auto_send_return();
                }
            }
            if ok && app.self_exec_after_build { self_exec_sourcerer(&app.root_dir); }
            app.self_exec_after_build = false; app.cargo_rx = None;
            if let Some((_, ref mut st_ok, ref mut out)) = app.cargo_output {
                *st_ok = ok;
                if out.trim().is_empty() { *out = "✓ Aucun avertissement ni erreur.".into(); }
                app.cargo_scroll = out.lines().count().saturating_sub(term.size().map(|s| (s.height as usize * 70 / 100).saturating_sub(2)).unwrap_or(15));
            }
        }
    }
}

fn run(term: &mut ratatui::DefaultTerminal, app: &mut App, clip_rx: std::sync::mpsc::Receiver<ClipEvent>) -> io::Result<()> {
    let mut window_focused = true;
    let (click_tx, click_rx) = std::sync::mpsc::channel::<std::time::Instant>();
    let (app_tx, app_rx) = std::sync::mpsc::channel::<String>(); crate::toplevel::spawn(app_tx);
    let (focus_tx, focus_rx) = std::sync::mpsc::channel::<String>(); crate::atspi_focus::spawn(focus_tx);
    for (_path, mut dev) in evdev::enumerate() {
        if dev.supported_keys().is_some_and(|k| k.contains(evdev::KeyCode::BTN_LEFT)) {
            let tx = click_tx.clone();
            std::thread::spawn(move || { loop { match dev.fetch_events() { Ok(evs) => { for ev in evs { if ev.event_type() == evdev::EventType::KEY && ev.code() == evdev::KeyCode::BTN_LEFT.code() && ev.value() == 1 { let _ = tx.send(std::time::Instant::now()); } } } Err(_) => break } } });
        }
    }
    while !app.should_quit {
        while let Ok(ev) = clip_rx.try_recv() {
            match ev {
                ClipEvent::ValidCommand { hash, cmd, primary } => {
                    if app.handled_hashes.contains(&hash) { } else if primary {
                        if app.pending_cmd.as_ref().map(|(h, _)| *h) != Some(hash) {
                            app.pending_cmd = Some((hash, cmd)); app.status_message = "Sélection (1er) : confirmer la commande ?".into();
                        }
                    } else if let Some(cargo_cmd) = App::contains_cargo_cmd(&cmd) {
                        let relancer = cmd.trim_start().starts_with("BIP RELANCER"); let auto_ok = cargo_cmd.starts_with("cargo clippy") || cargo_cmd.starts_with("cargo test") || cargo_cmd.starts_with("cargo check");
                        if auto_ok && app.cargo_running.is_none() {
                            app.handled_hashes.insert(hash); clipboard::save_hash(hash);
                            app.cargo_return_pending = relancer || cmd.trim_start().starts_with("BIP RETOUR");
                            app.launch_custom_cargo(cargo_cmd);
                        } else if auto_ok && app.cargo_running.is_some() { app.status_message = format!("Cargo en cours, recopie apres : {cargo_cmd}"); } else if app.cargo_running.is_none() && app.pending_cmd.as_ref().map(|(h, _)| *h) != Some(hash) {
                            app.pending_cmd = Some((hash, cmd)); app.status_message = format!("Confirmer : {cargo_cmd} ?");
                        }
                    }
                    else { let ttl = cmd.lines().next().unwrap_or("").trim().trim_start_matches("BIP").trim().to_string(); app.splash_info.progress(format!("Exécution : {ttl}")); let _ = term.draw(|f| ui::render(f, app)); app.modal = Some(crate::app::Modal::Cargo); app.cargo_output = Some((ttl.clone(), true, format!("$ {cmd}"))); app.cargo_scroll = 0; let _ = term.draw(|f| ui::render(f, app)); app.execute_auto_cmd(hash, cmd);
                    if let Some(l) = app.cmd_logs.first() { app.cargo_output = Some((l.preview.clone(), l.ok, l.error_output.clone())); } }
                }
                ClipEvent::CommitTag { hash, msg } => {
                    app.handled_hashes.insert(hash); clipboard::save_hash(hash); app.add_todo(msg);
                }
                ClipEvent::Incomplete => { app.status_message = "⚠ Bloc incomplet (# BIP manquant)".into(); }
            }
        }
        app.tick = app.tick.wrapping_add(1);
        while let Ok(f) = focus_rx.try_recv() { if let Some(c) = f.strip_prefix("C").and_then(|s| s.parse::<i64>().ok()) { if app.copy_btn_count >= 0 && c > app.copy_btn_count && app.active_app_id.as_deref().is_some_and(|a| a.contains("floorp")) && !app.auto_send_pending { crate::atspi_focus::click_copy(); } app.copy_btn_count = c; } else { app.input_focused = Some(f == "1"); } }
        while let Ok(app_id) = app_rx.try_recv() { if app.auto_send_pending && app.auto_send_ref_app.as_deref().is_some_and(|r| r != app_id) { app.auto_send_click = false; app.auto_send_ref_app = None; app.auto_send_since = None; app.auto_send_delay_ms = 2000; } app.active_app_id = Some(app_id); }
        while let Ok(click_at) = click_rx.try_recv() { if app.auto_send_pending && !window_focused && app.auto_send_armed_at.is_some_and(|a| click_at > a + std::time::Duration::from_millis(300)) { app.auto_send_click = true; app.auto_send_ref_app = app.active_app_id.clone(); app.auto_send_since = None; } }
        if app.auto_send_pending {
            if window_focused { app.auto_send_since = None; app.splash_info.countdown("Retour prêt, va dans le chat pour l envoi".into()); }
            else if app.active_app_id.as_deref().is_some_and(|a| a.contains("floorp")) && app.input_focused == Some(true) { app.fire_auto_send(); }
            else if app.active_app_id.as_deref().is_some_and(|a| a.contains("floorp")) { if !app.auto_focus_tried { app.auto_focus_tried = true; crate::atspi_focus::grab_input(); } app.auto_send_since = None; app.splash_info.countdown("Retour prêt, activation de la saisie".into()); }
            else if !app.auto_send_click { app.auto_send_since = None; app.splash_info.countdown("Retour prêt, clique dans le chat pour armer l envoi".into()); }
            else if app.input_focused == Some(false) { app.auto_send_since = None; app.splash_info.countdown("Retour prêt, clique dans la zone de saisie".into()); }
            else {
                let since = *app.auto_send_since.get_or_insert_with(std::time::Instant::now);
                let restant = std::time::Duration::from_millis(app.auto_send_delay_ms).saturating_sub(since.elapsed());
                app.splash_info.countdown(format!("Envoi du retour dans {:.1} s", restant.as_secs_f32()));
                if restant.is_zero() { app.fire_auto_send(); app.auto_send_delay_ms = 500; app.splash_info.positive("Retour envoyé dans le chat"); }
            }
        }
        if app.tick.is_multiple_of(40) { app.refresh_last_archive(); }
        if app.tick.is_multiple_of(20) && app.cargo_running.is_none() { app.watch_external(); }
        if app.self_exec_now { app.self_exec_now = false; self_exec_sourcerer(&app.root_dir); }
        if app.open_tui_editor {
            app.open_tui_editor = false;
            if let Some(n) = app.nodes.get(app.selected_index) {
                let (bin, cmd, _) = App::editor_bash_cmd(&n.path);
                while event::poll(Duration::ZERO).unwrap_or(false) {
                    let _ = event::read();
                }
                restore_terminal();
                let st = if bin == "xdg-open" {
                    Command::new("bash").args(["-c", &cmd]).status()
                } else {
                    Command::new(&bin).arg(&n.path).status()
                };
                while event::poll(Duration::ZERO).unwrap_or(false) {
                    let _ = event::read();
                }
                *term = init_terminal();
                let _ = term.clear();
                app.refresh_view();
                app.status_message = format!(
                    "Editeur ferme : {:?}", st.map(|s| s.code()));
            }
        }
        if app.preview_drag_dir != 0 {
            let th = term.size().map(|s| s.height).unwrap_or(30);
            let ph = th.saturating_sub(4) as usize;
            let max_s = app.preview_lines.len().saturating_sub(ph);
            if app.preview_drag_dir < 0 && app.preview_scroll > 0 {
                app.preview_scroll -= 1;
                if let Some((s, _)) = app.preview_sel { app.preview_sel = Some((s, app.preview_scroll)); }
            } else if app.preview_drag_dir > 0 && app.preview_scroll < max_s {
                app.preview_scroll += 1;
                let end_idx = app.preview_scroll + ph.saturating_sub(1);
                if let Some((s, _)) = app.preview_sel { app.preview_sel = Some((s, end_idx)); }
            }
        }
        if let Some(t0) = app.cancel_hold { if hold_progress(app, "Annuler la commande", t0) { app.cancel_hold = None; app.cancel_cargo(); } }
        if let Some(t0) = app.patch_hold {
            let e = t0.elapsed().as_secs_f64();
            if e >= 2.0 {
            app.patch_hold = None;
            app.splash_info.close_negative();
            app.apply_patch();
            } else {
            let n = ((e / 2.0) * 20.0) as usize;
            app.splash_info.progress(format!("Appliquer le patch [{}{}] {}%", "█".repeat(n), "░".repeat(20 - n), (e / 2.0 * 100.0) as u32));
            } }
        if let Some(t0) = app.restore_hold { if hold_progress(app, "Restaurer archive", t0) { app.restore_hold = None; app.git_hold = None; app.restore_selected_archive(); } }
        if let Some((gtab, t0)) = app.git_hold { if hold_progress(app, match gtab { crate::git::GitTab::Commit => "Commit", crate::git::GitTab::Push => "Push", _ => "Git" }, t0) { app.git_hold = None;
            match gtab { crate::git::GitTab::Commit => { if let Some(m) = app.saved_commits.get(app.commit_cursor).cloned() { app.git_dialog = None; app.run_commit_msg(&m); } } crate::git::GitTab::Push => {
            if let Some(msg) = app.saved_commits.first().cloned() {
                app.git_dialog = None;
                app.status_message = "⏳ git commit & push en cours...".into(); app.git_rx = Some(crate::git::spawn_git(app.root_dir.clone(), "git commit & push".into(), vec![
                    vec!["add".into(), "-A".into()],
                    vec!["commit".into(), "-m".into(), msg],
                    vec!["push".into(), "-u".into(), "origin".into(), "HEAD".into()],
                ]));
            } else { app.run_git_preset(crate::git::GitTab::Push); }
        } _ => {} } } }

        poll_git(app);
        poll_crates(app);
        poll_restore(app);
        poll_archive(app);
        poll_preview_archive(app);
        poll_patch(app);
        poll_git_open(app);
        poll_cargo(app, term);
        if app.crates_check_pending && app.cargo_running.is_none() { app.crates_check_pending = false; app.launch_custom_cargo("cargo check --color never".into()); }

        let (ctw, cth) = term.size().map(|s| (s.width, s.height)).unwrap_or((100, 30)); app.clamp_scrolls(ctw, cth);
        term.draw(|f| ui::render(f, app))?;
        if event::poll(Duration::from_millis(250))? {
            let (tw, th) = term.size().map(|s| (s.width, s.height)).unwrap_or((100, 30));
            let mut pending_move = None;
            loop {
                match event::read()? {
                    Event::FocusLost => { window_focused = false; app.window_focused = false; pending_move = None; }
                    Event::FocusGained => { window_focused = true; app.window_focused = true; pending_move = None; app.auto_send_delay_ms = 2000; app.auto_send_click = false; }
                    Event::Mouse(me) if matches!(me.kind, crossterm::event::MouseEventKind::Moved) => { if window_focused { pending_move = Some(me); } }
                    Event::Mouse(me) => { if let Some(pm) = pending_move.take() { input::handle_mouse(app, pm, tw, th); } input::handle_mouse(app, me, tw, th); }
                    Event::Key(k) => { pending_move = None;
                        if k.kind == crossterm::event::KeyEventKind::Release {
                            if app.patch_hold.is_some() || app.restore_hold.is_some() || app.git_hold.is_some() || app.cancel_hold.is_some() { app.splash_info.close_negative(); }
                            app.restore_hold = None;
                            app.git_hold = None;
                            app.cancel_hold = None;
                            app.patch_hold = None;
                            } input::handle_key(app, k);
                            }
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? { break; }
            }
            if let Some(pm) = pending_move { input::handle_mouse(app, pm, tw, th); }
        }
    }
    Ok(())
}
