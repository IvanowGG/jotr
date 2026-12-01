# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] - 2026-12-01

### Added

- `jotr daily`: today's journal note (`journal/YYYY-MM-DD.md`, tagged `journal`); `-m` logs a timestamped entry,
  without it the note opens in `$EDITOR`; `--date` for other days, `--path` to print the file.
- `jotr append <note> -m TEXT` (or `-m -` for stdin) adds lines to an existing note.

## [1.0.0] - 2026-12-01

### Added

- TUI with notebook sidebar, note list, highlighted markdown preview, live fuzzy search, tag filter popup,
  new / edit / delete (with confirmation) and a help overlay.
- CLI commands `new`, `list`, `search`, `show`, `edit`, `rm`, `mv`, `tags`, `notebooks`, `path`, with `--json` output.
- Notes as plain markdown files with optional front matter (`title`, `tags`, `created`) and `#hashtags`.
- `$VISUAL` / `$EDITOR` integration; `JOTR_DIR` / `--dir` for the notes folder.
- Release binaries for Linux (gnu, musl), macOS (x86_64, arm64) and Windows.

[Unreleased]: https://github.com/IvanowGG/jotr/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/IvanowGG/jotr/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/IvanowGG/jotr/releases/tag/v1.0.0
