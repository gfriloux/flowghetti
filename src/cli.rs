//! Command-line interface definition.

use clap::{Parser, ValueEnum};
use std::path::PathBuf;

/// The colour theme to render with.
#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum Theme {
    /// Light canvas (default).
    #[default]
    Light,
    /// Dark canvas with light text.
    Dark,
}

/// The output format.
#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum Format {
    /// Graphviz DOT, to pipe into `dot` (default).
    #[default]
    Dot,
    /// A draw.io file: boxes placed, arrows routed, AWS icons.
    Drawio,
}

/// Graph orientation (Graphviz `rankdir`).
#[derive(Clone, Copy, Debug, Default, ValueEnum)]
#[value(rename_all = "UPPER")]
pub enum Rankdir {
    /// Left to right (default).
    #[default]
    Lr,
    /// Top to bottom.
    Tb,
    /// Right to left.
    Rl,
    /// Bottom to top.
    Bt,
}

impl Rankdir {
    /// The Graphviz spelling of this orientation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lr => "LR",
            Self::Tb => "TB",
            Self::Rl => "RL",
            Self::Bt => "BT",
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "flowghetti",
    version,
    about = "Export glowwiththeflow Terraform code to a network-flow graph (Graphviz DOT or draw.io)"
)]
pub struct Cli {
    /// Terraform root directory to analyse.
    pub dir: PathBuf,

    /// Output format: dot (default) or drawio.
    #[arg(long, value_enum, default_value = "dot")]
    pub format: Format,

    /// Graph orientation (Graphviz rankdir): LR, TB, RL, BT.
    #[arg(long, value_enum, ignore_case = true, default_value = "LR")]
    pub rankdir: Rankdir,

    /// Colour theme: light (default) or dark.
    #[arg(long, value_enum, default_value = "light")]
    pub theme: Theme,

    /// Include a legend documenting node categories.
    #[arg(long)]
    pub legend: bool,

    /// Add a title at the top of the graph.
    #[arg(long)]
    pub title: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rankdir_accepts_the_four_graphviz_values_case_insensitively() {
        for (arg, expected) in [("LR", "LR"), ("tb", "TB"), ("Rl", "RL"), ("BT", "BT")] {
            let cli = Cli::try_parse_from(["flowghetti", ".", "--rankdir", arg]).unwrap();
            assert_eq!(cli.rankdir.as_str(), expected);
        }
    }

    #[test]
    fn rankdir_rejects_dot_injection() {
        let result = Cli::try_parse_from(["flowghetti", ".", "--rankdir", "LR; bgcolor=\"red\""]);
        assert!(result.is_err());
    }
}
