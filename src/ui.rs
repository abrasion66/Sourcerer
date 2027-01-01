//! Rendu principal et constantes de geometrie des modales.
//! Piege : source unique des tailles, mouse.rs les lit ici,
//! ne jamais recopier un pourcentage dans le code souris.
use crate::app::{ActivePane, App};
use crate::modals;
use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyntaxKind { Rust, Cargo, Toml, Markdown }

fn style_segment<'a>(seg: &'a str, kind: SyntaxKind) -> Vec<Span<'a>> {
    let tr = seg.trim_start();
    if kind == SyntaxKind::Cargo {
        if tr.starts_with("error") || seg.contains("error[") || seg.contains("ERREUR") { return vec![Span::styled(seg, Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))]; }
        if tr.starts_with("warning") { return vec![Span::styled(seg, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]; }
        if tr.starts_with("Compiling") || tr.starts_with("Checking") || tr.starts_with("Finished") || tr.starts_with("Running") { return vec![Span::styled(seg, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))]; }
        if tr.starts_with("-->") || tr.starts_with("help:") || tr.starts_with("note:") { return vec![Span::styled(seg, Style::default().fg(Color::Cyan))]; }
        if tr.starts_with("fatal:") || tr.starts_with("error:") || tr.contains("rejected") || tr.contains("denied") { return vec![Span::styled(seg, Theme::err())]; }
        if tr.starts_with("warning:") { return vec![Span::styled(seg, Theme::warn())]; }
        if tr.starts_with("hint:") || tr.starts_with("remote:") { return vec![Span::styled(seg, Theme::info())]; }
        if tr.starts_with("✓") || tr.starts_with("Everything") || tr.starts_with("Already up") || tr.contains("set up to track") || tr.contains(" -> ") { return vec![Span::styled(seg, Theme::ok())]; }
        return vec![Span::styled(seg, Theme::code_text())];
    }
    if kind == SyntaxKind::Toml {
        if tr.starts_with('#') { return vec![Span::styled(seg, Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC))]; }
        if tr.starts_with('[') { return vec![Span::styled(seg, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))]; }
        if let Some((k, v)) = seg.split_once('=') {
            return vec![Span::styled(k, Style::default().fg(Color::Yellow)), Span::styled("=", Theme::line_number()), Span::styled(v, Style::default().fg(Color::LightGreen))];
        }
        return vec![Span::styled(seg, Theme::code_text())];
    }
    if kind == SyntaxKind::Markdown {
        if tr == "---" || tr == "***" { return vec![Span::styled("──────────────────────────────────────────────────", Theme::border_inactive())]; }
        if let Some(h) = tr.strip_prefix("# ") { return vec![Span::styled(h, Style::default().fg(Color::White).add_modifier(Modifier::BOLD | Modifier::UNDERLINED))]; }
        if let Some(h) = tr.strip_prefix("## ").or_else(|| tr.strip_prefix("### ")) { return vec![Span::styled(h, Style::default().fg(Color::White).add_modifier(Modifier::BOLD))]; }
        if let Some(q) = tr.strip_prefix("> ") { return vec![Span::styled("  │ ", Theme::border_active()), Span::styled(q, Theme::code_text().add_modifier(Modifier::ITALIC))]; }
        let mut out = Vec::new();
        let ind = &seg[..seg.len() - tr.len()];
        let rest = if let Some(r) = tr.strip_prefix("- ").or_else(|| tr.strip_prefix("* ")) {
            out.push(Span::styled(format!("{ind}  • "), Theme::border_active()));
            r
        } else { seg };
        for (i, part) in rest.split('`').enumerate() {
            if part.is_empty() { continue; }
            if i % 2 == 1 { out.push(Span::styled(format!(" {part} "), Style::default().fg(Color::LightCyan).bg(Color::Rgb(30, 34, 42)))); }
            else {
                for (j, bpart) in part.split("**").enumerate() {
                    if bpart.is_empty() { continue; }
                    if j % 2 == 1 { out.push(Span::styled(bpart, Style::default().fg(Color::White).add_modifier(Modifier::BOLD))); }
                    else { out.push(Span::styled(bpart, Theme::code_text())); }
                }
            }
        }
        return if out.is_empty() { vec![Span::styled(seg, Theme::code_text())] } else { out };
    }
    if tr.starts_with("//") { return vec![Span::styled(seg, Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC))]; }
    const KWS: &[&str] = &["fn", "pub", "let", "mut", "struct", "enum", "impl", "match", "if", "else", "for", "while", "loop", "use", "mod", "return", "self", "Self", "const", "static", "trait", "where", "as", "in", "ref", "true", "false", "Some", "None", "Ok", "Err"];
    let (mut spans, mut in_str, mut tok_start, bytes, mut i) = (Vec::new(), false, 0, seg.as_bytes(), 0);
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            if in_str { spans.push(Span::styled(&seg[tok_start..=i], Style::default().fg(Color::LightGreen))); tok_start = i + 1; in_str = false; }
            else { if tok_start < i { spans.push(Span::styled(&seg[tok_start..i], Theme::code_text())); } tok_start = i; in_str = true; }
            i += 1; continue;
        }
        if !in_str && (b.is_ascii_alphanumeric() || b == b'_') {
            if tok_start < i { spans.push(Span::styled(&seg[tok_start..i], Theme::code_text())); }
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let word = &seg[start..i];
            let st = if KWS.contains(&word) { Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD) }
                else if word.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) { Style::default().fg(Color::Yellow) }
                else if word.chars().all(|c| c.is_ascii_digit()) { Style::default().fg(Color::LightCyan) }
                else { Theme::code_text() };
            spans.push(Span::styled(word, st)); tok_start = i; continue;
        }
        i += 1;
    }
    if tok_start < seg.len() { spans.push(Span::styled(&seg[tok_start..], if in_str { Style::default().fg(Color::LightGreen) } else { Theme::code_text() })); }
    spans
}
pub fn clean_display_line(s: &str) -> String { s.replace(char::from(9), "    ").chars().filter(|c| !c.is_control()).collect() }
pub fn wrap_code_lines<'a>(lines: &'a [String], inner_width: usize, kind: SyntaxKind) -> Vec<Line<'a>> {
    let w = lines.len().max(1).to_string().len();
    let avail = inner_width.saturating_sub(w + 3).max(8);
    let mut out = Vec::new();
    for (idx, content) in lines.iter().enumerate() {
        let ci: Vec<(usize, char)> = content.char_indices().collect();
        if ci.len() <= avail {
            let mut spans = vec![Span::styled(format!("{:>width$} | ", idx + 1, width = w), Theme::line_number())];
            if let Some(rest) = content.strip_prefix("A JOUR") { spans.push(Span::styled("A JOUR", Theme::ok().add_modifier(Modifier::BOLD))); spans.extend(style_segment(rest, kind)); } else { spans.extend(style_segment(content.as_str(), kind)); }
            out.push(Line::from(spans)); continue;
        }
        let step = avail.saturating_sub(2).max(1);
        let (mut pos, mut first) = (0, true);
        while pos < ci.len() {
            let rem = ci.len() - pos;
            let is_last = rem <= avail.saturating_sub(1);
            let take = if is_last { rem } else { step };
            let b_start = ci.get(pos).map(|(b, _)| *b).unwrap_or(0);
            let b_end = ci.get(pos + take).map(|(b, _)| *b).unwrap_or(content.len());
            let gutter = if first { format!("{:>width$} | ", idx + 1, width = w) } else { format!("{:>width$} | ", ">", width = w) };
            let mut spans = vec![Span::styled(gutter, if first { Theme::line_number() } else { Theme::border_active() })];
            if let Some(rest) = content[b_start..b_end].strip_prefix("A JOUR") { spans.push(Span::styled("A JOUR", Theme::ok().add_modifier(Modifier::BOLD))); spans.extend(style_segment(rest, kind)); } else { spans.extend(style_segment(&content[b_start..b_end], kind)); }
            if !is_last { spans.push(Span::styled(" >", Theme::border_active())); }
            out.push(Line::from(spans)); pos += take; first = false;
        }
    }
    out
}

pub(crate) fn compute_diff_ops<'a>(old: &'a [String], new: &'a [String]) -> Vec<(u8, usize, &'a str)> {
    let (n, m) = (old.len(), new.len());
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { dp[i][j] = if old[i] == new[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) }; } }
    let mut rows: Vec<(u8, usize, &'a str)> = Vec::with_capacity(n + m);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i] == new[j] { rows.push((0, j + 1, &new[j])); i += 1; j += 1; }
        else if dp[i + 1][j] >= dp[i][j + 1] { rows.push((2, i + 1, &old[i])); i += 1; }
        else { rows.push((1, j + 1, &new[j])); j += 1; }
    }
    while i < n { rows.push((2, i + 1, &old[i])); i += 1; }
    while j < m { rows.push((1, j + 1, &new[j])); j += 1; }
    rows
}

pub fn plain_diff_lines(old: &[String], new: &[String]) -> Vec<String> {
    compute_diff_ops(old, new).into_iter().map(|(st, _, s)| match st { 2 => format!("- {s}"), 1 => format!("+ {s}"), _ => s.to_string() }).collect()
}

fn diff_tokens(s: &str) -> Vec<(usize, usize)> {
    let (mut v, mut start, mut word) = (Vec::new(), None, false);
    for (i, c) in s.char_indices() {
        let w = c.is_alphanumeric() || c == '_';
        match start { None => { start = Some(i); word = w; } Some(st) if w != word => { v.push((st, i)); start = Some(i); word = w; } _ => {} }
    }
    if let Some(st) = start { v.push((st, s.len())); }
    v
}
fn changed_ranges(a: &str, b: &str) -> Vec<(usize, usize)> {
    let (ta, tb) = (diff_tokens(a), diff_tokens(b));
    let (n, m) = (ta.len(), tb.len());
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { dp[i][j] = if a[ta[i].0..ta[i].1] == b[tb[j].0..tb[j].1] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) }; } }
    let (mut matched, mut i, mut j) = (vec![false; n], 0, 0);
    while i < n && j < m {
        if a[ta[i].0..ta[i].1] == b[tb[j].0..tb[j].1] { matched[i] = true; i += 1; j += 1; }
        else if dp[i + 1][j] >= dp[i][j + 1] { i += 1; } else { j += 1; }
    }
    ta.iter().zip(&matched).filter(|(_, m)| !**m).map(|(r, _)| *r).collect()
}
fn apply_hl<'a>(spans: Vec<Span<'a>>, base: usize, ranges: &[(usize, usize)], hl: Color) -> Vec<Span<'a>> {
    let (mut out, mut pos) = (Vec::new(), base);
    for sp in spans {
        let (text, st, mut cur) = (sp.content.into_owned(), sp.style, 0);
        for &(rs, re) in ranges {
            let (s, e) = (rs.max(pos), re.min(pos + text.len()));
            if s < e {
                if s > pos + cur { out.push(Span::styled(text[cur..s - pos].to_string(), st)); }
                out.push(Span::styled(text[s - pos..e - pos].to_string(), st.bg(hl))); cur = e - pos;
            }
        }
        if cur < text.len() { out.push(Span::styled(text[cur..].to_string(), st)); }
        pos += text.len();
    }
    out
}
fn build_visual_diff<'a>(old: &'a [String], new: &'a [String], inner_w: usize, kind: SyntaxKind) -> Vec<Line<'a>> {
    let rows = compute_diff_ops(old, new);
    let nw = old.len().max(new.len()).max(1).to_string().len();
    let code_w = inner_w.saturating_sub(nw + 5).max(8);
    let mut partner: Vec<Option<&str>> = vec![None; rows.len()];
    let mut i = 0;
    while i < rows.len() {
        if rows[i].0 == 2 {
            let d0 = i; while i < rows.len() && rows[i].0 == 2 { i += 1; }
            let a0 = i; while i < rows.len() && rows[i].0 == 1 { i += 1; }
            for k in 0..(i - a0).min(a0 - d0) { partner[d0 + k] = Some(rows[a0 + k].2); partner[a0 + k] = Some(rows[d0 + k].2); }
        } else { i += 1; }
    }
    let mut out = Vec::with_capacity(rows.len());
    for (idx, (st, lno, txt)) in rows.iter().enumerate() {
        let (st, lno, txt) = (*st, *lno, *txt);
        let bg = match st { 2 => Some(Theme::DIFF_DEL_BG), 1 => Some(Theme::DIFF_ADD_BG), _ => None };
        let hl = if st == 2 { Theme::DIFF_DEL_HL } else { Theme::DIFF_ADD_HL };
        let ranges = partner[idx].map(|p| changed_ranges(txt, p)).unwrap_or_default();
        let ci: Vec<(usize, char)> = txt.char_indices().collect();
        let mut pos = 0;
        loop {
            let take = code_w.min(ci.len() - pos);
            let b0 = ci.get(pos).map(|(b, _)| *b).unwrap_or(txt.len());
            let b1 = ci.get(pos + take).map(|(b, _)| *b).unwrap_or(txt.len());
            let slice = &txt[b0..b1];
            let mut g_st = match st { 2 => Theme::err(), 1 => Theme::ok(), _ => Theme::line_number() };
            if let Some(c) = bg { g_st = g_st.bg(c); }
            let gutter = if pos == 0 { format!("{lno:>nw$} {} │ ", match st { 2 => "-", 1 => "+", _ => " " }) } else { format!("{:>nw$} > │ ", "") };
            let mut spans = vec![Span::styled(gutter, if pos == 0 { g_st } else { Theme::border_active() })];
            let mut segs = if st == 2 { vec![Span::styled(slice.to_string(), Theme::diff_del())] } else { style_segment(slice, kind) };
            if let Some(c) = bg { for sp in &mut segs { sp.style = sp.style.bg(c); } }
            spans.extend(apply_hl(segs, b0, &ranges, hl));
            out.push(Line::from(spans));
            pos += take;
            if pos >= ci.len() { break; }
        }
    }
    out
}

pub fn render(frame: &mut Frame, app: &App) {
    let main = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(1), Constraint::Min(3), Constraint::Length(1)]).split(frame.area());
    render_top_menu(frame, app, main[0]);
    let tw = app.tree_pane_width(frame.area().width);
    let panes = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(tw), Constraint::Min(10)]).split(main[1]);
    let b_tree = if app.active_pane == ActivePane::Tree { Theme::border_active() } else { Theme::border_inactive() };
    let ext_w = app.ext_col_width();
    let items: Vec<ListItem> = app.nodes.iter().enumerate().map(|(idx, n)| {
        let is_hov = app.tree_hover == Some(idx) && app.selected_index != idx;
        let is_main = !n.is_dir && n.name.starts_with("main.");
        let mod_st = if n.is_dir { None } else { app.modified_files.get(&n.path).copied() };
        let mut st = if n.is_dir { Theme::tree_dir() } else if n.ext == "md" { Theme::tree_md() } else { Theme::line_number() };
        if is_main || mod_st.is_some() { st = st.add_modifier(Modifier::BOLD); }
        if mod_st == Some(1) { st = st.add_modifier(Modifier::CROSSED_OUT); }
        let ext_st = match n.ext.as_str() {
            "rs" => Theme::ext_rs(),
            "toml" | "lock" => Theme::ext_toml(),
            "md" => Theme::ext_md(),
            _ => Theme::line_number(),
        };
        if is_main { st = ext_st.add_modifier(Modifier::BOLD); }
        let p_st = match mod_st {
            Some(0) => Theme::ok(),
            Some(1) => Theme::warn(),
            Some(2) => Theme::err(),
            _ if is_main => Theme::line_number().add_modifier(Modifier::BOLD),
            _ => Theme::line_number(),
        };
        let is_tar = crate::app::archive_patch::is_tar_name(&n.name);
        let ext_col = format!("{:<w$} ", n.ext, w = ext_w);
        let lbl = if n.is_dir { format!("{}/", n.stem) } else { n.stem.clone() };
        let pfx = if mod_st.is_some() { if n.prefix.is_empty() { "◆".to_string() } else { n.prefix.replacen("── ", "◆ ", 1) } } else { n.prefix.clone() };
        let mut spans = Vec::new();
        if is_tar {
            let total = ext_col.chars().count() + lbl.chars().count();
            let head = (app.tick / 6) % (total + 8);
            let sweep = |i: usize| {
                let d = (i as isize - head as isize).abs();
                let v = match d { 0 => 255, 1 => 228, 2 => 200, _ => 168 };
                Style::default().fg(Color::Rgb(v, v, v))
                    .add_modifier(Modifier::BOLD)
            };
            for (i, ch) in ext_col.chars().enumerate() {
                spans.push(Span::styled(ch.to_string(), sweep(i)));
            }
            spans.push(Span::styled(pfx.clone(), p_st));
            let off = ext_col.chars().count();
            for (i, ch) in lbl.chars().enumerate() {
                spans.push(Span::styled(ch.to_string(), sweep(off + i)));
            }
        } else {
            spans.push(Span::styled(ext_col, ext_st));
            spans.push(Span::styled(pfx.clone(), p_st));
            spans.push(Span::styled(lbl, st));
        }
        let mut li = ListItem::new(Line::from(spans)); if is_hov { li = li.style(Theme::tree_hover()); } li
    }).collect();
    let mut ls = ListState::default(); if !app.nodes.is_empty() { ls.select(Some(app.selected_index)); }
    frame.render_stateful_widget(List::new(items).block(Block::default().title(format!(" [{}] ", if app.startup_picker.is_some() { std::borrow::Cow::Borrowed("") } else { std::borrow::Cow::Owned(app.root_name().unwrap_or_default()) }))
        .title_alignment(ratatui::layout::Alignment::Center)
        .borders(Borders::ALL).border_style(b_tree))
        .highlight_style(Theme::tree_selected()), panes[0], &mut ls);

    let b_prev = if app.active_pane == ActivePane::Preview { Theme::border_active() } else { Theme::border_inactive() };
    let kind = if app.preview_title.ends_with(".md") { SyntaxKind::Markdown } else if app.preview_title.ends_with(".toml") || app.preview_title.ends_with(".lock") { SyntaxKind::Toml } else { SyntaxKind::Rust };
    let cur_path = app.nodes.get(app.selected_index).map(|n| &n.path);
    let wrapped = if let Some(old_lines) = cur_path.and_then(|cp| app.file_diffs.get(cp)).filter(|o| o.len() <= 2000 && app.preview_lines.len() <= 2000) { build_visual_diff(old_lines, &app.preview_lines, panes[1].width.saturating_sub(2) as usize, kind) } else { wrap_code_lines(&app.preview_lines, panes[1].width.saturating_sub(2) as usize, kind) };
    let sel_rng = app.preview_sel.map(|(a, b)| (a.min(b), a.max(b)));
    let ph = panes[1].height.saturating_sub(2) as usize; let p_skip = app.preview_scroll.min(wrapped.len().saturating_sub(ph));
        let visible: Vec<Line> = wrapped.into_iter().enumerate().skip(p_skip).take(ph).map(|(idx, mut ln)| { if let Some((lo,
        hi)) = sel_rng { if idx >= lo && idx <= hi { for sp in &mut ln.spans { sp.style = sp.style.bg(Color::Rgb(25, 65, 95)); } } } ln }).collect();
    frame.render_widget(Paragraph::new(visible).block(Block::default().title(if app.checked_files.is_empty() { format!(" {} ", app.preview_title) } else { format!(" {} fichiers | Dossier : {} ",
        app.checked_files.len(), app.preview_title.trim_start_matches("Dossier : ")) }).borders(Borders::ALL).border_style(b_prev)), panes[1]);

    if let Some(m) = app.menu_open { render_dropdown(frame, app, m, app.menu_item); }
    if app.modal == Some(crate::app::Modal::Export) { modals::render_export_popup(frame, app); }
    if let Some((cat, row)) = app.config_modal { modals::render_config_popup(frame, app, cat, row); }
    if let Some((row, ed, ref txt, cur)) = app.git_dialog { modals::render_git_dialog(frame, app, row, ed, txt, cur); }
    if let Some((ref rows, cur, col)) = app.crates_modal { crate::crates_upd::render_popup(frame, rows, cur, col, app.crates_rx.is_some(), app.tick, app.crates_info.as_ref()); }
    if let Some((ref d, ref items, cur)) = app.dir_picker { modals::render_dir_picker(frame, d, items, cur); }
    if let Some(cur) = app.startup_picker { modals::render_startup_picker(frame, app, cur); }
    if let Some((ref ts, ref proj, ref suffix, cursor, ref ext)) = app.archive_modal { modals::render_archive_popup(frame, app, ts, proj, suffix, cursor, ext); }
    if app.modal == Some(crate::app::Modal::Cargo) { modals::render_cargo_popup(frame, app); }
    if app.modal == Some(crate::app::Modal::Log) { modals::render_log_popup(frame, app); }
    if app.modal == Some(crate::app::Modal::Help) { modals::render_help_popup(frame); }
    if app.confirm_quit { modals::render_quit_popup(frame); }
    if app.confirm_cancel_cargo { if let Some(ref c) = app.cargo_running { modals::render_cancel_cargo_popup(frame, c, app.cancel_hold); } }
    if let Some(ref p) = app.confirm_delete { modals::render_delete_popup(frame, p); }
    if let Some((ref txt, cur)) = app.destroy_project_modal { modals::render_destroy_project_popup(frame, app, txt, cur); }
    if let Some((ref txt, cur)) = app.new_project_modal { modals::render_new_project_popup(frame, app, txt, cur); }
    if let Some(cur) = app.makepkg_modal { modals::render_makepkg_popup(frame, cur, &app.build_variants, &app.workflow_entry); }
    if let Some(tab) = app.clip_viewer { modals::render_clip_popup(frame, app, tab); }
    if app.modal == Some(crate::app::Modal::Todo) { modals::render_todo_popup(frame, app); }
    render_bottom_bar(frame, app, main[2]);
    if let Some((_, ref cmd)) = app.pending_cmd { modals::render_init_cmd_popup(frame, cmd); }
    app.splash_info.render(frame);
}

fn render_bottom_bar(frame: &mut Frame, app: &App, area: Rect) {
    let hints = " [Ctrl+D] Diff ";
    let pad = (area.width as usize).saturating_sub(app.last_archive_info.chars().count() + hints.chars().count());
    let line = Line::from(vec![Span::styled(&app.last_archive_info, Theme::status_bar()), Span::styled(" ".repeat(pad), Theme::status_bar()), Span::styled(hints, Theme::tree_dir())]);
    frame.render_widget(Paragraph::new(line).style(Theme::status_bar()), area);
}

fn render_top_menu(frame: &mut Frame, app: &App, area: Rect) {
    let sty = |active: bool, idx: usize| if active { Theme::tree_selected() } else if app.hovered_top == Some(idx) { Theme::tree_hover().fg(Color::White) } else { Theme::status_bar() };
    let err = app.status_message.contains("✗") || app.status_message.contains("ERREUR"); let warn = app.status_message.contains("⚠") || app.status_message.contains("⏳"); let succ = app.status_message.starts_with("✓");
    let dup = app.status_message.contains("DOUBLON") || app.status_message.contains('ℹ');
    let mut bar_spans = vec![
        Span::styled(" [T]ools ", sty(app.menu_open == Some(0), 0)),
        Span::styled(" [A]ffichage ", sty(app.menu_open == Some(1), 1)),
        Span::styled(" [P]rojets ", sty(app.menu_open == Some(2), 2)),
        Span::styled(" [C]onfig ", sty(app.config_modal.is_some(), 3)),
        Span::styled(" [Q]uitter ", sty(app.confirm_quit, 4)),
        Span::styled(" | ", Theme::status_bar()),
    ];
    let msg = app.status_message.as_str();
    if let Some(rest) = msg.strip_prefix('#') {
        let (id_part, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        let log_hit = id_part.parse::<usize>().ok().and_then(|id| app.cmd_logs.iter().find(|l| l.id == id));
        let badge_col = match log_hit {
            Some(l) if l.duplicate => Color::Blue,
            Some(l) if l.restored => Color::Magenta,
            Some(l) if !l.ok => Color::Red,
            Some(l) if l.sanitized => Color::Yellow,
            Some(_) => Color::Rgb(50, 225, 90),
            None if err => Color::Red,
            None if dup => Color::Blue,
            None => Color::Rgb(50, 225, 90),
        };
        bar_spans.push(Span::styled(format!(" #{id_part} "), Style::default().fg(Color::Black).bg(badge_col).add_modifier(Modifier::BOLD)));
        let tail = tail.split_once(" — ").map(|(_, t)| t).unwrap_or(tail);
        let tail = tail.split(" →").next().unwrap_or(tail);
        let tail = tail.split_once(" — ").map(|(_, t)| t).unwrap_or(tail);
        let tail = tail.split(" →").next().unwrap_or(tail);
        bar_spans.push(Span::styled(format!(" {tail} "), Theme::status_bar()));
    } else {
        let st_sty = if err {
            Style::default().fg(Color::White).bg(Color::Red)
                .add_modifier(Modifier::BOLD)
        } else if warn {
            Style::default().fg(Color::Black).bg(Theme::WARN)
                .add_modifier(Modifier::BOLD)
        } else if succ {
            Style::default().fg(Color::Black).bg(Theme::OK)
                .add_modifier(Modifier::BOLD)
        } else if dup {
            Style::default().fg(Color::White).bg(Color::Blue)
                .add_modifier(Modifier::BOLD)
        } else {
            Theme::status_bar()
        };
        bar_spans.push(Span::styled(format!("{msg} "), st_sty));
    }
    let bar = Line::from(bar_spans);
    frame.render_widget(Paragraph::new(bar).style(Theme::status_bar()), area);
    let (sw, sw_st) = if app.auto_send { (" Auto ● On  ", Style::default().fg(Color::Rgb(50, 225, 90)).add_modifier(Modifier::BOLD)) } else { (" Auto ○ Off ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)) };
    let sw_area = Rect::new(area.x + area.width.saturating_sub(12), area.y, 12.min(area.width), 1);
    frame.render_widget(Paragraph::new(Span::styled(sw, sw_st)).style(Theme::status_bar()), sw_area);
}

fn render_dropdown(frame: &mut Frame, app: &App, menu_idx: usize, selected: usize) {
    let (x, _, width) = crate::input::dropdown_bounds(app, menu_idx);
    let mut owned: Vec<(String, Option<Style>)> = if menu_idx == 2 {
        let ps = app.projects_cache.clone();
        let mut v: Vec<(String, Option<Style>)> = if ps.is_empty() { vec![("(Aucun projet Cargo)".into(), None)] }
            else { ps.into_iter().map(|(n, p)| (format!("{} {n}", if p == app.root_dir { "●" } else { " " }), None)).collect() };
        v.push(("────────────────────".into(), Some(Theme::border_inactive())));
        v.push(("  Nouveau projet".into(), Some(Theme::border_active())));
        v.push(("  Détruire projet".into(), Some(Theme::err())));
        v
    } else { App::menu_items(menu_idx).iter().map(|s| (s.to_string(), if menu_idx == 0 && *s == "Archive" && !crate::app::archive_patch::has_7z() { Some(Style::default().fg(Color::DarkGray)) } else { None })).collect() };
    let area = Rect::new(x, 1, width.min(frame.area().width.saturating_sub(x)), (owned.len() as u16 + 2).min(frame.area().height.saturating_sub(1)));
    frame.render_widget(Clear, area);
    let labels: Vec<String> = owned.iter().map(|(l, _)| App::menu_norm(l)).collect();
let list_items: Vec<ListItem> = owned.drain(..).enumerate().map(|(i, (lbl, st))| {
let mut cut_n = if menu_idx == 2 { 0 } else { (1..=labels[i].chars().count()).find(|&n| labels.iter().enumerate().all(|(j, o)| j == i || !o.starts_with(&labels[i].chars().take(n).collect::<String>()))).unwrap_or(labels[i].chars().count()) };
if menu_idx != 2 && labels[i].starts_with(&app.menu_search) { cut_n = cut_n.max(app.menu_search.chars().count()); }
let cut = lbl.char_indices().nth(cut_n).map(|(b, _)| b).unwrap_or(lbl.len());
ListItem::new(Line::from(vec![Span::raw(" "), Span::styled(lbl[..cut].to_string(), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)), Span::styled(lbl[cut..].to_string(), st.unwrap_or_default()), Span::raw(" ")]))
}).collect();
let mut ls = ListState::default(); ls.select(Some(selected));
    frame.render_stateful_widget(List::new(list_items).block(Block::default().borders(Borders::ALL).border_style(Theme::border_active())).highlight_style(Theme::tree_hover()), area, &mut ls);
}

pub const CONFIG_PCT: (u16, u16) = (74, 46);
pub const CRATES_PCT: (u16, u16) = (80, 56);
pub const GIT_PCT: (u16, u16) = (84, 66);
pub const CANCEL_CARGO_PCT: (u16, u16) = (58, 36);
pub const DESTROY_PCT: (u16, u16) = (62, 42);
pub const DIR_PICKER_PCT: (u16, u16) = (64, 68);
pub const EDITOR_PCT: (u16, u16) = (72, 44);
pub const EXPORT_PCT: (u16, u16) = (66, 74);
pub const LOG_PCT: (u16, u16) = (86, 76);
pub const CARGO_OUT_PCT: (u16, u16) = (78, 74);
pub const TODO_PCT: (u16, u16) = (68, 52);
pub const CLIP_PCT: (u16, u16) = (76, 72);
pub fn makepkg_size(variants: &[(String, String, String, String, String)]) -> (u16, u16) {
    let w = variants.iter().map(|(n, _, d, w, _)| (n.chars().count() + 14).max(d.chars().count() + w.chars().count() + 16))
        .max().unwrap_or(44).clamp(56, 80) as u16;
    (w, if variants.is_empty() { 17 } else { 20 + variants.len() as u16 })
} pub const CARGO_SIZE: (u16, u16) = (56, 12);
pub fn modal_area_pct(frame: &mut Frame, pct: (u16, u16)) -> Rect { modal_area(frame, pct.0, pct.1) }
pub fn centered_fixed(size: (u16, u16), area: Rect) -> Rect { let w = size.0.min(area.width.saturating_sub(4)); let h = size.1.min(area.height.saturating_sub(2)); Rect::new(area.x + area.width.saturating_sub(w) / 2, area.y + area.height.saturating_sub(h) / 2, w, h) }
pub fn modal_area(frame: &mut Frame, percent_x: u16, percent_y: u16) -> Rect { let area = centered_rect(percent_x, percent_y, frame.area()); frame.render_widget(Clear, area); area }
pub fn modal_block<'a>(title: impl Into<Line<'a>>, style: Style, rounded: bool) -> Block<'a> {
    let b = Block::default().title(title.into()).borders(Borders::ALL).border_style(style);
    if rounded { b.border_type(BorderType::Rounded) } else { b }
}
pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let v = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage((100 - percent_y) / 2), Constraint::Percentage(percent_y), Constraint::Percentage((100 - percent_y) / 2)]).split(r);
    Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage((100 - percent_x) / 2), Constraint::Percentage(percent_x), Constraint::Percentage((100 - percent_x) / 2)]).split(v[1])[1]
}

#[cfg(test)]
mod tests {
    use super::{style_segment, SyntaxKind};

    #[test]
    fn test_markdown_and_toml_styling() {
        let h1 = style_segment("# Titre Principal", SyntaxKind::Markdown);
        assert_eq!(h1[0].content, "Titre Principal");

        let sep = style_segment("---", SyntaxKind::Markdown);
        assert!(sep[0].content.starts_with("───"));

        let kv = style_segment(r#"version = "0.1.0""#, SyntaxKind::Toml);
        assert_eq!(kv.len(), 3);
        assert_eq!(kv[0].content, "version ");
    }
}
