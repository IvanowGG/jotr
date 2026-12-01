<div align="center">

# 📝 jotr

**A fast terminal notebook: markdown notes as plain files, with a TUI, fuzzy search and tags.**

[![CI](https://github.com/IvanowGG/jotr/actions/workflows/ci.yml/badge.svg)](https://github.com/IvanowGG/jotr/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/IvanowGG/jotr)](https://github.com/IvanowGG/jotr/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust](https://img.shields.io/badge/rust-1.89%2B-orange?logo=rust)
![ratatui](https://img.shields.io/badge/TUI-ratatui-8a2be2)

<img src="docs/screenshots/tui.png" alt="jotr TUI with notebooks, note list and markdown preview" width="760">

</div>

## Features

- **Plain files, no lock-in**: every note is a `.md` file; every sub-folder is a notebook. Sync it with git,
  Syncthing or Dropbox, edit it with anything.
- **TUI** (ratatui + crossterm): notebook sidebar, note list, highlighted markdown preview, live **fuzzy search**,
  **tag filter** popup, create / edit / delete with confirmation, help overlay
- **Scriptable CLI**: `new`, `list`, `search`, `show`, `edit`, `append`, `daily`, `rm`, `mv`, `tags`, `notebooks`, `path`, with `--json`
- **Daily journal**: `jotr daily -m "deployed v2"` adds a timestamped entry to today's note
- **Tags** from a tiny front matter (`tags: [a, b]`) **and** `#hashtags` anywhere in the text (code blocks ignored)
- **Fuzzy search** over titles, tags and text; title hits rank first; the CLI shows the matching line
- **Editor hand-off**: `$VISUAL` / `$EDITOR` (falls back to `notepad` on Windows, `vi` elsewhere); the TUI suspends and reloads afterwards
- Markdown highlighting for headings, lists, checkboxes, quotes, code, bold, links and tags
- Colors respect `NO_COLOR` and `--color auto|always|never`; single binary for Windows, Linux and macOS

## Quick start

```bash
cargo install --git https://github.com/IvanowGG/jotr
jotr new "First note" -t ideas -m "Hello #jotr"
jotr                      # open the TUI
```

## Installation

**Release binary**: download the archive for your platform from the
[releases page](https://github.com/IvanowGG/jotr/releases) (`x86_64-unknown-linux-gnu`,
`x86_64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`),
extract it and put `jotr` on your `PATH`:

```bash
curl -LO https://github.com/IvanowGG/jotr/releases/download/v1.1.0/jotr-v1.1.0-x86_64-unknown-linux-musl.tar.gz
tar xzf jotr-v1.1.0-x86_64-unknown-linux-musl.tar.gz
sudo mv jotr-v1.1.0-x86_64-unknown-linux-musl/jotr /usr/local/bin/
```

On Windows, unzip `jotr-v1.1.0-x86_64-pc-windows-msvc.zip` and add the folder to `PATH`.

**With cargo** (Rust 1.89+):

```bash
cargo install --git https://github.com/IvanowGG/jotr
```

**From source**:

```bash
git clone https://github.com/IvanowGG/jotr.git && cd jotr
cargo build --release   # binary in target/release/jotr
```

## Usage

### TUI

Run `jotr` (or `jotr tui`).

| Key | Action |
|-----|--------|
| `j` `k` / `↑` `↓` | Move in the focused panel (scrolls the preview) |
| `Tab` / `h` `l` | Switch panel: notebooks → notes → preview |
| `/` | Live fuzzy search (`Enter` keeps it, `Esc` clears) |
| `t` / `T` | Pick a tag to filter by / clear the tag |
| `Esc` | Clear search and tag filter |
| `n` | New note in the selected notebook (opens the editor) |
| `Enter` / `e` | Edit the selected note in `$EDITOR` |
| `d` | Delete (asks `y` to confirm) |
| `r` | Reload from disk |
| `?` | Help |
| `q` / `Ctrl-C` | Quit |

| Fuzzy search | Tag filter |
|--------------|------------|
| <img src="docs/screenshots/search.png" width="420"> | <img src="docs/screenshots/tags.png" width="420"> |

### CLI

```bash
jotr new "Sprint planning" -n work -t meeting,backend -m "Agenda: ..."
echo "- buy milk" | jotr new Groceries -n home -m -      # body from stdin
jotr new "Draft" --edit                                  # create and open in $EDITOR
jotr list                                                # newest first
jotr list -n work -t meeting --limit 5
jotr search release chk                                  # fuzzy: finds "Release checklist"
jotr show sprint-planning                                # id, slug or unique part of the title
jotr show work/sprint-planning --raw                     # the file as-is
jotr edit sprint
jotr mv groceries archive
jotr rm groceries            # asks first; --yes to skip
jotr tags                    # tag counts
jotr notebooks --json
jotr append groceries -m "- [ ] coffee"                # add a line to a note
jotr daily -m "standup: finished the importer"         # journal/2026-12-01.md gets "- 09:30 standup: ..."
jotr daily                                              # open today's note in $EDITOR
```

<img src="docs/screenshots/cli.png" alt="jotr list, search and show" width="640">

### Note format

```markdown
---
title: Sprint planning
tags: [meeting, backend]
created: 2026-12-01 09:46
---

# Sprint planning

- Review #backend tickets
- [ ] Decide on the release date
```

The front matter is optional: without `title:` the first heading (or line) is the title, and
`#hashtags` in the text are tags too. Notes directly in the notes folder belong to the `inbox` notebook.

## Configuration

| Setting | How | Default |
|---------|-----|---------|
| Notes folder | `--dir <DIR>` or `JOTR_DIR` | `<data dir>/jotr` (`~/.local/share/jotr`, `~/Library/Application Support/jotr`, `%APPDATA%\jotr`) |
| Editor | `VISUAL` or `EDITOR` (may include args, e.g. `code --wait`) | `notepad` on Windows, `vi` elsewhere |
| Colors | `--color auto\|always\|never`, `NO_COLOR` | `auto` |

`jotr path` prints the folder in use.

## Architecture

```
src/
├── main.rs        # entry point
├── cli.rs         # clap commands, table/markdown printing, key scripts for snapshots
├── note.rs        # front matter parsing, #hashtags, slugs, rendering new notes
├── store.rs       # notes folder: load, create, find, move, delete, notebooks, tag counts
├── search.rs      # fuzzy ranking (skim algorithm) + notebook/tag filters
├── markdown.rs    # tiny line-based markdown highlighter shared by TUI and CLI
├── editor.rs      # $VISUAL/$EDITOR hand-off
├── util.rs        # relative times, path shortening
└── tui/
    ├── app.rs     # TUI state machine (pure, unit-tested key handling)
    ├── ui.rs      # ratatui drawing
    └── mod.rs     # event loop, TestBackend rendering, text/ANSI snapshots
tests/cli.rs       # end-to-end tests (assert_cmd + tempfile)
```

The TUI state (`App`) never touches the terminal, so key handling is tested directly and frames are tested by
rendering into ratatui's `TestBackend`. The README screenshots come from the same path
(`jotr snapshot --keys "/rel chk"` renders one frame as ANSI text).

## Development

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs these on Linux, Windows and macOS plus an MSRV check. Tags `v*` build release binaries for five targets.

## Roadmap

- [ ] Rename notes from the TUI
- [ ] Backlinks between notes (`[[note]]`)
- [ ] Optional git auto-commit of the notes folder

## License

[MIT](LICENSE) © Ivailo Ivanov
