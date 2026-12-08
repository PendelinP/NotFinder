//! Parsing terminal-bar commands and resolving `cd` paths (spec 16
//! "Running commands"). Pure.

use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

/// The scrollback keeps at most this many lines.
pub const MAX_LINES: usize = 400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Empty the scrollback.
    Clear,
    /// Navigate the pane (`None`: `cd` alone, stay).
    Cd(Option<String>),
    /// Anything else, run by the shell.
    Shell(String),
}

/// What a (trimmed) input line asks for; `None` for an empty line.
pub fn parse(input: &str) -> Option<Command> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input == "clear" {
        return Some(Command::Clear);
    }
    if input == "cd" {
        return Some(Command::Cd(None));
    }
    if let Some(arg) = input
        .strip_prefix("cd ")
        .or_else(|| input.strip_prefix("cd\t"))
    {
        let arg = arg.trim();
        return Some(Command::Cd((!arg.is_empty()).then(|| arg.to_string())));
    }
    Some(Command::Shell(input.to_string()))
}

/// Where `cd arg` leads from `cwd`: `~` is home, relative paths are inside
/// `cwd`, and `.` / `..` are resolved textually (no disk access, symlinks
/// untouched).
pub fn resolve_cd(arg: &str, cwd: &Path, home: &Path) -> PathBuf {
    let arg = arg.trim();
    let joined = if arg.is_empty() {
        cwd.to_path_buf()
    } else if arg == "~" {
        home.to_path_buf()
    } else if let Some(rest) = arg.strip_prefix("~/") {
        home.join(rest)
    } else {
        cwd.join(arg)
    };
    normalize(&joined)
}

/// Resolve `.` and `..` components textually.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if out.parent().is_some() {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        out.push("/");
    }
    out
}

/// The scrollback: at most [`MAX_LINES`] lines, oldest dropped first.
#[derive(Clone, Debug, Default)]
pub struct Scrollback {
    lines: VecDeque<String>,
}

impl Scrollback {
    pub fn push(&mut self, line: impl Into<String>) {
        self.lines.push_back(line.into());
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }

    /// Every line of `text`, in order.
    pub fn push_text(&mut self, text: &str) {
        for line in text.lines() {
            self.push(line.trim_end_matches('\r'));
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(parse("   "), None);
        assert_eq!(parse(" clear "), Some(Command::Clear));
        assert_eq!(parse("cd"), Some(Command::Cd(None)));
        assert_eq!(parse("cd  ~/x "), Some(Command::Cd(Some("~/x".into()))));
        assert_eq!(parse("cdx"), Some(Command::Shell("cdx".into())));
        assert_eq!(parse("ls -la"), Some(Command::Shell("ls -la".into())));
    }

    #[test]
    fn cd_targets() {
        let cwd = Path::new("/Users/me/Code");
        let home = Path::new("/Users/me");
        assert_eq!(resolve_cd("", cwd, home), PathBuf::from("/Users/me/Code"));
        assert_eq!(resolve_cd("~", cwd, home), PathBuf::from("/Users/me"));
        assert_eq!(
            resolve_cd("~/Docs", cwd, home),
            PathBuf::from("/Users/me/Docs")
        );
        assert_eq!(resolve_cd("/tmp", cwd, home), PathBuf::from("/tmp"));
        assert_eq!(resolve_cd("..", cwd, home), PathBuf::from("/Users/me"));
        assert_eq!(
            resolve_cd("./a/../b", cwd, home),
            PathBuf::from("/Users/me/Code/b")
        );
        assert_eq!(resolve_cd("../../../../..", cwd, home), PathBuf::from("/"));
    }

    #[test]
    fn scrollback_keeps_the_newest_lines() {
        let mut s = Scrollback::default();
        for i in 0..(MAX_LINES + 5) {
            s.push(i.to_string());
        }
        assert_eq!(s.len(), MAX_LINES);
        assert_eq!(s.lines().next(), Some("5"));
        s.push_text("a\nb\r\n");
        assert_eq!(s.lines().last(), Some("b"));
        s.clear();
        assert!(s.is_empty());
    }
}
