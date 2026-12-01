//! A tiny markdown highlighter shared by the TUI preview and `jotr show`.
//! It styles whole lines and a few inline elements; it does not reflow text.

/// Semantic style of a text span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Plain,
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Quote,
    Code,
    InlineCode,
    Bold,
    Tag,
    Link,
    Rule,
    Checked,
    Unchecked,
}

pub type Span = (Style, String);
pub type Line = Vec<Span>;

/// Splits markdown into styled lines.
pub fn highlight(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut in_code = false;
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            lines.push(vec![(Style::Code, raw.to_string())]);
            continue;
        }
        if in_code {
            lines.push(vec![(Style::Code, raw.to_string())]);
            continue;
        }
        let line = if let Some(rest) = trimmed.strip_prefix("### ") {
            vec![(Style::Heading3, format!("### {rest}"))]
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            vec![(Style::Heading2, format!("## {rest}"))]
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            vec![(Style::Heading1, format!("# {rest}"))]
        } else if trimmed == "---" || trimmed == "***" {
            vec![(Style::Rule, "─".repeat(40))]
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            let mut v = vec![(Style::Quote, "▌ ".to_string())];
            v.extend(
                inline(rest)
                    .into_iter()
                    .map(|(s, t)| (if s == Style::Plain { Style::Quote } else { s }, t)),
            );
            v
        } else if let Some((marker, rest)) = list_item(trimmed) {
            let indent = " ".repeat(raw.len() - trimmed.len());
            let mut v = vec![(Style::Plain, indent)];
            if let Some(rest) = rest.strip_prefix("[ ] ") {
                v.push((Style::Unchecked, "□ ".into()));
                v.extend(inline(rest));
            } else if let Some(rest) = rest
                .strip_prefix("[x] ")
                .or_else(|| rest.strip_prefix("[X] "))
            {
                v.push((Style::Checked, "■ ".into()));
                v.extend(inline(rest));
            } else {
                v.push((Style::Bullet, marker));
                v.extend(inline(rest));
            }
            v
        } else {
            inline(raw)
        };
        lines.push(line);
    }
    lines
}

fn list_item(line: &str) -> Option<(String, &str)> {
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(m) {
            return Some(("• ".to_string(), rest));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        return Some((format!("{}. ", &line[..digits]), &line[digits + 2..]));
    }
    None
}

/// Styles `code`, **bold**, #tags and [links](url) within a line.
pub fn inline(text: &str) -> Line {
    let mut spans: Line = Vec::new();
    let mut plain = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let flush = |plain: &mut String, spans: &mut Line| {
        if !plain.is_empty() {
            spans.push((Style::Plain, std::mem::take(plain)));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '`'
            && let Some(end) = find(&chars, i + 1, "`")
        {
            flush(&mut plain, &mut spans);
            spans.push((Style::InlineCode, chars[i + 1..end].iter().collect()));
            i = end + 1;
            continue;
        }
        if c == '*'
            && chars.get(i + 1) == Some(&'*')
            && let Some(end) = find(&chars, i + 2, "**")
        {
            flush(&mut plain, &mut spans);
            spans.push((Style::Bold, chars[i + 2..end].iter().collect()));
            i = end + 2;
            continue;
        }
        if c == '#' && (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(') {
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_alphanumeric() || matches!(chars[j], '-' | '_' | '/'))
            {
                j += 1;
            }
            if chars[i + 1..j].iter().any(|c| c.is_alphabetic()) {
                flush(&mut plain, &mut spans);
                spans.push((Style::Tag, chars[i..j].iter().collect()));
                i = j;
                continue;
            }
        }
        if c == '['
            && let Some(close) = find(&chars, i + 1, "](")
            && let Some(end) = find(&chars, close + 2, ")")
        {
            flush(&mut plain, &mut spans);
            spans.push((Style::Link, chars[i + 1..close].iter().collect()));
            i = end + 1;
            continue;
        }
        plain.push(c);
        i += 1;
    }
    flush(&mut plain, &mut spans);
    spans
}

fn find(chars: &[char], from: usize, pat: &str) -> Option<usize> {
    let pat: Vec<char> = pat.chars().collect();
    (from..chars.len().saturating_sub(pat.len() - 1)).find(|&k| chars[k..k + pat.len()] == pat[..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styles(line: &Line) -> Vec<Style> {
        line.iter().map(|(s, _)| *s).collect()
    }

    #[test]
    fn headings_lists_and_code() {
        let lines =
            highlight("# Title\n## Sub\n- item\n1. first\n```\nlet x = 1; # no tag\n```\n---");
        assert_eq!(styles(&lines[0]), [Style::Heading1]);
        assert_eq!(styles(&lines[1]), [Style::Heading2]);
        assert_eq!(
            styles(&lines[2]),
            [Style::Plain, Style::Bullet, Style::Plain]
        );
        assert_eq!(lines[3][1].1, "1. ");
        assert_eq!(styles(&lines[5]), [Style::Code]);
        assert_eq!(styles(&lines[7]), [Style::Rule]);
    }

    #[test]
    fn inline_elements() {
        let line = inline("Run `cargo test` **now** for #release, see [docs](https://x.y)");
        let found: Vec<(Style, &str)> = line.iter().map(|(s, t)| (*s, t.as_str())).collect();
        assert!(found.contains(&(Style::InlineCode, "cargo test")));
        assert!(found.contains(&(Style::Bold, "now")));
        assert!(found.contains(&(Style::Tag, "#release")));
        assert!(found.contains(&(Style::Link, "docs")));
    }

    #[test]
    fn checkboxes_and_quotes() {
        let lines = highlight("- [ ] todo\n- [x] done\n> wise words");
        assert_eq!(lines[0][1], (Style::Unchecked, "□ ".to_string()));
        assert_eq!(lines[1][1], (Style::Checked, "■ ".to_string()));
        assert_eq!(lines[2][0].0, Style::Quote);
    }

    #[test]
    fn unclosed_markers_stay_plain() {
        let line = inline("a `b and **c");
        assert_eq!(line, vec![(Style::Plain, "a `b and **c".to_string())]);
    }
}
