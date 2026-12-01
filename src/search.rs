//! Fuzzy search and filtering over notes.

use crate::note::Note;
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;

/// Filters applied to the note list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Filter {
    pub notebook: Option<String>,
    pub tag: Option<String>,
    pub query: String,
}

/// A search hit with its score (higher is better).
#[derive(Debug, Clone)]
pub struct Hit {
    pub index: usize,
    pub score: i64,
}

/// Returns indices of matching notes. With a query, results are ranked by fuzzy score
/// (title matches weigh more than body matches); otherwise the input order is kept.
pub fn filter(notes: &[Note], f: &Filter) -> Vec<Hit> {
    let matcher = SkimMatcherV2::default().ignore_case();
    let query = f.query.trim();
    let mut hits: Vec<Hit> = notes
        .iter()
        .enumerate()
        .filter(|(_, n)| f.notebook.as_ref().is_none_or(|nb| &n.notebook == nb))
        .filter(|(_, n)| f.tag.as_ref().is_none_or(|t| n.tags.contains(t)))
        .filter_map(|(index, n)| {
            if query.is_empty() {
                return Some(Hit { index, score: 0 });
            }
            score(&matcher, n, query).map(|score| Hit { index, score })
        })
        .collect();
    if !query.is_empty() {
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    }
    hits
}

fn score(matcher: &SkimMatcherV2, note: &Note, query: &str) -> Option<i64> {
    let title = matcher.fuzzy_match(&note.title, query).map(|s| s * 3);
    let tags = matcher
        .fuzzy_match(&note.tags.join(" "), query)
        .map(|s| s * 2);
    // Body: every whitespace-separated query word must appear somewhere (fuzzy per line is
    // too noisy for long notes), scored by the best-matching line.
    let body = {
        let lower = note.body.to_lowercase();
        let all_words = query
            .split_whitespace()
            .all(|w| lower.contains(&w.to_lowercase()));
        if all_words {
            note.body
                .lines()
                .filter_map(|l| matcher.fuzzy_match(l, query))
                .max()
                .or(Some(1))
        } else {
            None
        }
    };
    [title, tags, body].into_iter().flatten().max()
}

/// First body line containing the query (case-insensitive), for search result context.
pub fn matching_line(note: &Note, query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    note.body
        .lines()
        .map(str::trim)
        .find(|l| l.to_lowercase().contains(&q))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(nb: &str, title: &str, body: &str) -> Note {
        Note::from_content(nb, &crate::note::slugify(title), "x".into(), body).with_title(title)
    }

    impl Note {
        fn with_title(mut self, t: &str) -> Self {
            self.title = t.to_string();
            self
        }
    }

    fn sample() -> Vec<Note> {
        vec![
            note("work", "Sprint planning", "Estimate the #backend tickets"),
            note("home", "Grocery list", "milk, eggs, bread #shopping"),
            note(
                "work",
                "Release checklist",
                "Tag, build, publish the binaries",
            ),
        ]
    }

    #[test]
    fn no_filter_keeps_order() {
        let hits = filter(&sample(), &Filter::default());
        assert_eq!(hits.iter().map(|h| h.index).collect::<Vec<_>>(), [0, 1, 2]);
    }

    #[test]
    fn filters_by_notebook_and_tag() {
        let notes = sample();
        let f = Filter {
            notebook: Some("work".into()),
            ..Default::default()
        };
        assert_eq!(filter(&notes, &f).len(), 2);
        let f = Filter {
            tag: Some("shopping".into()),
            ..Default::default()
        };
        assert_eq!(filter(&notes, &f)[0].index, 1);
    }

    #[test]
    fn fuzzy_title_beats_body() {
        let notes = sample();
        let f = Filter {
            query: "rel chk".into(),
            ..Default::default()
        };
        let hits = filter(&notes, &f);
        assert_eq!(hits[0].index, 2);
        let f = Filter {
            query: "eggs".into(),
            ..Default::default()
        };
        let hits = filter(&notes, &f);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].index, 1);
    }

    #[test]
    fn query_without_match_is_empty() {
        let f = Filter {
            query: "kubernetes".into(),
            ..Default::default()
        };
        assert!(filter(&sample(), &f).is_empty());
    }

    #[test]
    fn finds_matching_line() {
        let n = note("a", "T", "first\nSecond LINE here\n");
        assert_eq!(
            matching_line(&n, "line").as_deref(),
            Some("Second LINE here")
        );
        assert_eq!(matching_line(&n, ""), None);
    }
}
