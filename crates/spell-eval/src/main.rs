mod database;
mod evaluator;

use crate::database::Database;
use crate::evaluator::Evaluator;
use anyhow::Result;
use clap::Parser;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;

/// Inspect spelling suggestions and the evidence behind each result.
#[derive(Parser)]
struct Args {
    /// Directory containing the English indexes published by spell-gen
    #[arg(long, value_name = "DIR")]
    database: PathBuf,
    /// Maximum number of suggestions, or zero for spelling only
    #[arg(long, default_value_t = 10, value_name = "N")]
    limit: usize,
    /// Evaluate one query and exit. Otherwise read one query per line until EOF
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    query: Option<String>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let engine = Database::open(&args.database)?.load()?;
    let evaluator = Evaluator::new(engine, args.limit);
    let mut output = io::stdout().lock();
    if let Some(query) = args.query {
        evaluator.evaluate(&query, &mut output)?;
        return Ok(());
    }

    let input = io::stdin().lock();
    let interactive = input.is_terminal() && output.is_terminal();
    let mut lines = input.lines();
    loop {
        if interactive {
            write!(output, "> ")?;
            output.flush()?;
        }
        let Some(line) = lines.next() else {
            break;
        };
        evaluator.evaluate(&line?, &mut output)?;
    }
    Ok(())
}
