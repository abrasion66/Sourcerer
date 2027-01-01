//! Bandeau d'information temporaire, positif, negatif, arc-en-ciel.
//! Piege : le negatif attend un clic, les autres s'expirent seuls.
use crate::theme::Theme;
use ratatui::{layout::{Alignment, Rect}, style::{Color, Modifier, Style}, text::{Line, Span}, widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap}, Frame};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct SplashInfo { until: Option<Instant>, negative: bool, action: String, color: Color, dx: i16, dy: i16, rainbow: bool, since: Option<Instant> }

fn rainbow_color(hue: f32) -> Color {
    let h = hue.rem_euclid(360.0) / 60.0; let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u8 { 0 => (1.0, x, 0.0), 1 => (x, 1.0, 0.0), 2 => (0.0, 1.0, x), 3 => (0.0, x, 1.0), 4 => (x, 0.0, 1.0), _ => (1.0, 0.0, x) };
    Color::Rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

impl SplashInfo {
    fn jitter(&mut self) { let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0); self.dx = (n % 31) as i16 - 15; self.dy = ((n / 31) % 25) as i16 - 12; }
    pub fn positive(&mut self, action: impl Into<String>) { self.jitter(); self.action = action.into(); self.negative = false; self.rainbow = false; self.color = Theme::OK; self.until = Some(Instant::now() + Duration::from_secs(1)); }
    pub fn negative(&mut self, action: impl Into<String>) { self.jitter(); self.action = action.into(); self.negative = true; self.rainbow = false; self.color = Theme::ERR; self.until = None; }
    pub fn colored(&mut self, action: impl Into<String>, color: Color, sticky: bool) { self.jitter(); self.action = action.into(); self.color = color; self.rainbow = false; self.negative = sticky; self.until = if sticky { None } else { Some(Instant::now() + Duration::from_secs(1)) }; }
    pub fn rainbow(&mut self, action: impl Into<String>) { self.jitter(); self.action = action.into(); self.negative = true; self.rainbow = true; self.since = Some(Instant::now()); self.until = None; }
    pub fn countdown(&mut self, action: String) { if self.action.is_empty() { self.jitter(); } self.action = action; self.negative = true; self.rainbow = true; if self.since.is_none() { self.since = Some(Instant::now()); } self.until = None; }
    pub fn progress(&mut self, action: String) { if self.action.is_empty() { self.jitter(); } self.action = action; self.negative = true; self.rainbow = false; self.color = Theme::WARN; self.until = None; }
    pub fn close_negative(&mut self) -> bool { if self.negative && !self.action.is_empty() { self.action.clear(); self.negative = false; true } else { false } }
    pub fn render(&self, frame: &mut Frame) {
        if self.action.is_empty() || (!self.negative && !self.until.is_some_and(|u| Instant::now() < u)) { return; }
        let mut act = self.action.as_str();
        if let Some(rest) = act.strip_prefix("#") { if let Some((_, tail)) = rest.split_once(" ") { act = tail; } }
        act = act.strip_prefix("ERREUR : ").unwrap_or(act);
        if let Some((_, tail)) = act.split_once(" — ") { act = tail; }
        act = act.split(" →").next().unwrap_or(act);
        let elapsed = self.since.map(|s| s.elapsed().as_millis() as f32).unwrap_or(0.0);
        let color = if self.rainbow { rainbow_color(elapsed / 6.0) } else { self.color };
        let w = (act.chars().count().min(68) as u16 + 12).clamp(26, 80).min(frame.area().width);
        let inner = (w.saturating_sub(4)).max(1) as usize; let lines = act.chars().count().div_ceil(inner); let h = ((lines + 4) as u16).min(frame.area().height);
        let (fw, fh) = (frame.area().width, frame.area().height); let x = (((fw - w) / 2) as i32 + fw as i32 * self.dx as i32 / 100).clamp(0, (fw - w) as i32) as u16;
            let y = (((fh - h) / 2) as i32 + fh as i32 * self.dy as i32 / 100).clamp(0, (fh - h) as i32) as u16; let area = Rect::new(x, y, w, h);
        frame.render_widget(Clear, area);
        let block = Block::default().borders(Borders::ALL).border_type(BorderType::Double).border_style(Style::default().fg(color));
        let text = if self.rainbow {
            let spans: Vec<Span> = act.chars().enumerate().map(|(i, c)| Span::styled(c.to_string(), Style::default().fg(rainbow_color(i as f32 * 14.0 + elapsed / 6.0)).add_modifier(Modifier::BOLD))).collect();
            vec![Line::from(""), Line::from(spans), Line::from("")]
        } else { vec![Line::from(""), Line::from(Span::styled(act.to_string(), Style::default().fg(color).add_modifier(Modifier::BOLD))), Line::from("")] };
        frame.render_widget(Paragraph::new(text).alignment(Alignment::Center).wrap(Wrap { trim: true }).block(block), area);
    }
}

#[cfg(test)]
mod tests {
    use super::SplashInfo;
    #[test] fn negatif_attend_clic() { let mut s = SplashInfo::default(); s.negative("Erreur"); assert!(s.close_negative()); assert!(!s.close_negative()); }
    #[test] fn positif_ne_bloque_pas() { let mut s = SplashInfo::default(); s.positive("OK"); assert!(!s.close_negative()); }
    #[test] fn arc_en_ciel_attend_clic() { let mut s = SplashInfo::default(); s.rainbow("copié"); assert!(s.close_negative()); assert!(!s.close_negative()); }
}
