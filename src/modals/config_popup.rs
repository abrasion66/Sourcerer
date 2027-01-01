//! Rendu config et modale deux colonnes partagee avec git.
use crate::app::App;
use crate::theme::Theme;
use crate::ui::centered_rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, Paragraph};
use ratatui::Frame;

pub(super) fn render_two_col_modal(frame: &mut Frame, pct: (u16, u16), left_w: u16, title: &str, active_left: bool, items: Vec<ListItem>) -> ratatui::layout::Rect {
    let area = centered_rect(pct.0, pct.1, frame.area()); frame.render_widget(Clear, area);
    let cols = ratatui::layout::Layout::default().direction(ratatui::layout::Direction::Horizontal).constraints([ratatui::layout::Constraint::Length(left_w), ratatui::layout::Constraint::Min(30)]).split(area);
    let b_st = if active_left { Theme::border_active() } else { Theme::border_inactive() };
    frame.render_widget(List::new(items).block(crate::ui::modal_block(title, b_st, true)), cols[0]);
    cols[1]
}
pub fn render_config_popup(frame: &mut Frame, app: &App, cat: usize, row: usize) {
    let cats = ["Archivage", "Dossiers", "Cargo", "GitHub", "Retour IA"];
    let left_items: Vec<ListItem> = cats.iter().enumerate().map(|(i, &c)| ListItem::new(Line::from(Span::styled(format!(" {:<15}", c), if i == 0 && !crate::app::archive_patch::has_7z() { Theme::inactive() } else if i == cat {
        Theme::sel_hover()
    } else {
        Theme::tree_file()
    })))).collect();
    let r_col = render_two_col_modal(frame, crate::ui::CONFIG_PCT, 18, " ⚙ Config ", true, left_items);
    let mut right = vec![Line::from("")];
    let short_p = |path: &std::path::Path| {
        let max_d = r_col.width.saturating_sub(30) as usize;
        let s = path.display().to_string();
        if s.chars().count() > max_d {
            format!("…{}", s.chars().rev().take(max_d.saturating_sub(1)).collect::<String>().chars().rev().collect::<String>())
        } else {
            s
        }
    };
    let radio = |on: bool, lbl: &str| {
        let dot = if on {
            "●"
        } else {
            " "
        };
        Span::styled(format!(" ({dot}) {lbl} "), if on {
            Theme::border_active().add_modifier(Modifier::BOLD)
        } else {
            Theme::inactive()
        })
    };
    if cat == 0 {
        let r_st = |i: usize| if row == i {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        };
        right.push(Line::from(vec![Span::styled("  Format      : ", r_st(0)), radio(app.archive_fmt == "7z", "7z"), radio(app.archive_fmt == "zip", "Zip")]));
        right.push(Line::from(vec![Span::styled("  Compression : ", r_st(1)), radio(app.archive_lvl == 0, "Faible"), radio(app.archive_lvl == 1, "Moyen"), radio(app.archive_lvl == 2, "Max")]));
        if !crate::app::archive_patch::has_7z() { right.push(Line::from(Span::styled("  ⚠ 7zip non installé : archivage désactivé", Theme::err()))); }
    } else if cat == 1 {
        right.push(Line::from(vec![Span::styled(format!("  📁 Projets  : {}  ", short_p(&app.projects_dir)), if row == 0 {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 0 {
            Theme::sel_hover()
        } else {
            Theme::tree_dir()
        })]));
        right.push(Line::from(vec![Span::styled(format!("  📁 Archives : {}  ", short_p(&app.archive_dir)), if row == 1 {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 1 {
            Theme::sel_hover()
        } else {
            Theme::tree_dir()
        })]));
        right.push(Line::from(vec![Span::styled(format!("  📁 Export   : {}  ", short_p(&app.export_dir)), if row == 2 {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        }), Span::styled("[Parcourir…]", if row == 2 {
            Theme::sel_hover()
        } else {
            Theme::tree_dir()
        })]));
    } else if cat == 2 {
        for (i, lbl) in ["Check ", "Clippy", "Build ", "Test  "].iter().enumerate() {
            let v = app.cargo_verbose[i];
            let r_st = if row == i {
                Theme::sel_hover()
            } else {
                Theme::tree_file()
            };
            right.push(Line::from(vec![Span::styled(format!("  {lbl} : "), r_st), radio(v == 0, "Off"), radio(v == 1, "-v"), radio(v == 2, "-vv")]));
        }
    } else if cat == 3 {
        let u_disp = if let Some((ref t, c)) = app.config_gh_edit {
            let ch: Vec<char> = t.chars().collect();
            let p = c.min(ch.len());
            format!(" {}█{} ", ch[..p].iter().collect::<String>(), ch[p..].iter().collect::<String>())
        } else if app.github_user.is_empty() {
            " (Entrée ou Clic pour saisir) ".into()
        } else {
            format!(" {} ", app.github_user)
        };
        let u_pv = if app.github_user.is_empty() {
            "<utilisateur>".into()
        } else {
            app.github_user.clone()
        };
        right.push(Line::from(vec![Span::styled("  Utilisateur : ", Theme::tree_dir()), Span::styled(u_disp, if app.config_gh_edit.is_some() || row == 0 {
            Theme::sel_hover()
        } else {
            Theme::tree_file()
        })]));
        right.push(Line::from(""));
        right.push(Line::from(vec![Span::styled("  URL projet  : ", Theme::line_number()), Span::styled(format!("https://github.com/{u_pv}/{}.git", app.project_bin_name()), Theme::code_text())]));
    } else {
        right.push(Line::from(vec![Span::styled("  Auto-envoi  : ", Theme::sel_hover()), radio(app.auto_send, "On"), radio(!app.auto_send, "Off")]));
        right.push(Line::from(""));
        right.push(Line::from(Span::styled("  Colle et valide le retour dans le chat via ydotool", Theme::line_number())));
    } let r_title = match cat {
        0 => " Paramètres d'archivage ", 1 => " Répertoires du workspace ", 2 => " Paramètres Cargo ", 3 => " Compte GitHub ", _ => " Retour IA "
    };
    frame.render_widget(Paragraph::new(right).block(crate::ui::modal_block(r_title, Theme::border_active(), true)), r_col);
}
pub struct CommitView {
    pub lines: Vec<Line<'static>>,
    pub row_map: Vec<(usize, bool)>,
    pub btn_y_offset: u16,
}

