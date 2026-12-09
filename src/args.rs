use std::path::{Path, PathBuf};

use clap::error::ErrorKind;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::keymap::EditorMode;
use crate::update::FULL_VERSION;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputDestination {
    File(PathBuf),
    Stdout,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliArgs {
    pub mode: EditorMode,
    pub destination: OutputDestination,
    pub language: Option<String>,
    pub query: Option<String>,
    pub format: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedCommand {
    Run(CliArgs),
    Version,
    InstallSymlinks,
    Exit,
}

#[derive(Parser, Debug)]
#[command(
    name = "q",
    version = FULL_VERSION,
    about = "Inline terminal editor",
    arg_required_else_help = true
)]
struct Cli {
    /// Create qe, qp, qv, and qq symlinks next to the q binary
    #[arg(long)]
    install_symlinks: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Edit a file in place
    Edit(EditArgs),
    /// Prompt mode (⏎ accepts, ⇧⏎ newline, ⎋ aborts)
    Prompt(PromptArgs),
    /// View a file or stdin in read-only pager mode
    View(ViewArgs),
    /// Interactively query JSON/YAML/TOML/CBOR/XML with jaq
    Query(QueryArgs),
    /// Print version information and check for updates
    Version,
}

#[derive(Parser, Debug)]
#[command(version = FULL_VERSION, about = "Edit a file in place")]
struct EditArgs {
    /// Path to file to edit or create
    file: PathBuf,
}

#[derive(Parser, Debug)]
#[command(version = FULL_VERSION, about = "Prompt mode (⏎ accepts, ⇧⏎ newline, ⎋ aborts)")]
struct PromptArgs {
    /// Path to file to write, or omit / '-' for stdout
    file: Option<String>,
}

#[derive(Parser, Debug)]
#[command(version = FULL_VERSION, about = "View a file or stdin in read-only pager mode")]
struct ViewArgs {
    /// Path to file to view, or omit / '-' for stdin
    file: Option<String>,

    /// Language name or extension for syntax highlighting (e.g. rust, py, json)
    #[arg(short, long, value_name = "LANG")]
    language: Option<String>,
}

#[derive(Parser, Debug)]
#[command(version = FULL_VERSION, about = "Interactively query JSON/YAML/TOML/CBOR/XML with jaq")]
struct QueryArgs {
    /// Optional jaq filter expression or file path (like `jq`: `qq FILE` or `qq QUERY FILE`)
    #[arg(value_name = "QUERY_OR_FILE")]
    first: Option<String>,

    /// Path to file to query when a filter expression is given (omit or '-' for stdin)
    #[arg(value_name = "FILE")]
    second: Option<String>,

    /// Input format (json, yaml, toml, cbor, xml, csv, tsv)
    #[arg(short, long, value_name = "FORMAT")]
    format: Option<String>,
}

impl EditArgs {
    fn into_cli_args(self) -> anyhow::Result<CliArgs> {
        if self.file.as_os_str() == "-" {
            anyhow::bail!("'-' is only supported in prompt, view, or query mode.");
        }
        Ok(CliArgs {
            mode: EditorMode::Normal,
            destination: OutputDestination::File(self.file),
            language: None,
            query: None,
            format: None,
        })
    }
}

impl PromptArgs {
    fn into_cli_args(self) -> CliArgs {
        let destination = match self.file.as_deref() {
            None | Some("-") => OutputDestination::Stdout,
            Some(path) => OutputDestination::File(PathBuf::from(path)),
        };
        CliArgs {
            mode: EditorMode::Prompt,
            destination,
            language: None,
            query: None,
            format: None,
        }
    }
}

impl ViewArgs {
    fn into_cli_args(self) -> CliArgs {
        let destination = match self.file.as_deref() {
            None | Some("-") => OutputDestination::Stdout,
            Some(path) => OutputDestination::File(PathBuf::from(path)),
        };
        CliArgs {
            mode: EditorMode::View,
            destination,
            language: self.language,
            query: None,
            format: None,
        }
    }
}

impl QueryArgs {
    fn into_cli_args(self) -> CliArgs {
        let (query, file) = match (self.first, self.second) {
            (None, _) => (None, None),
            (Some(first), Some(second)) => (Some(first), Some(second)),
            (Some(only), None) => {
                if only == "-" || Path::new(&only).exists() {
                    (None, Some(only))
                } else {
                    (Some(only), None)
                }
            }
        };
        let destination = match file.as_deref() {
            None | Some("-") => OutputDestination::Stdout,
            Some(path) => OutputDestination::File(PathBuf::from(path)),
        };
        CliArgs {
            mode: EditorMode::Query,
            destination,
            language: None,
            query,
            format: self.format,
        }
    }
}

fn parse_alias<P: CommandFactory + FromArgMatches>(
    bin_name: &'static str,
    rest: impl Iterator<Item = String>,
) -> Result<P, clap::Error> {
    let args = std::iter::once(bin_name.to_string()).chain(rest);
    let matches = P::command()
        .name(bin_name)
        .bin_name(bin_name)
        .try_get_matches_from(args)?;
    P::from_arg_matches(&matches)
}

fn handle_clap_result<T>(result: Result<T, clap::Error>) -> anyhow::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp
                    | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                    | ErrorKind::DisplayVersion
            ) =>
        {
            let _ = err.print();
            Ok(None)
        }
        Err(err) => Err(err.into()),
    }
}

/// Parse CLI arguments, dispatching on `argv[0]` aliases (`qe`, `qp`, `qv`, `qq`) or `q` subcommands.
///
/// Returns `Ok(ParsedCommand::Exit)` when help/version was displayed and the process should exit cleanly.
///
/// # Errors
/// Returns an error if arguments are invalid or a required file is missing.
pub fn parse_args<I, T>(args: I) -> anyhow::Result<ParsedCommand>
where
    I: IntoIterator<Item = T>,
    T: Into<String>,
{
    let mut args_iter = args.into_iter().map(Into::into);
    let program = args_iter.next().unwrap_or_else(|| "q".to_string());
    let stem = Path::new(&program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("q");

    match stem {
        "qp" => {
            let Some(prompt_args) = handle_clap_result(parse_alias::<PromptArgs>("qp", args_iter))?
            else {
                return Ok(ParsedCommand::Exit);
            };
            Ok(ParsedCommand::Run(prompt_args.into_cli_args()))
        }
        "qe" => {
            let Some(edit_args) = handle_clap_result(parse_alias::<EditArgs>("qe", args_iter))?
            else {
                return Ok(ParsedCommand::Exit);
            };
            Ok(ParsedCommand::Run(edit_args.into_cli_args()?))
        }
        "qv" => {
            let Some(view_args) = handle_clap_result(parse_alias::<ViewArgs>("qv", args_iter))?
            else {
                return Ok(ParsedCommand::Exit);
            };
            Ok(ParsedCommand::Run(view_args.into_cli_args()))
        }
        "qq" => {
            let Some(query_args) = handle_clap_result(parse_alias::<QueryArgs>("qq", args_iter))?
            else {
                return Ok(ParsedCommand::Exit);
            };
            Ok(ParsedCommand::Run(query_args.into_cli_args()))
        }
        _ => {
            let full_args = std::iter::once(program).chain(args_iter);
            let Some(cli) = handle_clap_result(Cli::try_parse_from(full_args))? else {
                return Ok(ParsedCommand::Exit);
            };
            if cli.install_symlinks {
                if cli.command.is_some() {
                    anyhow::bail!("--install-symlinks cannot be combined with a subcommand.");
                }
                return Ok(ParsedCommand::InstallSymlinks);
            }
            match cli.command {
                Some(Command::Edit(edit_args)) => Ok(ParsedCommand::Run(edit_args.into_cli_args()?)),
                Some(Command::Prompt(prompt_args)) => {
                    Ok(ParsedCommand::Run(prompt_args.into_cli_args()))
                }
                Some(Command::View(view_args)) => Ok(ParsedCommand::Run(view_args.into_cli_args())),
                Some(Command::Query(query_args)) => {
                    Ok(ParsedCommand::Run(query_args.into_cli_args()))
                }
                Some(Command::Version) => Ok(ParsedCommand::Version),
                None => Ok(ParsedCommand::Exit),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use karet_filetype::file_type_for_path;
    use karet_treesitter::language_id_from_path;

    use super::*;

    fn parse_run<I, T>(args: I) -> CliArgs
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        match parse_args(args).unwrap() {
            ParsedCommand::Run(cli_args) => cli_args,
            other => panic!("expected ParsedCommand::Run, got {other:?}"),
        }
    }

    #[test]
    fn test_q_edit_subcommand() {
        let parsed = parse_run(["q", "edit", "src/main.rs"]);
        assert_eq!(parsed.mode, EditorMode::Normal);
        assert_eq!(
            parsed.destination,
            OutputDestination::File(PathBuf::from("src/main.rs"))
        );
    }

    #[test]
    fn test_qe_alias() {
        let parsed = parse_run(["/usr/local/bin/qe", "src/main.rs"]);
        assert_eq!(parsed.mode, EditorMode::Normal);
        assert_eq!(
            parsed.destination,
            OutputDestination::File(PathBuf::from("src/main.rs"))
        );
    }

    #[test]
    fn test_q_prompt_subcommand() {
        let parsed_stdout = parse_run(["q", "prompt"]);
        assert_eq!(parsed_stdout.mode, EditorMode::Prompt);
        assert_eq!(parsed_stdout.destination, OutputDestination::Stdout);

        let parsed_dash = parse_run(["q", "prompt", "-"]);
        assert_eq!(parsed_dash.mode, EditorMode::Prompt);
        assert_eq!(parsed_dash.destination, OutputDestination::Stdout);

        let parsed_file = parse_run(["q", "prompt", "commit.txt"]);
        assert_eq!(parsed_file.mode, EditorMode::Prompt);
        assert_eq!(
            parsed_file.destination,
            OutputDestination::File(PathBuf::from("commit.txt"))
        );
    }

    #[test]
    fn test_qp_alias() {
        let parsed_stdout = parse_run(["qp"]);
        assert_eq!(parsed_stdout.mode, EditorMode::Prompt);
        assert_eq!(parsed_stdout.destination, OutputDestination::Stdout);

        let parsed_dash = parse_run(["/usr/local/bin/qp", "-"]);
        assert_eq!(parsed_dash.mode, EditorMode::Prompt);
        assert_eq!(parsed_dash.destination, OutputDestination::Stdout);

        let parsed_file = parse_run(["qp", "commit.txt"]);
        assert_eq!(parsed_file.mode, EditorMode::Prompt);
        assert_eq!(
            parsed_file.destination,
            OutputDestination::File(PathBuf::from("commit.txt"))
        );
    }

    #[test]
    fn test_q_view_and_qv_alias() {
        let parsed = parse_run(["q", "view", "src/main.rs"]);
        assert_eq!(parsed.mode, EditorMode::View);
        assert_eq!(
            parsed.destination,
            OutputDestination::File(PathBuf::from("src/main.rs"))
        );
        assert_eq!(parsed.language, None);

        let parsed_stdin = parse_run(["qv", "-l", "rust"]);
        assert_eq!(parsed_stdin.mode, EditorMode::View);
        assert_eq!(parsed_stdin.destination, OutputDestination::Stdout);
        assert_eq!(parsed_stdin.language.as_deref(), Some("rust"));

        let parsed_dash = parse_run(["/usr/local/bin/qv", "-", "--language", "py"]);
        assert_eq!(parsed_dash.mode, EditorMode::View);
        assert_eq!(parsed_dash.destination, OutputDestination::Stdout);
        assert_eq!(parsed_dash.language.as_deref(), Some("py"));
    }

    #[test]
    fn test_q_query_and_qq_alias() {
        // Existing file as single positional arg -> file with default query
        let parsed = parse_run(["q", "query", "Cargo.toml"]);
        assert_eq!(parsed.mode, EditorMode::Query);
        assert_eq!(
            parsed.destination,
            OutputDestination::File(PathBuf::from("Cargo.toml"))
        );
        assert_eq!(parsed.query, None);
        assert_eq!(parsed.format, None);

        // Filter as single positional arg -> query on stdin
        let parsed_filter = parse_run(["qq", ".items[]", "-f", "yaml"]);
        assert_eq!(parsed_filter.mode, EditorMode::Query);
        assert_eq!(parsed_filter.destination, OutputDestination::Stdout);
        assert_eq!(parsed_filter.query.as_deref(), Some(".items[]"));
        assert_eq!(parsed_filter.format.as_deref(), Some("yaml"));

        // Two positional args -> query then file
        let parsed_both = parse_run(["qq", ".package.name", "Cargo.toml"]);
        assert_eq!(parsed_both.mode, EditorMode::Query);
        assert_eq!(
            parsed_both.destination,
            OutputDestination::File(PathBuf::from("Cargo.toml"))
        );
        assert_eq!(parsed_both.query.as_deref(), Some(".package.name"));
    }

    #[test]
    fn test_help_and_no_args() {
        assert_eq!(parse_args(["q"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(parse_args(["q", "--help"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(parse_args(["q", "help"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(
            parse_args(["q", "help", "edit"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(
            parse_args(["q", "edit", "--help"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(
            parse_args(["q", "prompt", "--help"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(
            parse_args(["q", "view", "--help"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["qe", "--help"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(parse_args(["qp", "--help"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(parse_args(["qv", "--help"]).unwrap(), ParsedCommand::Exit);
    }

    #[test]
    fn test_version_subcommand_and_flags() {
        assert_eq!(parse_args(["q", "version"]).unwrap(), ParsedCommand::Version);
        assert_eq!(
            parse_args(["q", "--version"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["q", "-V"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(
            parse_args(["qe", "--version"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["qe", "-V"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(
            parse_args(["qp", "--version"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["qp", "-V"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(
            parse_args(["qv", "--version"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["qv", "-V"]).unwrap(), ParsedCommand::Exit);
        assert_eq!(
            parse_args(["qq", "--version"]).unwrap(),
            ParsedCommand::Exit
        );
        assert_eq!(parse_args(["qq", "-V"]).unwrap(), ParsedCommand::Exit);

        // `qe version` must still edit a file literally named "version".
        let edit_version = parse_run(["qe", "version"]);
        assert_eq!(edit_version.mode, EditorMode::Normal);
        assert_eq!(
            edit_version.destination,
            OutputDestination::File(PathBuf::from("version"))
        );

        assert!(parse_args(["q", "version", "--unknown"]).is_err());
    }

    #[test]
    fn test_install_symlinks_flag() {
        assert_eq!(
            parse_args(["q", "--install-symlinks"]).unwrap(),
            ParsedCommand::InstallSymlinks
        );
        assert!(parse_args(["q", "--install-symlinks", "edit", "file.txt"]).is_err());
        assert!(parse_args(["qe", "--install-symlinks"]).is_err());
    }

    #[test]
    fn test_q_requires_subcommand() {
        assert!(parse_args(["q", "src/main.rs"]).is_err());
        assert!(parse_args(["q", "unknown"]).is_err());
    }

    #[test]
    fn test_edit_missing_or_invalid_file_fails() {
        assert!(parse_args(["q", "edit"]).is_err());
        assert!(parse_args(["q", "edit", "-"]).is_err());
        assert!(parse_args(["qe"]).is_err());
        assert!(parse_args(["qe", "-"]).is_err());
    }

    #[test]
    fn test_unknown_flag_and_extra_args_fail() {
        assert!(parse_args(["q", "edit", "--unknown", "file.txt"]).is_err());
        assert!(parse_args(["q", "edit", "file1.txt", "file2.txt"]).is_err());
        assert!(parse_args(["qe", "-p", "file.txt"]).is_err());
        assert!(parse_args(["qp", "--unknown"]).is_err());
    }

    #[test]
    fn test_language_detection_for_multiple_languages() {
        assert_eq!(file_type_for_path(Path::new("test.rs")).name(), "Rust");
        assert!(language_id_from_path(Path::new("test.rs")).is_some());

        assert_eq!(file_type_for_path(Path::new("script.py")).name(), "Python");
        assert!(language_id_from_path(Path::new("script.py")).is_some());

        assert_eq!(file_type_for_path(Path::new("app.js")).name(), "JavaScript");
        assert!(language_id_from_path(Path::new("app.js")).is_some());

        assert_eq!(file_type_for_path(Path::new("main.go")).name(), "Go");
        assert!(language_id_from_path(Path::new("main.go")).is_some());

        assert_eq!(
            file_type_for_path(Path::new("README.md")).name(),
            "Markdown"
        );
        assert!(language_id_from_path(Path::new("README.md")).is_some());
    }
}
