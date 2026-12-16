//! Completion of the line being typed in the interactive interface: the
//! command menu for the first word, then, for a CLI command, what each of its
//! arguments expects (from its clap definition) and the values it can take.
//!
//! Independent of the terminal so it can be unit tested.

use std::path::PathBuf;

use clap::ValueHint;
use transf_orm_core::api;

/// An entry of the command menu.
pub(super) struct MenuItem {
    pub name: String,
    pub about: String,
    /// CLI commands need arguments, so choosing one completes the line
    /// instead of running it.
    pub takes_args: bool,
}

/// An entry of the menu shown below the input box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Suggestion {
    /// Text shown in the menu.
    pub label: String,
    /// Replaces the word being typed when the suggestion is chosen.
    pub insert: String,
    /// Description shown next to the label.
    pub about: String,
    /// Choosing it with Enter runs the line at once (session commands).
    pub run: bool,
}

/// What the completer proposes for the line up to the cursor.
#[derive(Debug, Default)]
pub(super) struct Completion {
    /// Byte offset where the word being typed starts: a chosen suggestion
    /// replaces the line from there to the cursor.
    pub start: usize,
    pub suggestions: Vec<Suggestion>,
    /// Arguments the command still accepts, shown greyed after the line
    /// while no word is being typed, e.g. `[PATH] [--from <ORM>]`.
    pub usage: String,
    /// The argument being typed and its help, for the status line.
    pub expected: Option<(String, String)>,
    /// Enter chooses the selected suggestion instead of running the line:
    /// the user started typing the word, or an option is waiting for its
    /// value. Otherwise only Tab chooses it.
    pub enter_completes: bool,
    /// The first word is being typed: choosing a CLI command completes it
    /// even when it is already typed in full.
    pub command_word: bool,
}

/// Where the values of an argument come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Values {
    /// Nothing to propose.
    Any,
    /// Schema files and directories.
    Paths,
    /// Names of the ORMs the tool knows.
    Orms,
}

/// An argument of a CLI command, from its clap definition.
#[derive(Debug)]
struct ArgSpec {
    /// `--name` of an option, `None` for a positional argument.
    long: Option<String>,
    /// Name of the value (`PATH`, `ORM`), `None` for a flag.
    value: Option<String>,
    required: bool,
    help: String,
    values: Values,
}

impl ArgSpec {
    fn from_clap(arg: &clap::Arg) -> Self {
        let takes_value = arg.get_action().takes_values();
        let value = takes_value.then(|| {
            arg.get_value_names()
                .and_then(|names| names.first())
                .map_or_else(|| arg.get_id().as_str().to_uppercase(), ToString::to_string)
        });
        let values = match (arg.get_value_hint(), value.as_deref()) {
            (ValueHint::FilePath | ValueHint::AnyPath | ValueHint::DirPath, _) => Values::Paths,
            (_, Some("ORM")) => Values::Orms,
            _ => Values::Any,
        };
        Self {
            long: arg.get_long().map(|long| format!("--{long}")),
            value,
            required: arg.is_required_set(),
            help: arg.get_help().map(ToString::to_string).unwrap_or_default(),
            values,
        }
    }

    /// `PATH`, `<PATH>` when required; `--from <ORM>` for an option.
    fn usage(&self) -> String {
        match (&self.long, &self.value) {
            (Some(long), Some(value)) => format!("{long} <{value}>"),
            (Some(long), None) => long.clone(),
            (None, value) => {
                let value = value.clone().unwrap_or_default();
                if self.required {
                    format!("<{value}>")
                } else {
                    value
                }
            }
        }
    }

    /// The usage, in brackets when the argument is optional.
    fn bracketed(&self) -> String {
        if self.required {
            self.usage()
        } else {
            format!("[{}]", self.usage())
        }
    }
}

/// A CLI command and its arguments.
#[derive(Debug)]
struct CommandSpec {
    name: String,
    args: Vec<ArgSpec>,
}

/// Proposes completions for the line being typed.
pub(super) struct Completer {
    items: Vec<MenuItem>,
    commands: Vec<CommandSpec>,
    /// Schema files detected at startup (path relative to `dir`, ORM name).
    schemas: Vec<(String, String)>,
    /// Directory relative paths are completed from.
    dir: PathBuf,
}

impl Completer {
    /// # Arguments
    ///
    /// * `session` - The `/name` commands, first in the menu
    /// * `cli` - The clap definition whose subcommands are the CLI commands
    /// * `schemas` - Schema files detected at startup: path relative to
    ///   `dir`, and display name of their ORM
    /// * `dir` - Directory relative paths are completed from
    pub(super) fn new(
        session: Vec<MenuItem>,
        cli: &clap::Command,
        schemas: Vec<(String, String)>,
        dir: PathBuf,
    ) -> Self {
        let mut items = session;
        let mut commands = Vec::new();
        for command in cli.get_subcommands() {
            items.push(MenuItem {
                name: command.get_name().to_owned(),
                about: command
                    .get_about()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                takes_args: true,
            });
            commands.push(CommandSpec {
                name: command.get_name().to_owned(),
                args: command
                    .get_arguments()
                    .filter(|arg| !matches!(arg.get_id().as_str(), "help" | "version"))
                    .map(ArgSpec::from_clap)
                    .collect(),
            });
        }
        Self {
            items,
            commands,
            schemas,
            dir,
        }
    }

    /// Completes `line`, the text before the cursor.
    pub(super) fn complete(&self, line: &str) -> Completion {
        let start = line.rfind(char::is_whitespace).map_or(0, |i| i + 1);
        let word = &line[start..];
        if start == 0 {
            return self.complete_command(word);
        }

        let mut words = line[..start].split_whitespace();
        let Some(command) = words
            .next()
            .and_then(|name| self.commands.iter().find(|c| c.name == name))
        else {
            return Completion {
                start,
                ..Completion::default()
            };
        };

        // What the words before the one being typed already gave.
        let mut used = Vec::new();
        let mut positionals = 0;
        let mut pending: Option<&ArgSpec> = None;
        for word in words {
            if pending.take().is_some() {
                continue;
            }
            match command
                .args
                .iter()
                .find(|arg| arg.long.as_deref() == Some(word))
            {
                Some(arg) => {
                    used.push(word);
                    if arg.value.is_some() {
                        pending = Some(arg);
                    }
                }
                None if !word.starts_with('-') => positionals += 1,
                None => {}
            }
        }
        let positional = command
            .args
            .iter()
            .filter(|arg| arg.long.is_none())
            .nth(positionals);
        let unused = || {
            command.args.iter().filter(|arg| match &arg.long {
                Some(long) => !used.contains(&long.as_str()),
                None => false,
            })
        };

        let mut completion = Completion {
            start,
            ..Completion::default()
        };
        if let Some(option) = pending {
            completion.suggestions = self.values(option.values, word);
            completion.expected = Some((option.usage(), option.help.clone()));
            completion.enter_completes = true;
            if word.is_empty() {
                completion.usage = format!("<{}>", option.value.clone().unwrap_or_default());
            }
        } else if word.starts_with('-') {
            completion.suggestions = unused()
                .filter_map(|arg| {
                    let long = arg.long.as_ref()?;
                    long.starts_with(word).then(|| Suggestion {
                        label: arg.usage(),
                        insert: format!("{long} "),
                        about: arg.help.clone(),
                        run: false,
                    })
                })
                .collect();
            completion.enter_completes = true;
        } else {
            if let Some(arg) = positional {
                completion.suggestions = self.values(arg.values, word);
                completion.expected = Some((arg.usage(), arg.help.clone()));
            } else if word.is_empty() {
                completion.expected = unused().next().map(|arg| (arg.usage(), arg.help.clone()));
            }
            completion.enter_completes = !word.is_empty();
            if word.is_empty() {
                completion.usage = positional
                    .into_iter()
                    .chain(unused())
                    .map(ArgSpec::bracketed)
                    .collect::<Vec<_>>()
                    .join(" ");
            }
        }
        completion
    }

    /// The command menu: session commands while typing `/name`, CLI
    /// commands otherwise.
    fn complete_command(&self, word: &str) -> Completion {
        let session = word.starts_with('/');
        let suggestions = if word.is_empty() {
            Vec::new()
        } else {
            self.items
                .iter()
                .filter(|item| item.takes_args != session && item.name.starts_with(word))
                .map(|item| Suggestion {
                    label: item.name.clone(),
                    insert: if item.takes_args {
                        format!("{} ", item.name)
                    } else {
                        item.name.clone()
                    },
                    about: item.about.clone(),
                    run: !item.takes_args,
                })
                .collect()
        };
        Completion {
            suggestions,
            enter_completes: true,
            command_word: true,
            ..Completion::default()
        }
    }

    fn values(&self, values: Values, word: &str) -> Vec<Suggestion> {
        match values {
            Values::Any => Vec::new(),
            Values::Orms => api::orm_names()
                .into_iter()
                .filter(|name| name.starts_with(&word.to_lowercase()))
                .map(|name| Suggestion {
                    label: name.to_owned(),
                    insert: format!("{name} "),
                    about: api::find(name)
                        .map(|orm| orm.display_name.to_owned())
                        .unwrap_or_default(),
                    run: false,
                })
                .collect(),
            Values::Paths => self.paths(word),
        }
    }

    /// Schema files detected at startup, then, once a path is being typed,
    /// the directories and schema files it can continue with.
    fn paths(&self, word: &str) -> Vec<Suggestion> {
        let mut found: Vec<Suggestion> = self
            .schemas
            .iter()
            .filter(|(path, _)| path.starts_with(word))
            .map(|(path, orm)| Suggestion {
                label: path.clone(),
                insert: format!("{} ", shell_words::quote(path)),
                about: format!("{orm} schema, detected"),
                run: false,
            })
            .collect();
        if word.is_empty() {
            return found;
        }

        let (dir, prefix) = match word.rfind('/') {
            Some(i) => (&word[..=i], &word[i + 1..]),
            None => ("", word),
        };
        let Ok(entries) = std::fs::read_dir(self.dir.join(dir)) else {
            return found;
        };
        let mut listed = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with(prefix) || (name.starts_with('.') && !prefix.starts_with('.')) {
                continue;
            }
            let path = format!("{dir}{name}");
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let suggestion = if is_dir {
                Suggestion {
                    label: format!("{path}/"),
                    insert: format!("{path}/"),
                    about: "directory".to_owned(),
                    run: false,
                }
            } else if let Some(orm) = api::detect(&name) {
                Suggestion {
                    label: path.clone(),
                    insert: format!("{} ", shell_words::quote(&path)),
                    about: format!("{} schema", orm.display_name),
                    run: false,
                }
            } else {
                continue;
            };
            if !found.iter().any(|known| known.label == suggestion.label) {
                listed.push(suggestion);
            }
        }
        listed.sort_by(|a, b| a.label.cmp(&b.label));
        found.extend(listed);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use clap::{Arg, ArgAction};

    /// A `convert [PATH] [--from <ORM>]` command, as in the real CLI.
    fn cli() -> clap::Command {
        clap::Command::new("test").subcommand(
            clap::Command::new("convert")
                .about("Convert a schema")
                .arg(
                    Arg::new("path")
                        .value_name("PATH")
                        .value_hint(ValueHint::FilePath)
                        .help("Path to the schema file"),
                )
                .arg(
                    Arg::new("from")
                        .long("from")
                        .value_name("ORM")
                        .help("Force the source ORM"),
                )
                .arg(
                    Arg::new("dry")
                        .long("dry")
                        .action(ArgAction::SetTrue)
                        .help("Do nothing"),
                ),
        )
    }

    /// A directory holding `a.prisma`, `notes.txt`, `.hidden.prisma` and
    /// `prisma/schema.prisma`; removed by the caller.
    fn project(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("transf-orm-complete-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("prisma")).unwrap();
        for file in [
            "a.prisma",
            "notes.txt",
            ".hidden.prisma",
            "prisma/schema.prisma",
        ] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        dir
    }

    fn completer(dir: PathBuf) -> Completer {
        let session = vec![MenuItem {
            name: "/help".to_owned(),
            about: "Help".to_owned(),
            takes_args: false,
        }];
        let schemas = vec![("prisma/schema.prisma".to_owned(), "Prisma".to_owned())];
        Completer::new(session, &cli(), schemas, dir)
    }

    fn labels(completion: &Completion) -> Vec<&str> {
        completion
            .suggestions
            .iter()
            .map(|s| s.label.as_str())
            .collect()
    }

    #[test]
    fn first_word_completes_commands() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("co");
        assert_eq!(labels(&completion), ["convert"]);
        assert_eq!(completion.suggestions[0].insert, "convert ");
        assert!(completion.command_word);
        assert_eq!(labels(&completer.complete("/")), ["/help"]);
        assert!(completer.complete("").suggestions.is_empty());
    }

    #[test]
    fn after_the_command_shows_what_it_expects() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("convert ");
        assert_eq!(completion.usage, "[PATH] [--from <ORM>] [--dry]");
        assert_eq!(
            completion.expected,
            Some(("PATH".to_owned(), "Path to the schema file".to_owned()))
        );
        // The detected schema is proposed, but Enter still runs the line.
        assert_eq!(labels(&completion), ["prisma/schema.prisma"]);
        assert!(!completion.enter_completes);
    }

    #[test]
    fn used_arguments_leave_the_usage() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("convert a.prisma --from prisma ");
        assert_eq!(completion.usage, "[--dry]");
        assert!(completion.suggestions.is_empty());
    }

    #[test]
    fn option_values_are_proposed() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("convert --from ");
        assert_eq!(completion.usage, "<ORM>");
        assert_eq!(labels(&completion), ["prisma"]);
        assert_eq!(completion.suggestions[0].about, "Prisma");
        assert!(completion.enter_completes);
        assert_eq!(
            completion.expected.map(|(usage, _)| usage),
            Some("--from <ORM>".to_owned())
        );
        assert_eq!(labels(&completer.complete("convert --from PR")), ["prisma"]);
        assert!(completer
            .complete("convert --from x")
            .suggestions
            .is_empty());
    }

    #[test]
    fn dash_proposes_unused_options() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("convert --from prisma -");
        assert_eq!(labels(&completion), ["--dry"]);
        assert_eq!(completion.suggestions[0].insert, "--dry ");
        let completion = completer.complete("convert --f");
        assert_eq!(labels(&completion), ["--from <ORM>"]);
        assert_eq!(completion.suggestions[0].insert, "--from ");
        assert_eq!(completion.start, "convert ".len());
    }

    #[test]
    fn paths_complete_from_the_directory() {
        let dir = project("paths");
        let completer = completer(dir.clone());
        let completion = completer.complete("convert ");
        assert_eq!(labels(&completion), ["prisma/schema.prisma"]);

        let completion = completer.complete("convert pr");
        assert_eq!(labels(&completion), ["prisma/schema.prisma", "prisma/"]);
        assert!(completion.enter_completes);
        assert_eq!(completion.suggestions[1].insert, "prisma/");

        // Only directories and schema files; hidden ones once `.` is typed.
        assert_eq!(labels(&completer.complete("convert a")), ["a.prisma"]);
        assert!(completer.complete("convert n").suggestions.is_empty());
        assert_eq!(labels(&completer.complete("convert .")), [".hidden.prisma"]);
        assert_eq!(
            labels(&completer.complete("convert prisma/")),
            ["prisma/schema.prisma"]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_commands_and_extra_words_propose_nothing() {
        let completer = completer(PathBuf::new());
        let completion = completer.complete("nope ");
        assert!(completion.suggestions.is_empty());
        assert!(completion.usage.is_empty());
        let completion = completer.complete("convert a.prisma x");
        assert!(completion.suggestions.is_empty());
        assert!(completion.expected.is_none());
    }

    #[test]
    fn paths_with_spaces_are_quoted() {
        let completer = Completer::new(
            Vec::new(),
            &cli(),
            vec![("my schema.prisma".to_owned(), "Prisma".to_owned())],
            PathBuf::new(),
        );
        let completion = completer.complete("convert my");
        assert_eq!(completion.suggestions[0].insert, "'my schema.prisma' ");
    }
}
