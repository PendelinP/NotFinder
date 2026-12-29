//! Quoting paths for `sftp` batch commands.
//!
//! sftp splits a batch line into arguments itself. Inside double quotes it
//! turns `\"` into `"`, keeps every other backslash pair as it is, and
//! escapes the glob characters `*`, `?` and `[`. The result is a glob
//! pattern: commands that glob (`ls`, `get`, `put`, `rm`) match it, and
//! the others remove one level of escaping. Either way a literal backslash
//! must be written as `\\`, a quote as `\"`, and glob characters need no
//! help. A line break can't be written at all.

use std::io;

use nf_i18n::tf;

/// `path` as one double-quoted argument of an sftp batch command.
pub fn sftp_arg(path: &str) -> io::Result<String> {
    if path.contains(['\n', '\r', '\0']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            tf!(
                "“{}” contains a line break, which sftp can't handle",
                path.escape_debug()
            ),
        ));
    }
    let mut out = String::with_capacity(path.len() + 2);
    out.push('"');
    for c in path.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// One batch line: `command` followed by its quoted arguments. Lines start
/// with `@` so sftp doesn't echo them into the output.
pub fn batch_line(command: &str, args: &[&str]) -> io::Result<String> {
    let mut line = format!("@{command}");
    for arg in args {
        line.push(' ');
        line.push_str(&sftp_arg(arg)?);
    }
    line.push('\n');
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// sftp's `makeargv` for one double-quoted argument, followed by
    /// `undo_glob_escape` (what a non-globbing command such as `mkdir` or
    /// `rename` sees). A model of OpenSSH's parser for the cases we emit.
    fn sftp_parses(quoted: &str) -> String {
        let inner: Vec<char> = quoted[1..quoted.len() - 1].chars().collect();
        let mut arg = String::new();
        let mut i = 0;
        while i < inner.len() {
            match inner[i] {
                '\\' if inner.get(i + 1) == Some(&'"') => {
                    arg.push('"');
                    i += 2;
                }
                '\\' => {
                    arg.push('\\');
                    if let Some(&next) = inner.get(i + 1) {
                        arg.push(next);
                    }
                    i += 2;
                }
                c @ ('*' | '?' | '[') => {
                    arg.push('\\');
                    arg.push(c);
                    i += 1;
                }
                c => {
                    arg.push(c);
                    i += 1;
                }
            }
        }
        undo_glob_escape(&arg)
    }

    fn undo_glob_escape(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some(n @ ('?' | '[' | '*' | '\\')) => out.push(n),
                Some(n) => {
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            }
        }
        out
    }

    #[test]
    fn round_trips_through_sftp_parsing() {
        for name in [
            "/plain/path",
            "/with space/and  two",
            "/quote\"inside",
            "/back\\slash",
            "/ends with backslash\\",
            "/backslash before quote\\\"x",
            "/glob*?[chars]",
            "/-leading dash",
            "/it's",
            "/#hash",
            "/ünïcødé ✓",
        ] {
            let quoted = sftp_arg(name).unwrap();
            assert_eq!(sftp_parses(&quoted), name, "quoted as {quoted}");
        }
    }

    #[test]
    fn line_breaks_are_refused() {
        assert!(sftp_arg("/a\nb").is_err());
        assert!(batch_line("rm", &["/a\rb"]).is_err());
    }

    #[test]
    fn batch_lines() {
        assert_eq!(batch_line("pwd", &[]).unwrap(), "@pwd\n");
        assert_eq!(
            batch_line("rename", &["/a b", "/c"]).unwrap(),
            "@rename \"/a b\" \"/c\"\n"
        );
    }
}
