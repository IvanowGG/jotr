//! Opening notes in the user's editor.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// The editor command: `$VISUAL`, then `$EDITOR`, then a platform default.
pub fn editor_command() -> String {
    std::env::var("VISUAL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("EDITOR")
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .unwrap_or_else(|| if cfg!(windows) { "notepad" } else { "vi" }.to_string())
}

/// Splits an editor command like `code --wait` into program and arguments.
pub fn split_command(cmd: &str) -> Option<(String, Vec<String>)> {
    let mut parts = cmd.split_whitespace().map(str::to_string);
    let program = parts.next()?;
    Some((program, parts.collect()))
}

/// Opens `path` in the editor and waits for it to exit.
pub fn open(path: &Path) -> Result<()> {
    let cmd = editor_command();
    let (program, args) = split_command(&cmd).context("empty editor command")?;
    let status = Command::new(&program)
        .args(&args)
        .arg(path)
        .status()
        .with_context(|| format!("cannot start editor '{cmd}' (set $EDITOR)"))?;
    if !status.success() {
        bail!("editor '{cmd}' exited with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_commands() {
        assert_eq!(
            split_command("code --wait"),
            Some(("code".into(), vec!["--wait".into()]))
        );
        assert_eq!(split_command("vim"), Some(("vim".into(), vec![])));
        assert_eq!(split_command("  "), None);
    }
}
