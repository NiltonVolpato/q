mod app;
mod args;
mod editing;
mod keymap;
mod mouse;
mod query;
mod query_ui;
mod search;
mod status_bar;
mod symlinks;
mod syntax;
mod terminal;
mod update;

use std::io::Write as _;
use std::process::ExitCode;

use app::{App, EditorOutcome};
use args::{ParsedCommand, parse_args};

fn run() -> anyhow::Result<ExitCode> {
    let cli_args = match parse_args(std::env::args())? {
        ParsedCommand::Run(cli_args) => cli_args,
        ParsedCommand::Version => {
            update::print_version_and_check();
            return Ok(ExitCode::SUCCESS);
        }
        ParsedCommand::InstallSymlinks => {
            symlinks::install_symlinks()?;
            return Ok(ExitCode::SUCCESS);
        }
        ParsedCommand::Exit => return Ok(ExitCode::SUCCESS),
    };

    let update_handle = update::spawn_background_check();

    let exit_code = match App::new(cli_args).run()? {
        EditorOutcome::AcceptStdout(buffer) => {
            let mut stdout = std::io::stdout().lock();
            for chunk in buffer.chunks() {
                stdout.write_all(chunk.as_bytes())?;
            }
            stdout.flush()?;
            ExitCode::SUCCESS
        }
        EditorOutcome::Exit(code) => code,
    };

    if let Some(notice) = update_handle.and_then(|handle| handle.try_take_notice()) {
        eprintln!("{notice}");
    }

    Ok(exit_code)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}
