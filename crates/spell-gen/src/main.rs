mod completions;
mod corrections;
mod lexicon;
mod sources;

use crate::completions::Completions;
use crate::corrections::Corrections;
use crate::lexicon::Lexicon;
use crate::sources::Sources;
use anyhow::Result;
use clap::Parser;
use spell_db as _;
use std::path::PathBuf;

#[derive(Parser)]
struct Args {
    /// Directory prepared by crates/spell-gen/prepare.sh
    cache_dir: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let sources = Sources::open(&args.cache_dir)?;
    let lexicon = Lexicon::read(sources.inventory, sources.unigram_sentences)?;
    let _corrections = Corrections::read(sources.spelling_pairs, &lexicon)?;
    let _completions = Completions::read(sources.phrase_sentences, &lexicon)?;
    Ok(())
}
