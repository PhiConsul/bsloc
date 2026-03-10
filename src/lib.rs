pub mod classifier;
pub mod cli;
pub mod config;
pub mod error;
pub mod language;
pub mod model;
pub mod output;
pub mod scan;

use anyhow::Result;
use clap::Parser;

use crate::cli::CliArgs;
use crate::config::resolve_settings;
use crate::model::ScanReport;
use crate::output::render_text;
use crate::scan::scan;

pub struct ExecutionResult {
    pub report: ScanReport,
    pub output: String,
    pub warnings: Vec<String>,
}

pub fn execute(cli: CliArgs) -> Result<ExecutionResult> {
    let settings = resolve_settings(cli)?;
    let json_mode = settings.json;

    let outcome = scan(&settings)?;
    let output = if json_mode {
        serde_json::to_string_pretty(&outcome.report)?
    } else {
        render_text(&outcome.report)
    };

    Ok(ExecutionResult {
        report: outcome.report,
        output,
        warnings: outcome.warnings,
    })
}

pub fn run() -> Result<()> {
    let cli = CliArgs::parse();
    let result = execute(cli)?;

    println!("{}", result.output);
    for warning in result.warnings {
        eprintln!("warning: {warning}");
    }

    Ok(())
}
