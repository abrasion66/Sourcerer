//! Menus du haut et recherche par frappe.
use super::App;

impl App {
    pub fn menu_items(idx: usize) -> &'static [&'static str] {
        match idx {
            0 => &["Source > Text (Ctrl+E)", "Archivage (F8)", "Dépendances (F4)", "Cargo (c)", "GitHub (Alt+G)", "Rafraîchir (r)", "Package Arch"],
            1 => &["Presse-papiers (F2)", "Journal commandes (F3)", "TODO List (F5)"],
            _ => &[],
        }
    }
    pub fn open_menu(&mut self, idx: usize) { self.close_all_modals(); if idx == 2 { self.refresh_projects_cache(); } else if idx == 3 { self.open_git_dialog(); return;
        } else if idx == 4 { self.config_modal = Some((0, 0)); self.menu_open = None; return; } self.menu_open = Some(idx); self.menu_item = 0; self.menu_search.clear(); }
    pub fn menu_norm(s: &str) -> String {
        s.chars().map(|ch| char::from_u32(match ch.to_lowercase().next().unwrap_or(ch) as u32 {
            224|226|228 => 97, 231 => 99, 232..=235 => 101, 238|239 => 105, 244|246 => 111, 249|251|252 => 117, x => x
        }).unwrap_or(ch)).collect()
    } pub fn menu_typeahead(&mut self, c: char) {
        let Some(m) = self.menu_open else {
            return;
        };
        if m == 2 {
            return;
        } let find = |s: &str| Self::menu_items(m).iter().position(|it| Self::menu_norm(it).starts_with(s));
        let mut s = self.menu_search.clone();
        s.push_str(&Self::menu_norm(&c.to_string()));
        if let Some(i) = find(&s) {
            self.menu_search = s;
            self.menu_item = i;
        } else {
            let one = Self::menu_norm(&c.to_string());
            if let Some(i) = find(&one) {
                self.menu_search = one;
                self.menu_item = i;
            }
        } self.status_message = format!("Menu : {}", self.menu_search);
        if Self::menu_items(m).iter().filter(|it| Self::menu_norm(it).starts_with(&self.menu_search)).count() == 1 {
            self.execute_menu_item();
        }
    } pub fn menu_backspace(&mut self) {
        self.menu_search.pop();
        if let Some(m) = self.menu_open {
            if let Some(i) = Self::menu_items(m).iter().position(|it| Self::menu_norm(it).starts_with(&self.menu_search)) {
                self.menu_item = i;
            }
        } self.status_message = format!("Menu : {}", self.menu_search);
    } pub fn execute_menu_item(&mut self) {
        let Some(m) = self.menu_open else { return; };
        if m == 2 {
            let ps = self.projects_cache.clone();
            let base = ps.len().max(1);
            self.menu_open = None;
            if self.menu_item == base + 1 { self.open_destroy_project_modal(); }
            else if let Some((_, dir)) = ps.get(self.menu_item).cloned() { self.switch_project(dir); }
            return;
        }
        self.menu_open = None;
        match (m, self.menu_item) {
            (0, 0) => self.open_export_modal(), (0, 1) => self.open_archive_modal(), (0, 2) => self.open_crates_modal(), (0, 3) => self.open_cargo_modal(),
            (0, 4) => self.open_git_dialog(),
            (0, 5) => { self.refresh_view(); self.status_message = "Arborescence rafraîchie".into(); } (0, 6) => self.open_makepkg_modal(),
            (1, 0) => self.toggle_clip_viewer(), (1, 1) => { self.modal = Some(crate::app::Modal::Log); self.log_cursor = 0; } (1, 2) => { self.modal = Some(crate::app::Modal::Todo); } _ => {}
        }
    }
}
