use anyhow::{Context, Result, ensure};
use spell::Engine;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Database {
    lexicon: PathBuf,
    correction: PathBuf,
    completion: PathBuf,
}

impl Database {
    pub fn open(directory: &Path) -> Result<Self> {
        let entries = fs::read_dir(directory)
            .with_context(|| format!("Cannot open database directory {}", directory.display()))?;
        let mut lexicon = None;
        let mut correction = None;
        let mut completion = None;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some((kind, digest)) = name
                .to_str()
                .and_then(|name| name.strip_suffix(".index"))
                .and_then(|name| name.split_once('.'))
            else {
                continue;
            };
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            let file = match kind {
                "lexicon" => &mut lexicon,
                "correction" => &mut correction,
                "completion" => &mut completion,
                _ => continue,
            };
            ensure!(
                file.is_none(),
                "Multiple {kind} indexes in {}",
                directory.display()
            );
            *file = Some(entry.path());
        }
        let missing =
            |kind: &str| format!("Missing {kind}.<sha256>.index in {}", directory.display());
        Ok(Self {
            lexicon: lexicon.with_context(|| missing("lexicon"))?,
            correction: correction.with_context(|| missing("correction"))?,
            completion: completion.with_context(|| missing("completion"))?,
        })
    }

    pub fn load(&self) -> Result<Engine> {
        let read = |path: &Path| -> Result<Vec<u8>> {
            let metadata = path
                .metadata()
                .with_context(|| format!("Cannot inspect {}", path.display()))?;
            ensure!(
                metadata.is_file(),
                "Expected an index file at {}",
                path.display()
            );
            fs::read(path).with_context(|| format!("Cannot read {}", path.display()))
        };
        Ok(Engine::new(
            read(&self.lexicon)?,
            read(&self.correction)?,
            read(&self.completion)?,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assert_fs::TempDir;

    #[test]
    fn when_multiple_generations_are_present_then_discovery_should_reject_ambiguity() -> Result<()>
    {
        let directory = TempDir::new()?;
        for kind in ["lexicon", "correction", "completion"] {
            fs::write(directory.join(format!("{kind}.{:064x}.index", 1)), [])?;
        }
        fs::write(directory.join("lexicon.partial.index"), [])?;
        let original = Database::open(directory.path())?;
        fs::write(directory.join(format!("correction.{:064x}.index", 2)), [])?;

        let ambiguous = Database::open(directory.path());

        assert_eq!(
            original.correction,
            directory.join(format!("correction.{:064x}.index", 1))
        );
        assert!(ambiguous.is_err());
        Ok(())
    }
}
