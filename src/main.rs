use clap::Parser;
use flowghetti::cli::{self, Cli};
use flowghetti::render::{Format, ThemeChoice};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let theme = match cli.theme {
        cli::Theme::Light => ThemeChoice::Light,
        cli::Theme::Dark => ThemeChoice::Dark,
    };
    let format = match cli.format {
        cli::Format::Dot => Format::Dot,
        cli::Format::Drawio => Format::Drawio,
    };
    if cli.legend && format == Format::Drawio {
        eprintln!("flowghetti: --legend is not supported with --format drawio; ignored");
    }
    match flowghetti::run(
        &cli.dir,
        format,
        cli.rankdir.as_str(),
        theme,
        cli.legend,
        cli.title.as_deref(),
    ) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("flowghetti: {err}");
            ExitCode::FAILURE
        }
    }
}
