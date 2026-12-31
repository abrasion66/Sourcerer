//! Rendu de la modale archive. archive_popup_box est partagee
//! avec mouse.rs, ne pas changer la geometrie d'un seul cote.
use super::SPINNER;
use crate::app::App;
use crate::theme::Theme;
use ratatui::layout::Alignment;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

pub fn archive_popup_box(app: &App, w: u16, h: u16) -> (u16, u16, u16, u16, u16) { let lh = app.archive_list.len().min(7) as u16; let ex = if app.archive_list.is_empty() { 0 } else { lh + 2 };
    let (mw, mh) = (76u16.min(w.saturating_sub(4)), (9 + ex).min(h.saturating_sub(2))); ((w.saturating_sub(mw)) / 2, (h.saturating_sub(mh)) / 2, mw, mh, lh) }
pub fn render_archive_popup(frame: &mut Frame, app: &App, ts: &str, proj: &str, suffix: &str, cursor: usize, ext: &str) {
    let r = frame.area();
    let (x, y, w, h, list_h) = archive_popup_box(app, r.width, r.height);
    let area = ratatui::layout::Rect::new(r.x + x, r.y + y, w, h);
    frame.render_widget(Clear, area);
    let chars: Vec<char> = suffix.chars().collect();
    let pos = cursor.min(chars.len());
    let (before, after): (String, String) = (chars[..pos].iter().collect(), chars[pos..].iter().collect());
    let lvl = match app.archive_lvl {
        0 => "Faible", 1 => "Moyen", _ => "Max"
    };
    let footer = if app.archive_rx.is_some() {
        Line::from(Span::styled(format!(" {} Compression en cours... ", SPINNER[app.tick % SPINNER.len()]), Theme::tree_selected())).alignment(Alignment::Center)
    } else {
        let b_st = |i: usize| if i == 1 && app.archive_list.is_empty() {
            Theme::inactive()
        } else if app.archive_btn == i {
            Theme::tree_selected()
        } else {
            Theme::tree_dir()
        };
        Line::from(vec![Span::styled(" [ ✓ Créer l'archive ] ", b_st(0)), Span::raw("  "), Span::styled(if let Some(t0) = app.restore_hold {
            let pct = ((t0.elapsed().as_secs_f64() / 2.0) * 100.0).min(100.0) as usize;
            let f = pct * 8 / 100;
            format!(" [ ↺ {}{} {:>3}% ] ", "█".repeat(f), "░".repeat(8 - f), pct)
        } else {
            " [ ↺ Restaurer ] ".into()
        }, if app.restore_hold.is_some() {
            Theme::warn()
        } else {
            b_st(1)
        }), Span::raw("  "), Span::styled(" [ ✗ Annuler ] ", b_st(2))]).alignment(Alignment::Center)
    };
        let mut lines = vec![Line::from(""),
        Line::from(vec![Span::styled("   Dossier  │  ", Theme::line_number()), Span::styled(app.archive_dir.display().to_string(), Theme::code_text())]),
        Line::from(vec![Span::styled("   Format   │  ", Theme::line_number()), Span::styled(format!("{ext}  (compression : {lvl})"), Theme::tree_file())]),
                        Line::from(vec![Span::styled("   Fichier  │  ", Theme::line_number()), Span::styled(format!("{proj}_{ts}"), Theme::tree_file()), Span::styled(if before.is_empty() && after.is_empty() {
        "█".into()
    } else {
        format!("_{before}█{after}")
    }, Theme::tree_selected()), Span::styled(format!(".{ext}"), Theme::tree_dir())]), Line::from(""), footer];
    if !app.archive_list.is_empty() {
        lines.push(Line::from(Span::styled(format!("  ── Archives ({}) : du plus vieux au plus jeune ────────────", app.archive_list.len()), Theme::border_inactive())));
        let vis = list_h as usize;
        let skip = app.archive_cursor.saturating_sub(vis.saturating_sub(1));
        for (idx, (name, _, sz, dt)) in app.archive_list.iter().enumerate().skip(skip).take(vis) {
            let sel = idx == app.archive_cursor;
            let st = if sel {
                Theme::tree_selected()
            } else {
                Theme::tree_file()
            };
            let info = format!(" {} ({}) — {dt}", name, App::fmt_size(*sz));
            let pad = (w as usize).saturating_sub(info.chars().count() + 8);
            let locked = idx + 3 >= app.archive_list.len();
            let badge = if locked {
                Span::styled(" [🔒]", Theme::inactive())
            } else {
                Span::styled(" [✗] ", Theme::err())
            };
            lines.push(Line::from(vec![Span::styled(if sel {
                " ▶"
            } else {
                "  "
            }, st), Span::styled(format!("{info}{:<pad$}", ""), st), badge]));
        }
    } frame.render_widget(Paragraph::new(lines).block(crate::ui::modal_block(Span::styled(" 📦 Archivage — [↑/↓] Sélection ", Theme::border_active()), Theme::border_active(), true)), area);
}
