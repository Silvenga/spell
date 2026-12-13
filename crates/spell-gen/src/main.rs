mod completions;
mod corrections;
mod lexicon;
mod output;
mod sources;

use crate::completions::Completions;
use crate::corrections::Corrections;
use crate::lexicon::Lexicon;
use crate::output::Output;
use crate::sources::Sources;
use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
struct Args {
    /// Directory prepared by crates/spell-gen/prepare.sh
    #[arg(long)]
    cache: PathBuf,
    /// New or empty directory for the English database and notices
    #[arg(long)]
    output: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let sources = Sources::open(&args.cache)?;
    let mut output = Output::new(args.output, &args.cache)?;

    let inventory = Lexicon::read(sources.inventory, sources.unigram_sentences)?.build()?;
    let lexicon = spell_db::Lexicon::open(&inventory, None)?;
    output.stage("lexicon", &inventory)?;

    let corrections = Corrections::read(sources.spelling_pairs, &lexicon)?;
    output.stage("correction", &corrections.build(&lexicon)?)?;

    let completions = Completions::read(sources.phrase_sentences, &lexicon)?;
    output.stage("completion", &completions.build(&lexicon)?)?;

    output.publish()
}
