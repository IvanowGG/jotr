//! Small formatting helpers.

use chrono::{DateTime, Local};

/// "just now", "5m ago", "3h ago", "2d ago" or a date for older timestamps.
pub fn relative_time(t: DateTime<Local>) -> String {
    relative_to(t, Local::now())
}

pub fn relative_to(t: DateTime<Local>, now: DateTime<Local>) -> String {
    let secs = (now - t).num_seconds();
    match secs {
        s if s < 60 => "just now".to_string(),
        s if s < 3600 => format!("{}m ago", s / 60),
        s if s < 86_400 => format!("{}h ago", s / 3600),
        s if s < 7 * 86_400 => format!("{}d ago", s / 86_400),
        _ => t.format("%Y-%m-%d").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    #[test]
    fn relative_times() {
        let now = Local.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap();
        assert_eq!(relative_to(now - Duration::seconds(5), now), "just now");
        assert_eq!(relative_to(now - Duration::minutes(5), now), "5m ago");
        assert_eq!(relative_to(now - Duration::hours(3), now), "3h ago");
        assert_eq!(relative_to(now - Duration::days(2), now), "2d ago");
        assert_eq!(relative_to(now - Duration::days(30), now), "2026-11-01");
    }
}

/// Shows `path` with the home directory as `~`, keeping only the last `max` characters.
pub fn short_path(path: &std::path::Path, max: usize) -> String {
    let mut s = path.display().to_string().replace('\\', "/");
    if let Some(home) = dirs::home_dir() {
        let home = home.display().to_string().replace('\\', "/");
        if let Some(rest) = s.strip_prefix(&home) {
            s = format!("~{rest}");
        }
    }
    let count = s.chars().count();
    if count > max {
        let tail: String = s.chars().skip(count - max + 1).collect();
        format!("…{tail}")
    } else {
        s
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn shortens_long_paths() {
        let p = std::path::Path::new("/very/long/path/to/some/notes");
        assert_eq!(short_path(p, 100), "/very/long/path/to/some/notes");
        assert_eq!(short_path(p, 11), "…some/notes");
    }
}
