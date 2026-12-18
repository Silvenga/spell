use anyhow::{Context, Result};
use spell_db::Source;
use spell_text::Tokenizer;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub struct Sources {
    pub inventory: BufReader<File>,
    pub unigram_sentences: BufReader<File>,
    pub phrase_sentences: BufReader<File>,
    pub spelling_pairs: BufReader<File>,
}

impl Sources {
    pub fn leipzig(sample: &str, purpose: &str) -> Source {
        Source {
            name: "Leipzig Corpora Collection".into(),
            purpose: purpose.into(),
            version: format!("English Wikipedia 2016, {sample} sentences"),
            url: format!(
                "https://downloads.wortschatz-leipzig.de/corpora/eng_wikipedia_2016_{sample}.tar.gz"
            ),
            attribution:
                "English Wikipedia contributors. D. Goldhahn, T. Eckart, and U. Quasthoff (2012)."
                    .into(),
            license: "CC BY 4.0".into(),
            license_url: "https://creativecommons.org/licenses/by/4.0/".into(),
            revisions: Vec::new(),
        }
    }

    pub fn open(directory: &Path) -> Result<Self> {
        let open = |name: &str| {
            let path = directory.join(name);
            File::open(&path)
                .map(BufReader::new)
                .with_context(|| format!("Cannot open source {}", path.display()))
        };

        Ok(Self {
            inventory: open("en_US.txt")?,
            unigram_sentences: open("eng_wikipedia_2016_100K-sentences.txt")?,
            phrase_sentences: open("eng_wikipedia_2016_300K-sentences.txt")?,
            spelling_pairs: open("spelling-pairs.tsv")?,
        })
    }

    pub fn sentence_tokens(row: &str) -> Result<Tokenizer<'_>> {
        let (_, sentence) = row
            .split_once('\t')
            .context("Missing Leipzig sentence text")?;
        Ok(Tokenizer::new(sentence))
    }
}
