//! Helpers partages clavier et souris : geometrie, listes, edition.
//! Piege : mrect_pct et frect doivent rester alignes sur le rendu,
//! le test en bas verrouille les valeurs, le mettre a jour ensemble.
mod key_modals;
mod keyboard;
mod mouse;
pub use keyboard::handle_key;
pub use mouse::handle_mouse;

use crate::ui::centered_rect;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

pub(super) fn config_cat_rows(cat: usize) -> usize { match cat { 2 => 4, 1 => 3, 3 | 4 => 1, _ => 2 } }
pub(super) fn list_offset(cur: usize, view_h: usize, margin: usize) -> usize { cur.saturating_sub(view_h.saturating_sub(margin)) }
pub(super) fn list_modal_index(col: u16, row: u16, w: u16, h: u16, spec: ((u16, u16), usize, usize, usize)) -> Option<usize> { let (pct, len, cur, margin) = spec; let (x0, y0, mw, mh) = mrect_pct(pct, w, h);
    if col > x0 && col < x0 + mw.saturating_sub(1) && row > y0 && row < y0 + mh.saturating_sub(1) { let idx = list_offset(cur, mh.saturating_sub(2) as usize, margin) + (row - y0 - 1) as usize; if idx < len { return Some(idx); } } None }
pub(super) fn cycle(val: usize, len: usize, delta: isize) -> usize { if len == 0 { 0 } else { (val as isize + delta).rem_euclid(len as isize) as usize } }
pub(super) fn in_box(col: u16, row: u16, b: (u16, u16, u16, u16)) -> bool { col >= b.0 && col < b.0 + b.2 && row >= b.1 && row < b.1 + b.3 }
pub(super) fn mrect_pct(pct: (u16, u16), w: u16, h: u16) -> (u16, u16, u16, u16) { mrect(pct.0, pct.1, w, h) }
pub(super) fn frect(size: (u16, u16), w: u16, h: u16) -> (u16, u16, u16, u16) { let r = crate::ui::centered_fixed(size, Rect::new(0, 0, w, h)); (r.x, r.y, r.width, r.height) }
pub(super) fn mrect(px: u16, py: u16, w: u16, h: u16) -> (u16, u16, u16, u16) { let r = centered_rect(px, py, Rect::new(0, 0, w, h)); (r.x, r.y, r.width, r.height) }
pub fn dropdown_bounds(app: &crate::app::App, m_idx: usize) -> (u16, usize, u16) {
    let x = match m_idx { 0 => 0, 1 => 9, 2 => 22, _ => 33 };
    if m_idx == 2 {
        let ps = &app.projects_cache;
        let w = ps.iter().map(|(n, _)| n.chars().count() as u16 + 6).max().unwrap_or(24).max(24);
        (x, ps.len().max(1) + 3, w)
    } else {
        let it = crate::app::App::menu_items(m_idx);
        let w = it.iter().map(|s| s.chars().count() as u16).max().unwrap_or(16).max(16) + 4;
        (x, it.len(), w)
    }
}
pub fn top_item_at(col: u16) -> Option<usize> {
    if col < 9 { Some(0) } else if col < 22 { Some(1) } else if col < 33 { Some(2) }
    else if col < 43 { Some(3) } else if col < 54 { Some(4) } else { None }
}
pub(super) fn paste_into(txt: &mut String, cur: &mut usize) {
    let Some(src) = crate::clipboard::read_first_nonempty() else { return; };
    let ins: String = src.lines().next().unwrap_or("").trim().chars().filter(|c| !c.is_control()).collect();
    if ins.is_empty() { return; }
    let mut v: Vec<char> = txt.chars().collect(); let pos = (*cur).min(v.len());
    for (i, ch) in ins.chars().enumerate() { v.insert(pos + i, ch); }
    *cur = pos + ins.chars().count(); *txt = v.into_iter().collect();
}
pub(super) fn edit_line_key(k: &KeyEvent, txt: &mut String, cur: &mut usize, allow_slash: bool) -> bool {
    let len = txt.chars().count(); *cur = (*cur).min(len);
    match k.code {
        KeyCode::Char('v' | 'V') if k.modifiers.contains(KeyModifiers::CONTROL) => { paste_into(txt, cur); true }
        KeyCode::Left => { *cur = cur.saturating_sub(1); true }
        KeyCode::Right => { if *cur < len { *cur += 1; } true }
        KeyCode::Home => { *cur = 0; true }
        KeyCode::End => { *cur = len; true }
        KeyCode::Delete if *cur < len => { let mut v: Vec<char> = txt.chars().collect(); v.remove(*cur); *txt = v.into_iter().collect(); true }
        KeyCode::Backspace if *cur > 0 => { let mut v: Vec<char> = txt.chars().collect(); v.remove(*cur - 1); *txt = v.into_iter().collect(); *cur -= 1; true }
        KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) && !k.modifiers.contains(KeyModifiers::ALT) && !c.is_control() && (allow_slash || c != '/') => { let mut v: Vec<char> = txt.chars().collect(); v.insert(*cur, if k.modifiers.contains(KeyModifiers::SHIFT) { c.to_ascii_uppercase() } else { c }); *txt = v.into_iter().collect(); *cur += 1; true }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{config_cat_rows, frect, in_box, list_modal_index, list_offset, mrect_pct};
    #[test]
    fn test_edit_line_uppercase_shift() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let (mut txt, mut cur) = (String::new(), 0);
        for c in [char::from(121), char::from(101), char::from(115)] { super::edit_line_key(&KeyEvent::new(KeyCode::Char(c), KeyModifiers::SHIFT), &mut txt, &mut cur, false); }
        assert_eq!(txt, "YES");
    }
    #[test]
    fn test_input_helpers() {
        assert_eq!(config_cat_rows(0), 2);
        assert_eq!(config_cat_rows(1), 3);
        assert_eq!(config_cat_rows(2), 4);
        assert_eq!(list_offset(0, 20, 1), 0); assert_eq!(list_offset(19, 20, 1), 0); assert_eq!(list_offset(25, 20, 1), 6); assert_eq!(list_offset(25, 20, 3), 8);
        assert_eq!(mrect_pct(crate::ui::GIT_PCT, 200, 50), (16, 9, 168, 33));
        assert_eq!(frect(crate::ui::makepkg_size(&[]), 100, 40), (22, 11, 56, 17));
        assert_eq!(frect(crate::ui::CARGO_SIZE, 40, 10), (2, 1, 36, 8));
        assert!(in_box(22, 11, frect(crate::ui::makepkg_size(&[]), 100, 40)));
        assert!(!in_box(21, 11, frect(crate::ui::makepkg_size(&[]), 100, 40)));
        assert!(list_modal_index(50, 12, 100, 40, (crate::ui::TODO_PCT, 5, 0, 3)).is_some());
    }
}
