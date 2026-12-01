//! Drawing the TUI with ratatui.

use super::app::{App, Focus, Mode};
use crate::markdown::{self, Style as Md};
use crate::util::relative_time;
use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
};

const ACCENT: Color = Color::Cyan;
const MUTED: Color = Color::DarkGray;
const TAG: Color = Color::Magenta;
const SELECTED_BG: Color = Color::Indexed(236);

fn panel(title: &str, focused: bool) -> Block<'static> {
    let border = if focused { ACCENT } else { MUTED };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(border))
        .title(Span::styled(
            format!(" {title} "),
            Style::new()
                .fg(if focused { ACCENT } else { Color::Gray })
                .bold(),
        ))
}

fn highlight() -> Style {
    Style::new()
        .fg(Color::LightYellow)
        .bg(SELECTED_BG)
        .add_modifier(Modifier::BOLD)
}

pub fn draw(frame: &mut Frame, app: &App) {
    let [header, main, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);

    let [books, notes, preview] = Layout::horizontal([
        Constraint::Length(22),
        Constraint::Percentage(38),
        Constraint::Fill(1),
    ])
    .areas(main);
    draw_notebooks(frame, app, books);
    draw_notes(frame, app, notes);
    draw_preview(frame, app, preview);
    draw_footer(frame, app, footer);

    match app.mode {
        Mode::TagPicker => draw_tag_picker(frame, app),
        Mode::ConfirmDelete => draw_confirm(frame, app),
        Mode::Help => draw_help(frame),
        _ => {}
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![
        Span::styled(" jotr ", Style::new().fg(Color::Black).bg(ACCENT).bold()),
        Span::raw(" "),
        Span::styled(
            format!("{} notes", app.notes.len()),
            Style::new().fg(Color::White).bold(),
        ),
        Span::styled(
            format!("  {}", crate::util::short_path(app.store.root(), 40)),
            Style::new().fg(MUTED),
        ),
    ];
    if !app.filter.query.is_empty() {
        spans.push(Span::styled("   search: ", Style::new().fg(MUTED)));
        spans.push(Span::styled(
            app.filter.query.clone(),
            Style::new().fg(Color::Yellow).bold(),
        ));
    }
    if let Some(tag) = &app.filter.tag {
        spans.push(Span::styled("   tag: ", Style::new().fg(MUTED)));
        spans.push(Span::styled(format!("#{tag}"), Style::new().fg(TAG).bold()));
    }
    frame.render_widget(Line::from(spans), area);
}

fn draw_notebooks(frame: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .notebooks
        .iter()
        .enumerate()
        .map(|(i, (name, count))| {
            let icon = if i == 0 { "♦" } else { "›" };
            let width = area.width.saturating_sub(10) as usize;
            ListItem::new(Line::from(vec![
                Span::styled(format!("{icon} "), Style::new().fg(ACCENT)),
                Span::raw(format!("{name:<width$}")),
                Span::styled(format!("{count:>3}"), Style::new().fg(MUTED)),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(panel("Notebooks", app.focus == Focus::Notebooks))
        .highlight_style(highlight())
        .highlight_symbol("►");
    let mut state = ListState::default().with_selected(Some(app.nb_index));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_notes(frame: &mut Frame, app: &App, area: Rect) {
    let width = area.width.saturating_sub(5) as usize;
    let items: Vec<ListItem> = app
        .hits
        .iter()
        .map(|hit| {
            let note = &app.notes[hit.index];
            let title = truncate(&note.title, width);
            let mut meta = vec![
                Span::styled(note.notebook.clone(), Style::new().fg(Color::Blue)),
                Span::styled(
                    note.modified
                        .map(|m| format!(" · {}", relative_time(m)))
                        .unwrap_or_default(),
                    Style::new().fg(MUTED),
                ),
            ];
            for tag in note.tags.iter().take(3) {
                meta.push(Span::styled(format!(" #{tag}"), Style::new().fg(TAG)));
            }
            ListItem::new(Text::from(vec![
                Line::from(Span::styled(title, Style::new().fg(Color::White).bold())),
                Line::from(meta),
                Line::from(""),
            ]))
        })
        .collect();
    let title = format!("Notes ({})", app.hits.len());
    if items.is_empty() {
        let msg = if app.notes.is_empty() {
            "No notes yet. Press n to create one."
        } else {
            "Nothing matches. Press Esc to clear filters."
        };
        frame.render_widget(
            Paragraph::new(msg)
                .style(Style::new().fg(MUTED))
                .wrap(Wrap { trim: true })
                .block(panel(&title, app.focus == Focus::Notes)),
            area,
        );
        return;
    }
    let list = List::new(items)
        .block(panel(&title, app.focus == Focus::Notes))
        .highlight_style(highlight())
        .highlight_symbol("► ");
    let mut state = ListState::default().with_selected(Some(app.selected));
    frame.render_stateful_widget(list, area, &mut state);
}

fn md_style(style: Md) -> Style {
    match style {
        Md::Plain => Style::new().fg(Color::Gray),
        Md::Heading1 => Style::new().fg(ACCENT).bold(),
        Md::Heading2 => Style::new().fg(Color::LightBlue).bold(),
        Md::Heading3 => Style::new().fg(Color::Blue).bold(),
        Md::Bullet => Style::new().fg(Color::Yellow),
        Md::Quote => Style::new().fg(Color::DarkGray).italic(),
        Md::Code | Md::InlineCode => Style::new().fg(Color::Green),
        Md::Bold => Style::new().fg(Color::White).bold(),
        Md::Tag => Style::new().fg(TAG),
        Md::Link => Style::new().fg(Color::LightBlue).underlined(),
        Md::Rule => Style::new().fg(MUTED),
        Md::Checked => Style::new().fg(Color::Green),
        Md::Unchecked => Style::new().fg(Color::Yellow),
    }
}

fn draw_preview(frame: &mut Frame, app: &App, area: Rect) {
    let block = panel("Preview", app.focus == Focus::Preview).padding(Padding::horizontal(1));
    let Some(note) = app.current() else {
        frame.render_widget(block, area);
        return;
    };
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            note.title.clone(),
            Style::new().fg(Color::White).bold(),
        )),
        Line::from(vec![
            Span::styled(note.id.clone(), Style::new().fg(Color::Blue)),
            Span::styled(
                note.created
                    .map(|c| format!(" · created {}", c.format("%Y-%m-%d %H:%M")))
                    .unwrap_or_default(),
                Style::new().fg(MUTED),
            ),
        ]),
    ];
    if !note.tags.is_empty() {
        lines.push(Line::from(
            note.tags
                .iter()
                .map(|t| Span::styled(format!("#{t} "), Style::new().fg(TAG)))
                .collect::<Vec<_>>(),
        ));
    }
    lines.push(Line::from(Span::styled(
        "─".repeat(area.width.saturating_sub(4) as usize),
        Style::new().fg(MUTED),
    )));
    for md_line in markdown::highlight(note.content_without_title()) {
        lines.push(Line::from(
            md_line
                .into_iter()
                .map(|(s, t)| Span::styled(t, md_style(s)))
                .collect::<Vec<_>>(),
        ));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((app.scroll, 0)),
        area,
    );
}

fn key_hint<'a>(key: &'a str, label: &'a str) -> Vec<Span<'a>> {
    vec![
        Span::styled(key, Style::new().fg(ACCENT).bold()),
        Span::styled(format!(" {label}  "), Style::new().fg(MUTED)),
    ]
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let line = match app.mode {
        Mode::Search => Line::from(vec![
            Span::styled(
                " / ",
                Style::new().fg(Color::Black).bg(Color::Yellow).bold(),
            ),
            Span::raw(" "),
            Span::styled(app.input.clone(), Style::new().fg(Color::White)),
            Span::styled("█", Style::new().fg(Color::Yellow)),
            Span::styled("   Enter keep · Esc clear", Style::new().fg(MUTED)),
        ]),
        Mode::NewNote => Line::from(vec![
            Span::styled(
                " new note ",
                Style::new().fg(Color::Black).bg(Color::Green).bold(),
            ),
            Span::raw(" title: "),
            Span::styled(app.input.clone(), Style::new().fg(Color::White)),
            Span::styled("█", Style::new().fg(Color::Green)),
        ]),
        _ => {
            if let Some(status) = &app.status {
                Line::from(Span::styled(
                    format!(" {status}"),
                    Style::new().fg(Color::Green),
                ))
            } else {
                let mut spans = vec![Span::raw(" ")];
                for (k, l) in [
                    ("/", "search"),
                    ("t", "tags"),
                    ("n", "new"),
                    ("e", "edit"),
                    ("d", "delete"),
                    ("Tab", "focus"),
                    ("?", "help"),
                    ("q", "quit"),
                ] {
                    spans.extend(key_hint(k, l));
                }
                Line::from(spans)
            }
        }
    };
    frame.render_widget(line, area);
}

fn popup(frame: &mut Frame, width: u16, height: u16) -> Rect {
    let [area] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(frame.area());
    let [area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);
    frame.render_widget(Clear, area);
    area
}

fn draw_tag_picker(frame: &mut Frame, app: &App) {
    let height = (app.tags.len() as u16 + 2).min(16);
    let area = popup(frame, 34, height);
    let items: Vec<ListItem> = app
        .tags
        .iter()
        .map(|(t, c)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("#{t:<22}"), Style::new().fg(TAG)),
                Span::styled(format!("{c:>4}"), Style::new().fg(MUTED)),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(panel("Filter by tag", true))
        .highlight_style(highlight())
        .highlight_symbol("► ");
    let mut state = ListState::default().with_selected(Some(app.tag_index));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_confirm(frame: &mut Frame, app: &App) {
    let area = popup(frame, 50, 5);
    let name = app.current().map(|n| n.id.clone()).unwrap_or_default();
    let text = Text::from(vec![
        Line::from(vec![
            Span::raw("Delete "),
            Span::styled(name, Style::new().bold()),
        ]),
        Line::from(vec![
            Span::styled("y", Style::new().fg(Color::Red).bold()),
            Span::raw(" delete   "),
            Span::styled("any key", Style::new().fg(ACCENT).bold()),
            Span::raw(" cancel"),
        ]),
    ]);
    frame.render_widget(
        Paragraph::new(text)
            .centered()
            .block(panel("Confirm", true)),
        area,
    );
}

fn draw_help(frame: &mut Frame) {
    let rows = [
        ("j/k ↑/↓", "move"),
        ("Tab h/l", "switch panel"),
        ("/", "fuzzy search (live)"),
        ("t / T", "filter by tag / clear tag"),
        ("Esc", "clear search and tag"),
        ("n", "new note in this notebook"),
        ("Enter e", "edit in $EDITOR"),
        ("d", "delete (asks first)"),
        ("r", "reload from disk"),
        ("q", "quit"),
    ];
    let area = popup(frame, 46, rows.len() as u16 + 2);
    let lines: Vec<Line> = rows
        .iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(format!(" {k:<10}"), Style::new().fg(ACCENT).bold()),
                Span::styled(*v, Style::new().fg(Color::Gray)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(panel("Keys", true)), area);
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}
