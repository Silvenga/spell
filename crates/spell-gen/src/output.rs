use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Output {
    directory: PathBuf,
    staging: PathBuf,
    files: Vec<String>,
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
        let mut files = Vec::new();
        for name in ["SOURCES.md", "README_en_US.txt", "spelling-pairs.tsv"] {
            let source = cache.join(name);
            fs::copy(&source, staging.join(name))
                .with_context(|| format!("Cannot stage notice {}", source.display()))?;
            files.push(name.to_owned());
        }
        Ok(Self {
            directory,
            staging,
            files,
        })
    }

    pub fn stage(&mut self, kind: &str, bytes: &[u8]) -> Result<()> {
        let mut name = format!("{kind}.");
        for byte in Sha256::digest(bytes) {
            write!(name, "{byte:02x}")?;
        }
        name.push_str(".index");
        fs::write(self.staging.join(&name), bytes)
            .with_context(|| format!("Cannot stage {name}"))?;
        self.files.push(name);
        Ok(())
    }

    pub fn publish(self) -> Result<()> {
        for name in self.files {
            let destination = self.directory.join(&name);
            fs::rename(self.staging.join(name), &destination)
                .with_context(|| format!("Cannot publish {}", destination.display()))?;
        }
        fs::remove_dir(&self.staging)
            .with_context(|| format!("Cannot remove {}", self.staging.display()))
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
        output.publish()?;

        assert_eq!(fs::read_dir(&directory)?.count(), 4);
        assert_eq!(fs::read(directory.join(artifact))?, b"abc");
        for name in notices {
            assert_eq!(fs::read(directory.join(name))?, name.as_bytes());
        }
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
