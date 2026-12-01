# Contributing to jotr

Thanks for helping improve jotr!

## Setup

Install Rust 1.89 or newer via [rustup](https://rustup.rs), then:

```bash
git clone https://github.com/IvanowGG/jotr.git
cd jotr
cargo test
```

Use a scratch notes folder while developing: `JOTR_DIR=/tmp/notes cargo run`.

## Before opening a pull request

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

- Unit tests live next to the code; end-to-end tests in `tests/cli.rs` run the real binary against a
  temporary notes folder.
- TUI changes: add a test in `src/tui/app.rs` (key handling) or `src/tui/mod.rs` (rendered frame).
  `cargo run -- snapshot --plain --keys "/query<Enter>"` prints a frame for a quick look.
- Notes must stay plain markdown that other editors can open; never add hidden state files.
- Add an entry under `## [Unreleased]` in `CHANGELOG.md` and use [Conventional Commits](https://www.conventionalcommits.org/).

## Reporting bugs

Please include `jotr --version`, your OS and terminal, the command or keys you used, and what you expected.
