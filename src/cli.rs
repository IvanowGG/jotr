//! Command-line interface.

use crate::editor;
use crate::markdown::{self, Style as Md};
use crate::note::{Note, normalize_tag};
use crate::search::{self, Filter};
use crate::store::{self, DEFAULT_NOTEBOOK, Store};
use crate::tui::{self, app::App};
use crate::util::relative_time;
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use colored::{ColoredString, Colorize};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;

const EXAMPLES: &str = "\
Examples:
  jotr                                   open the TUI
  jotr new \"Sprint planning\" -n work -t meeting -m \"Agenda: ...\"
  echo \"- buy milk\" | jotr new Groceries -n home -m -
  jotr list -n work -t meeting           notes in a notebook with a tag
  jotr search \"release chk\"              fuzzy search titles, tags and text
  jotr show sprint-planning              print a note with highlighting
  jotr edit sprint                       open in $EDITOR (unique match is enough)
  jotr tags                              all tags with counts
  jotr daily -m \"shipped v1.1\"         timestamped entry in today's journal note
  jotr append groceries -m \"- coffee\"  add a line to an existing note

Notes live in --dir / $JOTR_DIR (default: your data dir + /jotr) as plain .md files;
sub-folders are notebooks.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

/// A fast terminal notebook: markdown notes as plain files, with a TUI and a scriptable CLI.
#[derive(Debug, Parser)]
#[command(name = "jotr", version, about, after_help = EXAMPLES)]
pub struct Cli {
    /// Notes folder
    #[arg(short, long, env = "JOTR_DIR", global = true, value_name = "DIR")]
    pub dir: Option<PathBuf>,

    /// When to use colors
    #[arg(long, value_enum, default_value_t = ColorChoice::Auto, global = true)]
    pub color: ColorChoice,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Open the interactive TUI (default)
    Tui,
    /// Create a note
    New {
        /// Note title
        #[arg(required = true, num_args = 1..)]
        title: Vec<String>,
        /// Notebook (folder); created if missing
        #[arg(short, long, default_value = DEFAULT_NOTEBOOK)]
        notebook: String,
        /// Tag (repeatable, or comma separated)
        #[arg(short, long = "tag", value_delimiter = ',')]
        tags: Vec<String>,
        /// Body text; `-` reads it from stdin
        #[arg(short, long, allow_hyphen_values = true)]
        message: Option<String>,
        /// Open the new note in $EDITOR
        #[arg(short, long)]
        edit: bool,
    },
    /// List notes (newest first)
    #[command(alias = "ls")]
    List {
        #[arg(short, long)]
        notebook: Option<String>,
        #[arg(short, long)]
        tag: Option<String>,
        /// Show at most N notes
        #[arg(short, long)]
        limit: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    /// Fuzzy search titles, tags and text
    #[command(alias = "s")]
    Search {
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        #[arg(short, long)]
        notebook: Option<String>,
        #[arg(short, long)]
        tag: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Print a note with markdown highlighting
    #[command(alias = "cat")]
    Show {
        /// Note id (notebook/slug), slug or a unique part of the title
        note: String,
        /// Print the raw file instead
        #[arg(long)]
        raw: bool,
    },
    /// Open a note in $EDITOR
    Edit { note: String },
    /// Delete a note
    #[command(alias = "rm")]
    Delete {
        note: String,
        /// Do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// Move a note to another notebook
    #[command(alias = "mv")]
    Move { note: String, notebook: String },
    /// List tags with note counts
    Tags {
        #[arg(long)]
        json: bool,
    },
    /// List notebooks with note counts
    Notebooks {
        #[arg(long)]
        json: bool,
    },
    /// Append text to a note (`-` reads stdin)
    Append {
        /// Note id, slug or unique part of the title
        note: String,
        /// Text to append; `-` reads stdin
        #[arg(short, long, allow_hyphen_values = true)]
        message: String,
    },
    /// Today's journal note: append a timestamped entry with -m, otherwise open it in $EDITOR
    Daily {
        /// Entry to append as "- HH:MM text"
        #[arg(short, long, allow_hyphen_values = true)]
        message: Option<String>,
        /// Another day (YYYY-MM-DD)
        #[arg(long, value_name = "DATE")]
        date: Option<chrono::NaiveDate>,
        /// Only print the note's path
        #[arg(long)]
        path: bool,
    },
    /// Print the notes folder
    Path,
    /// Render one TUI frame as text (for docs and tests)
    #[command(hide = true)]
    Snapshot {
        #[arg(long, default_value_t = 120)]
        width: u16,
        #[arg(long, default_value_t = 32)]
        height: u16,
        /// Keys to press first, e.g. "/rust<Enter>t<Down>"
        #[arg(long, default_value = "")]
        keys: String,
        /// No ANSI colors
        #[arg(long)]
        plain: bool,
    },
}

fn setup_colors(choice: ColorChoice) {
    let enabled = match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
    };
    colored::control::set_override(enabled);
}

pub fn run(cli: Cli) -> Result<()> {
    setup_colors(cli.color);
    let store = Store::new(cli.dir.clone().unwrap_or_else(Store::default_root));
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match cli.command.unwrap_or(Command::Tui) {
        Command::Tui => {
            drop(out);
            tui::run(store)?;
        }
        Command::New {
            title,
            notebook,
            tags,
            message,
            edit,
        } => {
            let body = match message.as_deref() {
                Some("-") => {
                    let mut s = String::new();
                    io::stdin().read_to_string(&mut s)?;
                    s
                }
                Some(m) => m.to_string(),
                None => String::new(),
            };
            let note = store.create(&notebook, &title.join(" "), &tags, &body)?;
            writeln!(out, "{} {}", "created".green().bold(), note.path.display())?;
            if edit {
                editor::open(&note.path)?;
            }
        }
        Command::List {
            notebook,
            tag,
            limit,
            json,
        } => {
            let notes = store.load()?;
            let filter = Filter {
                notebook,
                tag: tag.map(|t| normalize_tag(&t)),
                query: String::new(),
            };
            let hits = search::filter(&notes, &filter);
            let selected: Vec<&Note> = hits
                .iter()
                .take(limit.unwrap_or(usize::MAX))
                .map(|h| &notes[h.index])
                .collect();
            if json {
                writeln!(out, "{}", notes_json(&selected)?)?;
            } else if selected.is_empty() {
                writeln!(out, "{}", "No notes found.".dimmed())?;
            } else {
                print_table(&mut out, &selected, None)?;
            }
        }
        Command::Search {
            query,
            notebook,
            tag,
            json,
        } => {
            let notes = store.load()?;
            let query = query.join(" ");
            let filter = Filter {
                notebook,
                tag: tag.map(|t| normalize_tag(&t)),
                query: query.clone(),
            };
            let hits = search::filter(&notes, &filter);
            let selected: Vec<&Note> = hits.iter().map(|h| &notes[h.index]).collect();
            if json {
                writeln!(out, "{}", notes_json(&selected)?)?;
            } else if selected.is_empty() {
                writeln!(out, "{}", format!("No notes match '{query}'.").dimmed())?;
            } else {
                print_table(&mut out, &selected, Some(&query))?;
            }
        }
        Command::Show { note, raw } => {
            let notes = store.load()?;
            let note = store.find(&notes, &note)?;
            if raw {
                let content = std::fs::read_to_string(&note.path)?;
                write!(out, "{content}")?;
            } else {
                print_note(&mut out, note)?;
            }
        }
        Command::Edit { note } => {
            let notes = store.load()?;
            let note = store.find(&notes, &note)?;
            editor::open(&note.path)?;
        }
        Command::Delete { note, yes } => {
            let notes = store.load()?;
            let note = store.find(&notes, &note)?;
            if !yes {
                write!(out, "Delete {} ({})? [y/N] ", note.id.bold(), note.title)?;
                out.flush()?;
                let mut answer = String::new();
                io::stdin().lock().read_line(&mut answer)?;
                if !matches!(answer.trim(), "y" | "Y" | "yes") {
                    writeln!(out, "{}", "cancelled".yellow())?;
                    return Ok(());
                }
            }
            store.delete(note)?;
            writeln!(out, "{} {}", "deleted".red().bold(), note.id)?;
        }
        Command::Move { note, notebook } => {
            let notes = store.load()?;
            let note = store.find(&notes, &note)?;
            let target = store.move_to(note, &notebook)?;
            writeln!(
                out,
                "{} {} -> {}",
                "moved".green().bold(),
                note.id,
                target.display()
            )?;
        }
        Command::Tags { json } => {
            let notes = store.load()?;
            let tags = store::tag_counts(&notes);
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&tags)?)?;
            } else if tags.is_empty() {
                writeln!(out, "{}", "No tags yet.".dimmed())?;
            } else {
                let width = tags.keys().map(|t| t.chars().count()).max().unwrap_or(0) + 1;
                for (tag, count) in tags {
                    writeln!(
                        out,
                        "{:<width$}  {}",
                        format!("#{tag}").magenta(),
                        count.to_string().dimmed()
                    )?;
                }
            }
        }
        Command::Notebooks { json } => {
            let notes = store.load()?;
            let books = store.notebooks(&notes);
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&books)?)?;
            } else if books.is_empty() {
                writeln!(out, "{}", "No notebooks yet.".dimmed())?;
            } else {
                let width = books.keys().map(|t| t.chars().count()).max().unwrap_or(0);
                for (name, count) in books {
                    writeln!(
                        out,
                        "{:<width$}  {}",
                        name.blue().bold(),
                        count.to_string().dimmed()
                    )?;
                }
            }
        }
        Command::Append { note, message } => {
            let notes = store.load()?;
            let note = store.find(&notes, &note)?;
            let text = read_message(&message)?;
            store.append(note, &text)?;
            writeln!(out, "{} {}", "appended to".green().bold(), note.id)?;
        }
        Command::Daily {
            message,
            date,
            path,
        } => {
            let day = date.unwrap_or_else(|| chrono::Local::now().date_naive());
            let note = store.daily(day)?;
            if path {
                writeln!(out, "{}", note.path.display())?;
            } else if let Some(m) = message {
                let text = read_message(&m)?;
                let time = chrono::Local::now().format("%H:%M");
                store.append(&note, &format!("- {time} {}", text.trim()))?;
                writeln!(out, "{} {}", "logged in".green().bold(), note.id)?;
            } else {
                editor::open(&note.path)?;
            }
        }
        Command::Path => writeln!(out, "{}", store.root().display())?,
        Command::Snapshot {
            width,
            height,
            keys,
            plain,
        } => {
            let mut app = App::new(store)?;
            for key in parse_keys(&keys)? {
                app.handle_key(key);
            }
            let buf = tui::render_buffer(&app, width, height)?;
            let text = if plain {
                tui::buffer_to_text(&buf)
            } else {
                tui::buffer_to_ansi(&buf)
            };
            write!(out, "{text}")?;
        }
    }
    Ok(())
}

/// `-` reads the text from stdin.
fn read_message(m: &str) -> Result<String> {
    if m == "-" {
        let mut s = String::new();
        io::stdin().read_to_string(&mut s)?;
        Ok(s)
    } else {
        Ok(m.to_string())
    }
}

/// Parses a key script: plain characters plus `<Enter>`, `<Esc>`, `<Tab>`, `<Up>`, `<Down>`, ...
pub fn parse_keys(script: &str) -> Result<Vec<KeyEvent>> {
    let mut keys = Vec::new();
    let mut rest = script;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
        {
            let name = &rest[1..end];
            let code = match name.to_ascii_lowercase().as_str() {
                "enter" => KeyCode::Enter,
                "esc" => KeyCode::Esc,
                "tab" => KeyCode::Tab,
                "backtab" => KeyCode::BackTab,
                "up" => KeyCode::Up,
                "down" => KeyCode::Down,
                "left" => KeyCode::Left,
                "right" => KeyCode::Right,
                "bs" | "backspace" => KeyCode::Backspace,
                "lt" => KeyCode::Char('<'),
                other => bail!("unknown key <{other}>"),
            };
            keys.push(KeyEvent::new(code, KeyModifiers::NONE));
            rest = &rest[end + 1..];
        } else {
            keys.push(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
            rest = &rest[c.len_utf8()..];
        }
    }
    Ok(keys)
}

fn notes_json(notes: &[&Note]) -> Result<String> {
    serde_json::to_string_pretty(notes).context("cannot serialize notes")
}

fn print_table(out: &mut dyn Write, notes: &[&Note], query: Option<&str>) -> Result<()> {
    let id_width = notes
        .iter()
        .map(|n| n.id.chars().count())
        .max()
        .unwrap_or(0)
        .min(40);
    let title_width = notes
        .iter()
        .map(|n| n.title.chars().count())
        .max()
        .unwrap_or(0)
        .min(40);
    for n in notes {
        let tags = n
            .tags
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" ");
        let when = n.modified.map(relative_time).unwrap_or_default();
        writeln!(
            out,
            "{}  {}  {:>8}  {}",
            pad(&n.title, title_width).bold(),
            pad(&n.id, id_width).blue(),
            when.dimmed(),
            tags.magenta()
        )?;
        if let Some(q) = query
            && let Some(line) = search::matching_line(n, q)
        {
            writeln!(
                out,
                "    {} {}",
                "↳".dimmed(),
                line.chars().take(100).collect::<String>().dimmed()
            )?;
        }
    }
    Ok(())
}

fn pad(s: &str, width: usize) -> String {
    let count = s.chars().count();
    if count > width {
        let mut t: String = s.chars().take(width.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        format!("{s}{}", " ".repeat(width - count))
    }
}

fn paint(style: Md, text: &str) -> ColoredString {
    match style {
        Md::Plain => text.normal(),
        Md::Heading1 => text.cyan().bold(),
        Md::Heading2 => text.bright_blue().bold(),
        Md::Heading3 => text.blue().bold(),
        Md::Bullet | Md::Unchecked => text.yellow(),
        Md::Quote | Md::Rule => text.dimmed(),
        Md::Code | Md::InlineCode | Md::Checked => text.green(),
        Md::Bold => text.bold(),
        Md::Tag => text.magenta(),
        Md::Link => text.bright_blue().underline(),
    }
}

fn print_note(out: &mut dyn Write, note: &Note) -> Result<()> {
    writeln!(out, "{}", note.title.bold().cyan())?;
    let mut meta = vec![note.id.blue().to_string()];
    if let Some(c) = note.created {
        meta.push(
            format!("created {}", c.format("%Y-%m-%d %H:%M"))
                .dimmed()
                .to_string(),
        );
    }
    if !note.tags.is_empty() {
        meta.push(
            note.tags
                .iter()
                .map(|t| format!("#{t}"))
                .collect::<Vec<_>>()
                .join(" ")
                .magenta()
                .to_string(),
        );
    }
    writeln!(out, "{}", meta.join(&" · ".dimmed().to_string()))?;
    writeln!(out)?;
    for line in markdown::highlight(note.content_without_title()) {
        let text: String = line.iter().map(|(s, t)| paint(*s, t).to_string()).collect();
        writeln!(out, "{text}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_key_scripts() {
        let keys = parse_keys("/ab<Enter><down><lt>").unwrap();
        let codes: Vec<KeyCode> = keys.iter().map(|k| k.code).collect();
        assert_eq!(
            codes,
            [
                KeyCode::Char('/'),
                KeyCode::Char('a'),
                KeyCode::Char('b'),
                KeyCode::Enter,
                KeyCode::Down,
                KeyCode::Char('<')
            ]
        );
        assert!(parse_keys("<Nope>").is_err());
    }

    #[test]
    fn pads_and_truncates() {
        assert_eq!(pad("ab", 4), "ab  ");
        assert_eq!(pad("abcdef", 4), "abc…");
    }
}
