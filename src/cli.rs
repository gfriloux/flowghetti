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
    #[arg(long, default_value = "LR")]
    pub rankdir: String,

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
