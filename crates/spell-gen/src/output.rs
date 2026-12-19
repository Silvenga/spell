use anyhow::{Context, Result, ensure};
use sha2::digest::Output as DigestOutput;
use sha2::{Digest, Sha256};
use spell_db::EditModel;
use std::fmt::Write;
use std::fs;
use std::io::{self, BufReader, Read, Seek, Write as _};
use std::path::{Path, PathBuf};

pub struct Output {
    directory: PathBuf,
    staging: PathBuf,
    indexes: Vec<String>,
    notice: Vec<u8>,
}

impl Output {
    pub fn new(directory: PathBuf, cache: &Path) -> Result<Self> {
        fs::create_dir_all(&directory)
            .with_context(|| format!("Cannot create output directory {}", directory.display()))?;
        ensure!(
            fs::read_dir(&directory)?.next().transpose()?.is_none(),
            "Output directory must be empty: {}",
            directory.display()
        );

        let staging = directory.join(".tmp");
        fs::DirBuilder::new()
            .create(&staging)
            .with_context(|| format!("Cannot create staging directory {}", staging.display()))?;
        let notice = fs::read(cache.join("SOURCES.md")).context("Cannot read source notice")?;
        let source = cache.join("README_en_US.txt");
        fs::copy(&source, staging.join("README_en_US.txt"))
            .with_context(|| format!("Cannot stage notice {}", source.display()))?;
        Ok(Self {
            directory,
            staging,
            indexes: Vec::new(),
            notice,
        })
    }

    pub fn add_model_notice(
        &mut self,
        pairs: &mut BufReader<fs::File>,
        sentences: &mut BufReader<fs::File>,
    ) -> Result<()> {
        writeln!(
            self.notice,
            "\n## Edit Model\n\n\
             Spell adapts the [noisy-channel method of Kernighan, Church, and Gale (1990)](https://aclanthology.org/C90-2036/). \
             Model v{} counts each distinct supported spelling pair once, sharing its weight across minimum-distance alignments. \
             Spell smooths the edit counts and divides them by character or adjacent-character opportunities from the Leipzig 100K sample, including word starts. \
             These rates describe listed spelling types, not observed error frequencies or confidence percentages.\n\n\
             Spell shares the adapted model under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). \
             The underlying Leipzig counts retain their [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) attribution above. \
             Training input SHA-256 digests:\n",
            EditModel::VERSION
        )?;
        // prepare.sh can replace the cache paths during generation. Hash the
        // same open files that supplied the trainer and the published pairs.
        for (name, input) in [
            ("spelling-pairs.tsv", pairs),
            ("eng_wikipedia_2016_100K-sentences.txt", sentences),
        ] {
            input.rewind()?;
            let mut hash = Sha256::new();
            let mut buffer = [0; 8192];
            loop {
                let read = input.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                hash.update(&buffer[..read]);
            }
            writeln!(
                self.notice,
                "- `{name}`: `{}`.",
                Self::hex(hash.finalize())?
            )?;
        }
        Ok(())
    }

    pub fn stage(&mut self, kind: &str, bytes: &[u8]) -> Result<()> {
        let name = format!("{kind}.{}.index", Self::hex(Sha256::digest(bytes))?);
        fs::write(self.staging.join(&name), bytes)
            .with_context(|| format!("Cannot stage {name}"))?;
        self.indexes.push(name);
        Ok(())
    }

    pub fn publish(self, mut pairs: BufReader<fs::File>) -> Result<()> {
        pairs.rewind()?;
        io::copy(
            &mut pairs,
            &mut fs::File::create(self.staging.join("spelling-pairs.tsv"))?,
        )?;
        fs::write(self.staging.join("SOURCES.md"), self.notice)?;
        let notices = ["SOURCES.md", "README_en_US.txt", "spelling-pairs.tsv"];
        for name in notices
            .into_iter()
            .chain(self.indexes.iter().map(String::as_str))
        {
            let destination = self.directory.join(name);
            fs::rename(self.staging.join(name), &destination)
                .with_context(|| format!("Cannot publish {}", destination.display()))?;
        }
        fs::remove_dir(&self.staging)
            .with_context(|| format!("Cannot remove {}", self.staging.display()))
    }

    fn hex(digest: DigestOutput<Sha256>) -> Result<String> {
        let mut text = String::with_capacity(64);
        for byte in digest {
            write!(text, "{byte:02x}")?;
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assert_fs::TempDir;

    #[test]
    fn when_staging_then_publication_should_move_notices_and_named_bytes_together() -> Result<()> {
        let cache = TempDir::new()?;
        let directory = cache.join("output");
        let notices = ["SOURCES.md", "README_en_US.txt", "spelling-pairs.tsv"];
        for name in notices {
            fs::write(cache.join(name), name)?;
        }
        let artifact =
            "lexicon.ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.index";

        let mut output = Output::new(directory.clone(), cache.path())?;
        output.stage("lexicon", b"abc")?;
        assert_eq!(fs::read_dir(&directory)?.count(), 1);
        assert!(directory.join(".tmp").join(artifact).exists());
        output.publish(BufReader::new(fs::File::open(
            cache.join("spelling-pairs.tsv"),
        )?))?;

        assert_eq!(fs::read_dir(&directory)?.count(), 4);
        assert_eq!(fs::read(directory.join(artifact))?, b"abc");
        for name in notices {
            assert_eq!(fs::read(directory.join(name))?, name.as_bytes());
        }
        Ok(())
    }

    #[test]
    fn when_cache_files_change_then_publication_should_credit_the_original_inputs() -> Result<()> {
        let cache = TempDir::new()?;
        let directory = cache.join("output");
        fs::write(cache.join("SOURCES.md"), "Custom credits\n")?;
        fs::write(cache.join("README_en_US.txt"), "Copyright")?;
        fs::write(cache.join("spelling-pairs.tsv"), "abc")?;
        fs::write(cache.join("eng_wikipedia_2016_100K-sentences.txt"), "")?;
        let mut output = Output::new(directory.clone(), &cache)?;
        let mut pairs = BufReader::new(fs::File::open(cache.join("spelling-pairs.tsv"))?);
        let mut sentences = BufReader::new(fs::File::open(
            cache.join("eng_wikipedia_2016_100K-sentences.txt"),
        )?);
        io::copy(&mut pairs, &mut io::sink())?;
        for name in [
            "spelling-pairs.tsv",
            "eng_wikipedia_2016_100K-sentences.txt",
        ] {
            fs::write(cache.join("new"), "new content")?;
            fs::rename(cache.join("new"), cache.join(name))?;
        }

        output.add_model_notice(&mut pairs, &mut sentences)?;
        output.publish(pairs)?;

        let notice = fs::read_to_string(directory.join("SOURCES.md"))?;
        assert!(notice.starts_with("Custom credits\n\n## Edit Model"));
        assert_eq!(fs::read(directory.join("spelling-pairs.tsv"))?, b"abc");
        assert!(
            notice.contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(
            notice.contains("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            fs::read_to_string(cache.join("SOURCES.md"))?,
            "Custom credits\n"
        );
        Ok(())
    }

    #[test]
    fn when_output_is_nonempty_then_generation_should_leave_it_untouched() -> Result<()> {
        let directory = TempDir::new()?;
        let existing = directory.join("SOURCES.md");
        fs::write(&existing, b"existing")?;

        let result = Output::new(directory.path().to_owned(), directory.path());

        assert!(result.is_err());
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        assert_eq!(fs::read(existing)?, b"existing");
        Ok(())
    }
}
