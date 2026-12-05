//! flowghetti — static analysis of Terraform code consuming the
//! `glowwiththeflow` module, rendered as a network-flow graph
//! (Graphviz DOT or draw.io).
//!
//! The pipeline has four decoupled stages:
//!
//! ```text
//! parse (HCL) -> resolve (refs) -> build (domain graph) -> render (DOT | draw.io)
//! ```

pub mod build;
pub mod cli;
pub mod error;
pub mod model;
pub mod parse;
pub mod render;
pub mod resolve;

pub use error::{Error, Result};

use render::{Format, ThemeChoice};
use std::path::Path;

/// Run the full pipeline on a Terraform root directory, returning the graph
/// in the requested format.
pub fn run(
    dir: &Path,
    format: Format,
    rankdir: &str,
    theme: ThemeChoice,
    legend: bool,
    title: Option<&str>,
) -> Result<String> {
    let config = parse::load(dir)?;
    let (resources, flows, directives) = resolve::resolve(&config);
    let graph = build::build(&resources, &flows, &directives);
    render::render(&graph, format, rankdir, theme, legend, title)
}
