use spell::Engine;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Database {
    indexes: Vec<PathBuf>,
}

impl Database {
    pub fn load(directory: PathBuf) -> Result<Engine, Box<dyn Error>> {
        let mut indexes = Vec::new();
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "index") {
                indexes.push(path);
            }
        }
        let database = Self { indexes };
        let start = Instant::now();
        let lexicon = database.read("lexicon")?;
        let correction = database.read("correction")?;
        let completion = database.read("completion")?;
        let read = start.elapsed();
        writeln!(io::stdout(), "Database: {}", directory.display())?;
        Self::open(lexicon, correction, completion, Some(read))
    }

    pub fn open(
        lexicon: Vec<u8>,
        correction: Vec<u8>,
        completion: Vec<u8>,
        read: Option<Duration>,
    ) -> Result<Engine, Box<dyn Error>> {
        let sizes = [lexicon.len(), correction.len(), completion.len()];

        let start = Instant::now();
        let engine = Engine::new(lexicon, correction, completion)?;
        let validated = start.elapsed();

        let mut out = io::stdout().lock();
        writeln!(
            out,
            "Bytes (lexicon, correction, completion): {sizes:?} total={}",
            sizes.iter().sum::<usize>()
        )?;
        if let Some(read) = read {
            writeln!(
                out,
                "Read: {read:.2?} Engine::new: {validated:.2?} ready: {:.2?}",
                read + validated
            )?;
        } else {
            writeln!(out, "In-memory fixture, Engine::new: {validated:.2?}")?;
        }
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if line.starts_with("VmRSS:") || line.starts_with("VmHWM:") {
                    writeln!(out, "{line}")?;
                }
            }
        }
        Ok(engine)
    }

    fn read(&self, kind: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let prefix = format!("{kind}.");
        let mut matches = self.indexes.iter().filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
        });
        let (Some(path), None) = (matches.next(), matches.next()) else {
            return Err(format!("Expected one {kind} index").into());
        };
        Ok(fs::read(path)?)
    }
}
