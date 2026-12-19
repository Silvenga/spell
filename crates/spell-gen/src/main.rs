mod completions;
mod corrections;
mod edit_trainer;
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
    let mut sources = Sources::open(&args.cache)?;
    let mut output = Output::new(args.output, &args.cache)?;

    let words = Lexicon::read(sources.inventory, &mut sources.unigram_sentences)?;
    let inventory = words.build()?;
    let trainer = words.into_trainer();
    output.stage("lexicon", &inventory)?;
    let lexicon = spell_db::Lexicon::open(inventory, None)?;

    let corrections = Corrections::read(&mut sources.spelling_pairs, &lexicon)?;
    let model = corrections.train(trainer)?;
    output.stage("correction", &corrections.build(&lexicon, model.as_ref())?)?;
    if model.is_some() {
        output.add_model_notice(&mut sources.spelling_pairs, &mut sources.unigram_sentences)?;
    }

    let completions = Completions::read(sources.phrase_sentences, &lexicon)?;
    output.stage("completion", &completions.build(&lexicon)?)?;

    output.publish(sources.spelling_pairs)
}
