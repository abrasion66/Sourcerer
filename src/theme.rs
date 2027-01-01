//! Couleurs et styles, source unique pour tout le rendu.
use ratatui::style::{Color, Modifier, Style};
pub struct Theme;
impl Theme {
    pub const OK: Color = Color::Rgb(50, 225, 90);
    pub const WARN: Color = Color::Rgb(255, 220, 40);
    pub const ERR: Color = Color::Rgb(255, 65, 65);
    pub const RESTORED: Color = Color::Rgb(255, 130, 255);
    pub const INFO: Color = Color::Rgb(80, 170, 255);
    pub fn border_active() -> Style { Style::default().fg(Color::Cyan) }
    pub fn border_inactive() -> Style { Style::default().fg(Color::DarkGray) }
    pub fn tree_selected() -> Style { Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD) }
    pub fn tree_dir() -> Style { Style::default().fg(Color::Blue).add_modifier(Modifier::BOLD) }
    pub fn tree_file() -> Style { Style::default().fg(Color::White) }
    pub fn inactive() -> Style { Style::default().fg(Color::Rgb(110, 110, 110)) }
    pub fn line_number() -> Style { Style::default().fg(Color::DarkGray) }
    pub fn code_text() -> Style { Style::default().fg(Color::Gray) }
    pub fn status_bar() -> Style { Style::default().fg(Color::White).bg(Color::DarkGray) }
    pub fn ok() -> Style { Style::default().fg(Self::OK).add_modifier(Modifier::BOLD) }
    pub fn warn() -> Style { Style::default().fg(Self::WARN).add_modifier(Modifier::BOLD) }
    pub fn err() -> Style { Style::default().fg(Self::ERR).add_modifier(Modifier::BOLD) }
    pub fn restored() -> Style { Style::default().fg(Self::RESTORED).add_modifier(Modifier::BOLD) }
    pub const DIFF_DEL_BG: Color = Color::Rgb(60, 18, 18); pub const DIFF_ADD_BG: Color = Color::Rgb(16, 52, 24);
    pub const DIFF_DEL_HL: Color = Color::Rgb(140, 35, 35); pub const DIFF_ADD_HL: Color = Color::Rgb(35, 110, 55);
    pub fn diff_del() -> Style { Style::default().fg(Color::Rgb(255, 150, 150)).bg(Self::DIFF_DEL_BG) }
    pub fn tree_hover() -> Style { Style::default().bg(Color::Rgb(35, 45, 60)) }
    pub fn sel_hover() -> Style { Self::tree_hover().fg(Color::White) }
    pub fn ext_rs() -> Style { Style::default().fg(Color::Yellow) } pub fn ext_toml() -> Style { Style::default().fg(Color::Cyan) }
    pub fn ext_md() -> Style { Style::default().fg(Color::Rgb(190, 130, 255)) } pub fn tree_md() -> Style { Self::ext_md() }
    pub fn info() -> Style { Style::default().fg(Self::INFO).add_modifier(Modifier::BOLD) }
}
