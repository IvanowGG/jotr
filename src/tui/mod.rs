//! Terminal UI: event loop, editor hand-off and text snapshots.

pub mod app;
pub mod ui;

use crate::editor;
use crate::store::Store;
use anyhow::Result;
use app::{Action, App};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::{DefaultTerminal, Terminal};
use std::io::stdout;

/// Runs the interactive TUI until the user quits.
pub fn run(store: Store) -> Result<()> {
    let mut app = App::new(store)?;
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|f| ui::draw(f, app))?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match app.handle_key(key) {
            Action::None => {}
            Action::Quit => return Ok(()),
            Action::Edit(path) => {
                disable_raw_mode()?;
                execute!(stdout(), LeaveAlternateScreen)?;
                let result = editor::open(&path);
                enable_raw_mode()?;
                execute!(stdout(), EnterAlternateScreen)?;
                terminal.clear()?;
                if let Err(e) = result {
                    app.status = Some(format!("editor failed: {e:#}"));
                }
                app.reload()?;
                app.select_path(&path);
            }
        }
    }
}

/// Renders one frame of the TUI into an in-memory buffer.
pub fn render_buffer(app: &App, width: u16, height: u16) -> Result<Buffer> {
    let mut terminal = Terminal::new(TestBackend::new(width, height))?;
    terminal.draw(|f| ui::draw(f, app))?;
    Ok(terminal.backend().buffer().clone())
}

/// Converts a buffer to plain text (one line per row, trailing spaces removed).
pub fn buffer_to_text(buf: &Buffer) -> String {
    let area = buf.area;
    let mut out = String::new();
    for y in 0..area.height {
        let mut line = String::new();
        for x in 0..area.width {
            line.push_str(buf[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn ansi_fg(color: Color) -> Option<u8> {
    Some(match color {
        Color::Black => 30,
        Color::Red => 31,
        Color::Green => 32,
        Color::Yellow => 33,
        Color::Blue => 34,
        Color::Magenta => 35,
        Color::Cyan => 36,
        Color::Gray => 37,
        Color::DarkGray => 90,
        Color::LightRed => 91,
        Color::LightGreen => 92,
        Color::LightYellow => 93,
        Color::LightBlue => 94,
        Color::LightMagenta => 95,
        Color::LightCyan => 96,
        Color::White => 97,
        _ => return None,
    })
}

/// Converts a buffer to text with ANSI foreground colors and bold (backgrounds dropped),
/// used for README screenshots.
pub fn buffer_to_ansi(buf: &Buffer) -> String {
    let area = buf.area;
    let mut out = String::new();
    for y in 0..area.height {
        let mut current: Option<(Option<u8>, bool)> = None;
        for x in 0..area.width {
            let cell = &buf[(x, y)];
            // Text drawn on a colored background (badges) would be unreadable without it.
            let fg = if cell.fg == Color::Black && cell.bg != Color::Reset {
                ansi_fg(cell.bg)
            } else {
                ansi_fg(cell.fg)
            };
            let style = (fg, cell.modifier.contains(Modifier::BOLD));
            if current != Some(style) {
                out.push_str("\x1b[0m");
                if style.1 {
                    out.push_str("\x1b[1m");
                }
                if let Some(code) = style.0 {
                    out.push_str(&format!("\x1b[{code}m"));
                }
                current = Some(style);
            }
            out.push_str(cell.symbol());
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path());
        s.create(
            "work",
            "Release checklist",
            &["release".into()],
            "- [x] bump version\n- [ ] tag `v1.0.0`\n\nAsk #qa first",
        )
        .unwrap();
        s.create("home", "Groceries", &[], "milk").unwrap();
        (dir, App::new(s).unwrap())
    }

    #[test]
    fn renders_panels_and_preview() {
        let (_d, app) = app();
        let text = buffer_to_text(&render_buffer(&app, 110, 24).unwrap());
        assert!(text.contains("Notebooks"), "{text}");
        assert!(text.contains("Notes (2)"));
        assert!(text.contains("Groceries"));
        assert!(text.contains("Preview"));
        assert!(text.contains("search"));
    }

    #[test]
    fn renders_search_footer_and_tag_popup() {
        let (_d, mut app) = app();
        let k = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        app.handle_key(k('/'));
        app.handle_key(k('r'));
        app.handle_key(k('e'));
        app.handle_key(k('l'));
        let text = buffer_to_text(&render_buffer(&app, 110, 24).unwrap());
        assert!(text.contains("/  rel"), "{text}");
        assert!(text.contains("Notes (1)"));
        assert!(text.contains("■ bump version"));
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.handle_key(k('t'));
        let text = buffer_to_text(&render_buffer(&app, 110, 24).unwrap());
        assert!(text.contains("Filter by tag"));
        assert!(text.contains("#qa"));
    }

    #[test]
    fn empty_store_shows_hint() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(Store::new(dir.path())).unwrap();
        let text = buffer_to_text(&render_buffer(&app, 90, 20).unwrap());
        assert!(text.contains("No notes yet"));
    }

    #[test]
    fn ansi_dump_has_colors() {
        let (_d, app) = app();
        let ansi = buffer_to_ansi(&render_buffer(&app, 80, 20).unwrap());
        assert!(ansi.contains("\x1b[36m"));
        assert_eq!(ansi.lines().count(), 20);
    }
}
