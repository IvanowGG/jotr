//! A single note: parsing and writing the markdown file with its small front matter.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use serde::Serialize;
use std::path::PathBuf;

/// A markdown note stored as `<root>/<notebook>/<slug>.md`.
#[derive(Debug, Clone, Serialize)]
pub struct Note {
    /// `notebook/slug`
    pub id: String,
    pub notebook: String,
    pub slug: String,
    pub title: String,
    /// Tags from the front matter plus `#hashtags` in the body, lowercase, sorted, unique.
    pub tags: Vec<String>,
    #[serde(skip)]
    pub body: String,
    pub path: PathBuf,
    pub created: Option<DateTime<Local>>,
    pub modified: Option<DateTime<Local>>,
}

/// Front matter fields that jotr understands.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FrontMatter {
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub created: Option<DateTime<Local>>,
}

const DATE_FMT: &str = "%Y-%m-%d %H:%M";

/// Splits a file into front matter and body. Files without front matter are all body.
pub fn parse(content: &str) -> (FrontMatter, String) {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut fm = FrontMatter::default();
    let Some(rest) = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
    else {
        return (fm, content.to_string());
    };
    let Some(end) = find_closing(rest) else {
        return (fm, content.to_string());
    };
    let (header, body) = rest.split_at(end.0);
    let body = &body[end.1..];
    for line in header.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "title" => fm.title = Some(unquote(value).to_string()).filter(|t| !t.is_empty()),
            "tags" => fm.tags = parse_tag_list(value),
            "created" => {
                fm.created = NaiveDateTime::parse_from_str(value, DATE_FMT)
                    .ok()
                    .and_then(|d| Local.from_local_datetime(&d).single())
            }
            _ => {}
        }
    }
    (fm, body.trim_start_matches(['\r', '\n']).to_string())
}

/// Returns (offset of the closing `---` line, length of that line incl. newline).
fn find_closing(rest: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((offset, line.len()));
        }
        offset += line.len();
    }
    None
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
}

/// Parses `[a, b]`, `a, b` or `a b` into normalized tags.
pub fn parse_tag_list(value: &str) -> Vec<String> {
    let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
    let mut tags: Vec<String> = inner
        .split([',', ' '])
        .map(|t| normalize_tag(unquote(t.trim())))
        .filter(|t| !t.is_empty())
        .collect();
    tags.sort();
    tags.dedup();
    tags
}

pub fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('#').to_lowercase()
}

/// Finds `#tags` in a markdown body, ignoring headings (`# Title`) and fenced code blocks.
pub fn hashtags(body: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut in_code = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let at_word_start = i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(';
            if chars[i] == '#' && at_word_start {
                let start = i + 1;
                let mut j = start;
                while j < chars.len()
                    && (chars[j].is_alphanumeric() || matches!(chars[j], '-' | '_' | '/'))
                {
                    j += 1;
                }
                // Needs at least one letter so "#1" or "# Heading" are not tags.
                let word: String = chars[start..j].iter().collect();
                if word.chars().any(char::is_alphabetic) {
                    tags.push(word.to_lowercase());
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }
    tags
}

/// Turns a title into a file-name friendly slug.
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for c in title.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
            dash = false;
        } else if !dash && !slug.is_empty() {
            slug.push('-');
            dash = true;
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "note".to_string()
    } else {
        slug.chars()
            .take(60)
            .collect::<String>()
            .trim_end_matches('-')
            .to_string()
    }
}

/// First markdown heading or first non-empty line, used when there is no `title:`.
pub fn title_from_body(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.trim_start_matches('#').trim().to_string())
        .filter(|t| !t.is_empty())
}

/// Renders a new note file.
pub fn render(title: &str, tags: &[String], created: DateTime<Local>, body: &str) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {title}\n"));
    if !tags.is_empty() {
        out.push_str(&format!("tags: [{}]\n", tags.join(", ")));
    }
    out.push_str(&format!("created: {}\n", created.format(DATE_FMT)));
    out.push_str("---\n\n");
    out.push_str(&format!("# {title}\n\n"));
    if !body.is_empty() {
        out.push_str(body.trim_end());
        out.push('\n');
    }
    out
}

impl Note {
    /// Builds a note from its file content.
    pub fn from_content(notebook: &str, slug: &str, path: PathBuf, content: &str) -> Self {
        let (fm, body) = parse(content);
        let title = fm
            .title
            .or_else(|| title_from_body(&body))
            .unwrap_or_else(|| slug.to_string());
        let mut tags = fm.tags;
        tags.extend(hashtags(&body));
        tags.sort();
        tags.dedup();
        Note {
            id: format!("{notebook}/{slug}"),
            notebook: notebook.to_string(),
            slug: slug.to_string(),
            title,
            tags,
            body,
            path,
            created: fm.created,
            modified: None,
        }
    }

    /// Body without the leading `# Title` heading if it repeats the title.
    pub fn content_without_title(&self) -> &str {
        let trimmed = self.body.trim_start();
        if let Some(first) = trimmed.lines().next()
            && first.trim_start_matches('#').trim() == self.title
            && first.starts_with('#')
        {
            return trimmed[first.len()..].trim_start_matches(['\r', '\n']);
        }
        trimmed
    }

    /// Short single-line excerpt of the body.
    pub fn excerpt(&self, max: usize) -> String {
        let text = self
            .content_without_title()
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with("```"))
            .unwrap_or("")
            .trim_start_matches(['#', '-', '*', '>', ' '])
            .to_string();
        if text.chars().count() > max {
            let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
            s.push('…');
            s
        } else {
            text
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\ntitle: \"Rust tips\"\ntags: [Rust, cli]\ncreated: 2026-11-30 21:15\n---\n\n# Rust tips\n\nUse `cargo clippy`. #tooling and #rust\n\n```sh\n# not a #tag\n```\n";

    #[test]
    fn parses_front_matter() {
        let (fm, body) = parse(SAMPLE);
        assert_eq!(fm.title.as_deref(), Some("Rust tips"));
        assert_eq!(fm.tags, vec!["cli", "rust"]);
        assert_eq!(
            fm.created.unwrap().format("%Y-%m-%d %H:%M").to_string(),
            "2026-11-30 21:15"
        );
        assert!(body.starts_with("# Rust tips"));
    }

    #[test]
    fn no_front_matter_is_all_body() {
        let (fm, body) = parse("# Hello\nworld");
        assert_eq!(fm, FrontMatter::default());
        assert_eq!(body, "# Hello\nworld");
        let (_, body) = parse("---\nunclosed");
        assert_eq!(body, "---\nunclosed");
    }

    #[test]
    fn handles_crlf() {
        let (fm, body) = parse("---\r\ntitle: Win\r\n---\r\nbody\r\n");
        assert_eq!(fm.title.as_deref(), Some("Win"));
        assert_eq!(body, "body\r\n");
    }

    #[test]
    fn extracts_hashtags() {
        let tags =
            hashtags("# Heading\nSee #Ideas, (#work) and #2024 or a#b #x-y\n```\n#code\n```");
        assert_eq!(tags, vec!["ideas", "work", "x-y"]);
    }

    #[test]
    fn note_merges_tags_and_title() {
        let note = Note::from_content("dev", "rust-tips", "x.md".into(), SAMPLE);
        assert_eq!(note.id, "dev/rust-tips");
        assert_eq!(note.title, "Rust tips");
        assert_eq!(note.tags, vec!["cli", "rust", "tooling"]);
        assert!(
            note.content_without_title()
                .starts_with("Use `cargo clippy`")
        );
        assert_eq!(note.excerpt(10), "Use `carg…");
    }

    #[test]
    fn title_falls_back_to_heading_or_slug() {
        let n = Note::from_content("a", "slug", "x".into(), "\n## Shopping list\n- milk");
        assert_eq!(n.title, "Shopping list");
        let n = Note::from_content("a", "slug", "x".into(), "");
        assert_eq!(n.title, "slug");
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
        assert_eq!(slugify("  Ünïcode   title "), "ünïcode-title");
        assert_eq!(slugify("!!!"), "note");
    }

    #[test]
    fn render_round_trips() {
        let created = Local.with_ymd_and_hms(2026, 12, 1, 9, 30, 0).unwrap();
        let text = render("Plan", &["work".into()], created, "Do things");
        let note = Note::from_content("w", "plan", "p".into(), &text);
        assert_eq!(note.title, "Plan");
        assert_eq!(note.tags, vec!["work"]);
        assert_eq!(note.created, Some(created));
        assert_eq!(note.content_without_title(), "Do things\n");
    }

    #[test]
    fn tag_lists() {
        assert_eq!(parse_tag_list("[a, #B, a]"), vec!["a", "b"]);
        assert_eq!(parse_tag_list("x y"), vec!["x", "y"]);
        assert!(parse_tag_list("[]").is_empty());
    }
}
