//! Built-in palette commands (spec 30 §13): matched by aliases, shown
//! above file results. A command matches when an alias starts with the
//! lowercased query, or the query's bigram similarity to an alias is at
//! least 0.6 (typos such as "setings").

use nf_i18n::tr;

use super::rows::{Command, Row};

struct CommandSpec {
    command: Command,
    /// Comma-separated; in another language its own aliases are added.
    aliases: &'static str,
    subtitle: &'static str,
}

const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        command: Command::Settings,
        aliases: "settings, preferences, config",
        subtitle: "Open NotFinder settings",
    },
    CommandSpec {
        command: Command::DiskUsage,
        aliases: "disk usage, storage, space, large files, treemap",
        subtitle: "See what takes up the space in your home folder",
    },
    CommandSpec {
        command: Command::Duplicates,
        aliases: "find duplicates, duplicates, dupes, identical files, same files",
        subtitle: "Find files with the same contents in your home folder",
    },
    CommandSpec {
        command: Command::Trash,
        aliases: "trash, empty trash, deleted files, recycle bin",
        subtitle: "See, take out or delete what is in the Trash",
    },
    CommandSpec {
        command: Command::FindFiles,
        aliases: "find files, search files, file search, search folder, find in folder",
        subtitle: "Search a folder by name, contained text, date and size",
    },
];

fn matches(aliases: &'static str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    !query.is_empty()
        && [aliases, tr(aliases)]
            .into_iter()
            .flat_map(|list| list.split(", "))
            .any(|alias| {
                alias.starts_with(&query) || nf_search::text_score::dice(&query, alias) >= 0.6
            })
}

/// Command rows matching `query`.
pub fn matching(query: &str) -> Vec<Row> {
    COMMANDS
        .iter()
        .filter(|spec| matches(spec.aliases, query))
        .map(|spec| Row::command(spec.command, tr(spec.subtitle).to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_aliases_and_typos() {
        for query in ["set", "Settings", "pref", "config", "setings"] {
            assert_eq!(matching(query).len(), 1, "{query}");
        }
        for query in ["", "x", "documents", "sett x"] {
            assert!(matching(query).is_empty(), "{query}");
        }
    }

    #[test]
    fn trash_aliases() {
        for query in ["tra", "Trash", "empty", "deleted", "recycle"] {
            let rows = matching(query);
            assert_eq!(rows.len(), 1, "{query}");
            assert_eq!(rows[0].title, "Trash");
        }
    }

    #[test]
    fn duplicates_aliases() {
        for query in [
            "dup",
            "Duplicates",
            "find dup",
            "dupes",
            "identical",
            "duplicats",
        ] {
            let rows = matching(query);
            assert!(
                rows.iter()
                    .any(|r| r.kind == super::super::rows::RowKind::Command(Command::Duplicates)),
                "{query}"
            );
        }
    }

    #[test]
    fn the_commands_can_be_translated() {
        let texts = COMMANDS
            .iter()
            .flat_map(|spec| [spec.aliases, spec.subtitle]);
        crate::language::tests::assert_listed(texts);
    }

    #[test]
    fn german_finds_commands_by_german_and_english_words() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            for query in ["einst", "Einstellungen", "settings"] {
                let rows = matching(query);
                assert_eq!(rows.len(), 1, "{query}");
                assert_eq!(rows[0].title, "Einstellungen");
            }
            assert_eq!(matching("papierkorb")[0].title, "Papierkorb");
        });
        assert!(matching("einstellungen").is_empty());
    }
}
